//! Insertion/replacement-only iteration of pinned redis-cli open_slots.
//! Provenance: Redis 666220065b7cd5073fde6d176dbd278b510c263c,
//! src/redis-cli.c:7103–7169; src/dict.c and src/siphash.c (SipHash 1-2).
//! This is a logical port of the seven-slot, 64-bit bucket implementation,
//! not the older linked-list dictionary. No source/C runtime is used.

// A chained bucket's first six slots precede its child; conversion moves
// slot seven to the child's first slot. With no deletion, the flattened
// sequence is therefore append-only. Rehashing visits that sequence in order.
#[derive(Default)]
struct Table {
    buckets: Vec<Vec<usize>>,
    used: usize,
}
impl Table {
    fn new(buckets: usize) -> Self {
        Self {
            buckets: vec![Vec::new(); buckets],
            used: 0,
        }
    }
    fn insert(&mut self, entry: usize, hash: u64) {
        let index = hash as usize & (self.buckets.len() - 1);
        self.buckets[index].push(entry);
        self.used += 1;
    }
}
struct Entry<'a> {
    key: &'a [u8],
    hash: u64,
}
#[derive(Default)]
struct Dictionary<'a> {
    entries: Vec<Entry<'a>>,
    old: Table,
    next: Option<Table>,
    rehash_index: usize,
}
impl<'a> Dictionary<'a> {
    fn finish_rehash(&mut self) {
        if self.old.used == 0
            && let Some(next) = self.next.take()
        {
            self.old = next;
            self.rehash_index = 0;
        }
    }
    fn move_bucket(&mut self, index: usize) {
        if let Some(next) = &mut self.next {
            let entries = std::mem::take(&mut self.old.buckets[index]);
            self.old.used -= entries.len();
            for id in entries {
                next.insert(id, self.entries[id].hash);
            }
        }
    }
    fn rehash_step(&mut self, hash: u64) {
        if self.next.is_none() {
            return;
        }
        let visited = hash as usize & (self.old.buckets.len() - 1);
        if visited >= self.rehash_index && !self.old.buckets[visited].is_empty() {
            // _dictBucketRehash does not advance rehashidx.
            self.move_bucket(visited);
        } else {
            let mut empty_visits = 10;
            while self.old.buckets[self.rehash_index].is_empty() {
                self.rehash_index += 1;
                empty_visits -= 1;
                if empty_visits == 0 {
                    return;
                }
            }
            self.move_bucket(self.rehash_index);
            self.rehash_index += 1;
        }
        self.finish_rehash();
    }
    fn expand_if_needed(&mut self) {
        if self.next.is_some() {
            return;
        }
        if self.old.buckets.is_empty() {
            self.old = Table::new(1);
        } else if self.old.used >= self.old.buckets.len() * 7 {
            // _dictNextExp sizes for ceil(elements * 5 / 32) buckets.
            let buckets = ((self.old.used + 1) * 5).div_ceil(32).next_power_of_two();
            self.next = Some(Table::new(buckets));
            self.rehash_index = 0;
        }
    }
    fn contains(&self, table: &Table, key: &[u8], hash: u64) -> bool {
        if table.used == 0 {
            return false;
        }
        table.buckets[hash as usize & (table.buckets.len() - 1)]
            .iter()
            .any(|&id| self.entries[id].key == key)
    }
    fn replace(&mut self, key: &'a [u8]) {
        let hash = hash(key);
        // Both operations happen even when the key already exists.
        self.rehash_step(hash);
        self.expand_if_needed();
        if self.contains(&self.old, key, hash)
            || self
                .next
                .as_ref()
                .is_some_and(|next| self.contains(next, key, hash))
        {
            return;
        }
        let id = self.entries.len();
        self.entries.push(Entry { key, hash });
        if let Some(next) = &mut self.next {
            next.insert(id, hash);
        } else {
            self.old.insert(id, hash);
        }
    }
}

/// Apply every dictReplace insertion attempt, then iterate dictNext order.
/// Keys remain byte-distinct (for example, b"0002" and b"2").
pub fn ordered_keys(keys: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut dict = Dictionary::default();
    for key in keys {
        dict.replace(key);
    }
    let start = if dict.next.is_some() {
        dict.rehash_index
    } else {
        0
    };
    let mut result = Vec::with_capacity(dict.entries.len());
    for bucket in dict
        .old
        .buckets
        .iter()
        .skip(start)
        .chain(dict.next.iter().flat_map(|next| next.buckets.iter()))
    {
        for &id in bucket {
            result.push(dict.entries[id].key.to_vec());
        }
    }
    result
}

fn round(v: &mut [u64; 4]) {
    v[0] = v[0].wrapping_add(v[1]);
    v[1] = v[1].rotate_left(13) ^ v[0];
    v[0] = v[0].rotate_left(32);
    v[2] = v[2].wrapping_add(v[3]);
    v[3] = v[3].rotate_left(16) ^ v[2];
    v[0] = v[0].wrapping_add(v[3]);
    v[3] = v[3].rotate_left(21) ^ v[0];
    v[2] = v[2].wrapping_add(v[1]);
    v[1] = v[1].rotate_left(17) ^ v[2];
    v[2] = v[2].rotate_left(32);
}
fn hash(key: &[u8]) -> u64 {
    // dict_hash_function_seed is static zero-initialized; redis-cli never seeds it.
    let mut v = [
        0x736f6d6570736575,
        0x646f72616e646f6d,
        0x6c7967656e657261,
        0x7465646279746573,
    ];
    let mut chunks = key.chunks_exact(8);
    for chunk in &mut chunks {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(chunk);
        let value = u64::from_le_bytes(bytes);
        v[3] ^= value;
        round(&mut v);
        v[0] ^= value;
    }
    let mut tail = (key.len() as u64) << 56;
    for (index, &byte) in chunks.remainder().iter().enumerate() {
        tail |= (byte as u64) << (index * 8);
    }
    v[3] ^= tail;
    round(&mut v);
    v[0] ^= tail;
    v[2] ^= 0xff;
    round(&mut v);
    round(&mut v);
    v.into_iter().fold(0, |acc, item| acc ^ item)
}

#[cfg(test)]
mod tests {
    fn keys(values: &[&[u8]]) -> Vec<Vec<u8>> {
        values.iter().map(|v| v.to_vec()).collect()
    }
    #[test]
    fn source_zero_seed_siphash_vectors() {
        for (key, hash) in [
            (b"".as_slice(), 0x3204eeb59b3cccdd),
            (b"2", 0xee457f39feb6cc5e),
            (b"0002", 0xd7d4a3806e71e617),
            (b"\0\xff", 0x227bceabc1bf2d32),
            (b"0123456789abcdefg", 0xdf72ed14afd59614),
        ] {
            assert_eq!(super::hash(key), hash);
        }
    }
    #[test]
    fn source_byte_keys_are_distinct_and_replacement_is_not_integer_coalescing() {
        assert_eq!(
            super::ordered_keys(&keys(&[b"0002", b"2", b"0002"])),
            keys(&[b"0002", b"2"])
        );
        assert!(super::ordered_keys(&[]).is_empty());
    }
    #[test]
    fn source_expansion_iteration_and_duplicate_attempts() {
        let values: Vec<_> = (0..15).map(|v| v.to_string().into_bytes()).collect();
        assert_eq!(
            super::ordered_keys(&values),
            keys(&[
                b"1", b"2", b"3", b"4", b"5", b"6", b"8", b"9", b"10", b"11", b"13", b"7", b"0",
                b"12", b"14"
            ])
        );
        let mut values: Vec<_> = (0..7).map(|v| v.to_string().into_bytes()).collect();
        values.extend(keys(&[b"0", b"0"]));
        assert_eq!(
            super::ordered_keys(&values),
            keys(&[b"1", b"2", b"3", b"4", b"5", b"6", b"0"])
        );
    }
    #[test]
    fn source_child_buckets_and_rehash_into_nonempty_destination() {
        let values = keys(&[
            b"18", b"38", b"62", b"83", b"87", b"90", b"94", b"96", b"117", b"141", b"142", b"156",
            b"167", b"203", b"216", b"217",
        ]);
        assert!(values.iter().all(|v| super::hash(v) & 15 == 0));
        assert_eq!(
            super::ordered_keys(&values),
            keys(&[
                b"216", b"96", b"18", b"38", b"62", b"83", b"87", b"90", b"94", b"117", b"141",
                b"142", b"156", b"167", b"203", b"217"
            ])
        );
    }
}
