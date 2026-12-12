//! Rust keyspace analysis with pinned redis-cli command ordering and reports.
//!
//! Behavioral source: Redis 666220065b7cd5073fde6d176dbd278b510c263c,
//! src/redis-cli.c findBigKeys, findHotKeys, keyStats and their helpers.
use crate::{
    args::Config,
    output::{OutputMode, format_reply},
    resp::Reply,
    session::{Session, error_text},
};
use hdrhistogram::Histogram;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct AnalysisOptions {
    pub bigkeys: bool,
    pub memkeys: bool,
    pub keystats: bool,
    pub hotkeys: bool,
    pub samples: i64,
    pub cursor: u64,
    pub top: u64,
}
impl Default for AnalysisOptions {
    fn default() -> Self {
        Self {
            bigkeys: false,
            memkeys: false,
            keystats: false,
            hotkeys: false,
            samples: -1,
            cursor: 0,
            top: 10,
        }
    }
}
impl AnalysisOptions {
    pub fn enabled(&self) -> bool {
        self.bigkeys || self.memkeys || self.keystats || self.hotkeys
    }
}

/// Recognize one analysis option, returning the index after its arguments.
pub fn parse_option(
    options: &mut AnalysisOptions,
    args: &[Vec<u8>],
    index: usize,
) -> std::result::Result<Option<usize>, Vec<u8>> {
    let Some(arg) = args.get(index).map(|s| cstr(s)) else {
        return Ok(None);
    };
    match arg {
        b"--bigkeys" => options.bigkeys = true,
        b"--memkeys" => {
            options.memkeys = true;
            options.samples = -1;
        }
        b"--keystats" => {
            options.keystats = true;
            options.samples = -1;
        }
        b"--hotkeys" => options.hotkeys = true,
        b"--memkeys-samples" | b"--keystats-samples" | b"--cursor" | b"--top" => {
            let Some(value) = args.get(index + 1) else {
                return Ok(None);
            };
            let name = String::from_utf8_lossy(arg);
            let value = cstr(value);
            let unsigned = arg == b"--cursor" || arg == b"--top";
            let n = number(value, unsigned)
                .ok_or_else(|| format!("{name} conversion error.\n").into_bytes())?;
            if unsigned {
                if value.first() == Some(&b'-') && n != 0 {
                    return Err(
                        format!("{name} should be followed by a positive integer.\n").into_bytes(),
                    );
                }
                if arg == b"--cursor" {
                    options.cursor = n;
                } else {
                    options.top = n;
                }
            } else {
                if (n as i64) < 0 {
                    return Err(format!("{name} value should be positive.\n").into_bytes());
                }
                options.samples = n as i64;
                options.keystats = true;
                if arg == b"--memkeys-samples" {
                    options.memkeys = true;
                }
            }
            return Ok(Some(index + 2));
        }
        _ => return Ok(None),
    }
    Ok(Some(index + 1))
}
fn cstr(s: &[u8]) -> &[u8] {
    &s[..s.iter().position(|b| *b == 0).unwrap_or(s.len())]
}
fn number(bytes: &[u8], unsigned: bool) -> Option<u64> {
    if bytes.is_empty() {
        return Some(0);
    }
    let mut i = 0;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n' | 11 | 12) {
        i += 1;
    }
    let negative = bytes.get(i) == Some(&b'-');
    if matches!(bytes.get(i), Some(b'-' | b'+')) {
        i += 1;
    }
    let start = i;
    let mut n = 0u64;
    let mut overflow = false;
    while let Some(b) = bytes.get(i).filter(|b| b.is_ascii_digit()) {
        if let Some(v) = n
            .checked_mul(10)
            .and_then(|n| n.checked_add(u64::from(*b - b'0')))
        {
            n = v;
        } else {
            n = u64::MAX;
            overflow = true;
        }
        i += 1;
    }
    if i == start || i != bytes.len() {
        return None;
    }
    if unsigned {
        Some(if negative && !overflow {
            n.wrapping_neg()
        } else {
            n
        })
    } else {
        let max = if negative {
            1u64 << 63
        } else {
            i64::MAX as u64
        };
        n = n.min(max);
        Some(if negative { n.wrapping_neg() } else { n })
    }
}
fn repr(key: &[u8]) -> String {
    let mut bytes = format_reply(&Reply::Bulk(key.to_vec()), OutputMode::Csv, b"", b"");
    bytes.pop();
    String::from_utf8_lossy(&bytes).into_owned()
}
fn percent(value: f64) -> String {
    if value.is_nan() {
        " -nan".to_owned()
    } else if value == f64::INFINITY {
        "  inf".to_owned()
    } else {
        format!("{value:05.2}")
    }
}
fn typed(
    prefix: impl AsRef<[u8]>,
    kind: &[u8],
    width: usize,
    left: bool,
    suffix: impl AsRef<[u8]>,
) -> Vec<u8> {
    let kind = cstr(kind);
    let padding = width.saturating_sub(kind.len());
    let mut out = prefix.as_ref().to_vec();
    if !left {
        out.resize(out.len() + padding, b' ');
    }
    out.extend_from_slice(kind);
    if left {
        out.resize(out.len() + padding, b' ');
    }
    out.extend_from_slice(suffix.as_ref());
    out
}
fn human(n: u64) -> String {
    match n {
        0..1024 => format!("{n}B"),
        1024..1_048_576 => format!("{:.2}K", n as f64 / 1024.0),
        1_048_576..1_073_741_824 => format!("{:.2}M", n as f64 / 1_048_576.0),
        1_073_741_824..1_099_511_627_776 => format!("{:.2}G", n as f64 / 1_073_741_824.0),
        _ => format!("{:.2}T", n as f64 / 1_099_511_627_776.0),
    }
}

#[derive(Debug)]
struct Failure(Vec<u8>);
type Result<T> = std::result::Result<T, Failure>;
impl From<io::Error> for Failure {
    fn from(_: io::Error) -> Self {
        Self(b"\nI/O error\n".to_vec())
    }
}
fn parts(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}
fn fail(message: impl Into<Vec<u8>>) -> Failure {
    Failure(message.into())
}
trait Commands {
    fn send(&mut self, args: &[Vec<u8>]) -> io::Result<()>;
    fn read(&mut self) -> io::Result<Reply>;
    fn command(&mut self, args: &[Vec<u8>]) -> io::Result<Reply> {
        self.send(args)?;
        self.read()
    }
}
impl Commands for Session {
    fn send(&mut self, args: &[Vec<u8>]) -> io::Result<()> {
        Session::send(self, args)
    }
    fn read(&mut self) -> io::Result<Reply> {
        Session::read(self)
    }
}
fn args(parts: &[&[u8]]) -> Vec<Vec<u8>> {
    parts.iter().map(|p| p.to_vec()).collect()
}
fn dbsize<C: Commands>(session: &mut C) -> Result<u64> {
    match session.command(&args(&[b"DBSIZE"]))? {
        Reply::Integer(n) => Ok((n as i32) as u64),
        Reply::Error(e) => Err(fail(parts(&[
            b"Couldn't determine DBSIZE: ",
            cstr(&e),
            b"\n",
        ]))),
        _ => Err(fail(b"Non INTEGER response from DBSIZE!\n".to_vec())),
    }
}
fn readonly<C: Commands>(session: &mut C) -> Result<()> {
    if let Reply::Error(e) = session.command(&args(&[b"READONLY"]))? {
        let e = cstr(&e);
        if e != b"ERR This instance has cluster support disabled"
            && !e.starts_with(b"ERR unknown command")
        {
            return Err(fail(parts(&[b"Error: ", e, b"\n"])));
        }
    }
    Ok(())
}
fn no_touch<C: Commands>(session: &mut C) -> Result<()> {
    let _ = session.command(&args(&[b"CLIENT", b"NO-TOUCH", b"ON"]))?;
    Ok(())
}
pub(crate) fn scan_cursor(position: &[u8]) -> u64 {
    let prefix = cstr(position);
    let mut end = 0;
    while end < prefix.len() && matches!(prefix[end], b' ' | b'\t' | b'\r' | b'\n' | 11 | 12) {
        end += 1;
    }
    if matches!(prefix.get(end), Some(b'+' | b'-')) {
        end += 1;
    }
    while end < prefix.len() && prefix[end].is_ascii_digit() {
        end += 1;
    }
    number(&prefix[..end], true).unwrap_or(0)
}

fn scan<C: Commands>(session: &mut C, config: &Config, cursor: &mut u64) -> Result<Vec<Vec<u8>>> {
    let mut command = args(&[b"SCAN", cursor.to_string().as_bytes()]);
    if let Some(pattern) = &config.pattern {
        command.extend(args(&[b"MATCH", pattern]));
    }
    command.extend(args(&[b"COUNT", config.count.to_string().as_bytes()]));
    let reply = session.command(&command)?;
    match reply {
        Reply::Error(e) => Err(fail(parts(&[b"SCAN error: ", cstr(&e), b"\n"]))),
        Reply::Array(mut entries) => {
            if entries.len() != 2 {
                return Err(fail(b"Invalid element count from SCAN!\n".to_vec()));
            }
            let keys = entries.pop();
            let position = entries.pop();
            let (Some(Reply::Bulk(position)), Some(Reply::Array(keys))) = (position, keys) else {
                return Err(fail(b"Invalid response types from SCAN!\n".to_vec()));
            };
            *cursor = scan_cursor(&position);
            keys.into_iter()
                .map(|key| match key {
                    Reply::Bulk(key) => Ok(key),
                    _ => Err(fail(b"Invalid key type from SCAN!\n".to_vec())),
                })
                .collect()
        }
        _ => Err(fail(b"Non ARRAY response from SCAN!\n".to_vec())),
    }
}

#[derive(Debug, Clone)]
struct TypeInfo {
    name: Vec<u8>,
    command: Option<&'static [u8]>,
    unit: &'static str,
    count: u64,
    total: u64,
    biggest: u64,
    key: Option<String>,
}
impl TypeInfo {
    fn new(name: &[u8], command: Option<&'static [u8]>, unit: &'static str) -> Self {
        Self {
            name: name.to_vec(),
            command,
            unit,
            count: 0,
            total: 0,
            biggest: 0,
            key: None,
        }
    }
    fn update(&mut self, key: &[u8], size: u64) -> bool {
        self.count = self.count.wrapping_add(1);
        self.total = self.total.wrapping_add(size);
        if self.biggest < size || (self.key.is_none() && self.command.is_some()) {
            self.biggest = size;
            self.key = Some(repr(key));
            true
        } else {
            false
        }
    }
}
#[derive(Debug)]
struct Types {
    entries: Vec<TypeInfo>,
    buckets: Vec<Vec<usize>>,
    growing: Option<Vec<Vec<usize>>>,
    rehash: usize,
}
impl Types {
    fn new() -> Self {
        Self {
            entries: vec![
                TypeInfo::new(b"string", Some(b"STRLEN"), "bytes"),
                TypeInfo::new(b"list", Some(b"LLEN"), "items"),
                TypeInfo::new(b"set", Some(b"SCARD"), "members"),
                TypeInfo::new(b"hash", Some(b"HLEN"), "fields"),
                TypeInfo::new(b"zset", Some(b"ZCARD"), "members"),
                TypeInfo::new(b"stream", Some(b"XLEN"), "entries"),
                TypeInfo::new(b"bitmap", Some(b"BITCOUNT"), "set bits"),
            ],
            buckets: vec![(0..7).collect()],
            growing: None,
            rehash: 0,
        }
    }
    fn step(&mut self, hash: u64) {
        if self.growing.is_none() {
            return;
        }
        let visited = hash as usize & (self.buckets.len() - 1);
        let direct = visited >= self.rehash && !self.buckets[visited].is_empty();
        let index = if direct {
            visited
        } else {
            let mut empty = 10;
            while self.rehash < self.buckets.len() && self.buckets[self.rehash].is_empty() {
                self.rehash += 1;
                empty -= 1;
                if empty == 0 {
                    return;
                }
            }
            if self.rehash == self.buckets.len() {
                return;
            }
            self.rehash
        };
        let moved = std::mem::take(&mut self.buckets[index]);
        if let Some(growing) = &mut self.growing {
            for entry in moved {
                let bucket = type_hash(&self.entries[entry].name) as usize & (growing.len() - 1);
                growing[bucket].push(entry);
            }
        }
        if !direct {
            self.rehash += 1;
        }
        if self.buckets.iter().all(Vec::is_empty)
            && let Some(growing) = self.growing.take()
        {
            self.buckets = growing;
            self.rehash = 0;
        }
    }
    fn find(&mut self, kind: &[u8]) -> Option<usize> {
        let kind = cstr(kind);
        let hash = type_hash(kind);
        // dictFind advances incremental rehashing even on missing keys.
        self.step(hash);
        if let Some(i) = self.entries.iter().position(|t| t.name == kind) {
            return Some(i);
        }
        if kind == b"none" {
            return None;
        }
        // dictAddRaw advances it a second time before resizing/inserting.
        self.step(hash);
        if self.growing.is_none() && self.entries.len() >= self.buckets.len() * 7 {
            let count = ((self.entries.len() + 1) * 5)
                .div_ceil(32)
                .next_power_of_two();
            self.growing = Some(vec![Vec::new(); count]);
            self.rehash = 0;
        }
        let index = self.entries.len();
        self.entries.push(TypeInfo::new(kind, None, "?"));
        let table = self.growing.as_mut().unwrap_or(&mut self.buckets);
        let bucket = hash as usize & (table.len() - 1);
        table[bucket].push(index);
        Some(index)
    }
    fn order(&self) -> Vec<usize> {
        self.buckets
            .iter()
            .skip(self.rehash)
            .flatten()
            .copied()
            .chain(self.growing.iter().flatten().flatten().copied())
            .collect()
    }
}

// SipHash-1-2 with the all-zero dict seed used by redis-cli. Algorithm
// provenance: src/siphash.c, Aumasson/Bernstein/Redis (CC0 dedication).
fn type_hash(bytes: &[u8]) -> u64 {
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
    let mut v = [
        0x736f6d6570736575,
        0x646f72616e646f6d,
        0x6c7967656e657261,
        0x7465646279746573,
    ];
    let mut chunks = bytes.chunks_exact(8);
    for chunk in &mut chunks {
        let mut a = [0; 8];
        a.copy_from_slice(chunk);
        let m = u64::from_le_bytes(a);
        v[3] ^= m;
        round(&mut v);
        v[0] ^= m;
    }
    let mut last = (bytes.len() as u64) << 56;
    for (i, b) in chunks.remainder().iter().enumerate() {
        last |= u64::from(*b) << (8 * i);
    }
    v[3] ^= last;
    round(&mut v);
    v[0] ^= last;
    v[2] ^= 0xff;
    round(&mut v);
    round(&mut v);
    v[0] ^ v[1] ^ v[2] ^ v[3]
}

fn context_error(error: &io::Error) -> (u8, String) {
    (
        match error.kind() {
            io::ErrorKind::UnexpectedEof => 3,
            io::ErrorKind::InvalidData => 4,
            _ => 1,
        },
        error_text(error),
    )
}
fn key_types<C: Commands>(
    session: &mut C,
    keys: &[Vec<u8>],
    types: &mut Types,
) -> Result<Vec<Option<usize>>> {
    for key in keys {
        session.send(&args(&[b"TYPE", key]))?;
    }
    let mut result = Vec::new();
    for key in keys {
        let reply = session.read().map_err(|e| {
            let (code, message) = context_error(&e);
            fail(parts(&[
                b"Error getting type for key '",
                cstr(key),
                format!("' ({code}: {message})\n").as_bytes(),
            ]))
        })?;
        result.push(match reply {
            Reply::Simple(kind) => types.find(&kind),
            Reply::Error(e) => {
                return Err(fail(parts(&[b"TYPE returned an error: ", cstr(&e), b"\n"])));
            }
            other => {
                return Err(fail(parts(&[
                    format!(
                        "Invalid reply type ({}) for TYPE on key '",
                        reply_type(&other)
                    )
                    .as_bytes(),
                    cstr(key),
                    b"'!\n",
                ])));
            }
        });
    }
    Ok(result)
}
fn reply_type(reply: &Reply) -> u8 {
    match reply {
        Reply::Bulk(_) => 1,
        Reply::Array(_) => 2,
        Reply::Integer(_) => 3,
        Reply::Nil => 4,
        Reply::Simple(_) => 5,
        Reply::Error(_) => 6,
        Reply::Double(_) => 7,
        Reply::Boolean(_) => 8,
        Reply::Map(_) => 9,
        Reply::Set(_) => 10,
        Reply::Verbatim(_, _) => 14,
        Reply::Push(_) => 12,
        Reply::BigNumber(_) => 13,
    }
}
fn key_sizes<C: Commands, E: Write>(
    session: &mut C,
    keys: &[Vec<u8>],
    kinds: &[Option<usize>],
    types: &Types,
    memory: bool,
    samples: i64,
    err: &mut E,
) -> Result<Vec<u64>> {
    for (key, kind) in keys.iter().zip(kinds) {
        if let Some(kind) = kind {
            let info = &types.entries[*kind];
            if memory {
                let mut command = args(&[b"MEMORY", b"USAGE", key]);
                if samples != -1 {
                    command.extend(args(&[b"SAMPLES", samples.to_string().as_bytes()]));
                }
                session.send(&command)?;
            } else if let Some(cmd) = info.command {
                session.send(&args(&[cmd, key]))?;
            }
        }
    }
    let mut sizes = Vec::new();
    for (key, kind) in keys.iter().zip(kinds) {
        let Some(kind) = kind else {
            sizes.push(0);
            continue;
        };
        let info = &types.entries[*kind];
        if !memory && info.command.is_none() {
            sizes.push(0);
            continue;
        }
        let reply = session.read().map_err(|e| {
            let (code, message) = context_error(&e);
            fail(parts(&[
                b"Error getting size for key '",
                cstr(key),
                format!("' ({code}: {message})\n").as_bytes(),
            ]))
        })?;
        if let Reply::Integer(size) = reply {
            sizes.push(size as u64)
        } else {
            sizes.push(0);
            err.write_all(&parts(&[
                b"Warning:  ",
                if memory {
                    b"MEMORY USAGE"
                } else {
                    info.command.unwrap_or(b"")
                },
                b" on '",
                cstr(key),
                b"' failed (may have changed type)\n",
            ]))?;
        }
    }
    Ok(sizes)
}

struct Text {
    bytes: Vec<u8>,
    warnings: Vec<u8>,
    lines: usize,
    tty: bool,
}
impl Text {
    fn new(tty: bool) -> Self {
        Self {
            bytes: Vec::new(),
            warnings: Vec::new(),
            lines: 0,
            tty,
        }
    }
    fn raw(&mut self, s: impl AsRef<[u8]>) {
        self.bytes.extend_from_slice(s.as_ref());
    }
    fn line(&mut self, s: impl AsRef<[u8]>) {
        let bytes = s.as_ref();
        if self.tty {
            self.raw(b"\x1b[2K\r");
        }
        if bytes.len() >= 1024 {
            self.warnings
                .extend_from_slice(b"Warning: String was trimmed in cleanPrintln\n");
        }
        let bytes = cstr(&bytes[..bytes.len().min(1023)]);
        self.lines += bytes.iter().filter(|b| **b == b'\n').count() + 1;
        self.raw(bytes);
        self.raw(b"\n");
    }
    fn up(&mut self) {
        self.raw(format!("\x1b[{}A\r", self.lines));
    }
    fn progress(&mut self, sampled: u64, total: u64) {
        let fraction = if total == 0 {
            0.0
        } else {
            (sampled as f64 / total as f64).min(1.0)
        };
        let bar = if self.tty {
            let done = (60.0 * fraction).round() as usize;
            format!(
                "\x1b[32m{}\x1b[31m{}\x1b[39m",
                "|".repeat(done),
                "-".repeat(60 - done)
            )
        } else {
            "keys scanned".to_owned()
        };
        self.line(format!("{:6.2}% {bar}", fraction * 100.0));
        self.line(format!("Keys sampled: {sampled}"));
    }
    fn flush<W: Write, E: Write>(&mut self, out: &mut W, err: &mut E) -> io::Result<()> {
        err.write_all(&self.warnings)?;
        self.warnings.clear();
        out.write_all(&self.bytes)?;
        self.bytes.clear();
        self.lines = 0;
        out.flush()
    }
}
static CANCELLED: AtomicBool = AtomicBool::new(false);
extern "C" fn interrupt(_: libc::c_int) {
    CANCELLED.store(true, Ordering::Relaxed);
}
pub(crate) struct InterruptGuard {
    previous: libc::sighandler_t,
}
impl InterruptGuard {
    pub(crate) fn cancelled(&self) -> bool {
        CANCELLED.load(Ordering::Relaxed)
    }
    pub(crate) fn new() -> Self {
        CANCELLED.store(false, Ordering::Relaxed);
        // SAFETY: handler uses only a lock-free atomic store; signature is SIGINT-compatible.
        let previous =
            unsafe { libc::signal(libc::SIGINT, interrupt as *const () as libc::sighandler_t) };
        Self { previous }
    }
}
impl Drop for InterruptGuard {
    fn drop(&mut self) {
        // SAFETY: restore the process handler captured at mode entry.
        unsafe {
            libc::signal(libc::SIGINT, self.previous);
        }
    }
}
fn sleep(config: &Config, loops: u64) {
    if config.interval != 0.0 && loops.is_multiple_of(100) {
        let micros = crate::input::interval_micros(config.interval) as u32;
        // SAFETY: usleep takes an integer duration and is interrupted by SIGINT like upstream.
        unsafe {
            libc::usleep(micros);
        }
    }
}

pub fn run(session: &mut Session, config: &Config, options: &AnalysisOptions) -> io::Result<u8> {
    let tty = crate::stdio::stdout().is_terminal() || std::env::var_os("FAKETTY").is_some();
    let mut out = crate::stdio::stdout().lock();
    let mut err = crate::stdio::stderr().lock();
    let result = if options.bigkeys {
        big_keys(
            session,
            config,
            false,
            options.samples,
            tty,
            &mut out,
            &mut err,
        )
    } else if options.memkeys {
        big_keys(
            session,
            config,
            true,
            options.samples,
            tty,
            &mut out,
            &mut err,
        )
    } else if options.keystats {
        key_stats(session, config, options, tty, &mut out, &mut err)
    } else if options.hotkeys {
        hot_keys(session, config, tty, &mut out, &mut err)
    } else {
        Ok(())
    };
    match result {
        Ok(()) => Ok(0),
        Err(Failure(message)) => {
            err.write_all(&message)?;
            Ok(1)
        }
    }
}

const BIG_HEADER: &str = "\n# Scanning the entire keyspace to find biggest keys as well as\n# average sizes per key type.  You can use -i 0.1 to sleep 0.1 sec\n# per 100 SCAN commands (not usually needed).\n\n";
const HOT_HEADER: &str = "\n# Scanning the entire keyspace to find hot keys as well as\n# average sizes per key type.  You can use -i 0.1 to sleep 0.1 sec\n# per 100 SCAN commands (not usually needed).\n\n";
const STATS_HEADER: &str = "\n# Scanning the entire keyspace to find the biggest keys and distribution information.\n# Use -i 0.1 to sleep 0.1 sec per 100 SCAN commands (not usually needed).\n# Use --cursor <n> to start the scan at the cursor <n> (usually after a Ctrl-C).\n# Use --top <n> to display <n> top key sizes (default is 10).\n# Ctrl-C to stop the scan.\n\n";
fn big_keys<C: Commands, W: Write, E: Write>(
    session: &mut C,
    config: &Config,
    memory: bool,
    samples: i64,
    tty: bool,
    out: &mut W,
    err: &mut E,
) -> Result<()> {
    let mut refresh = Instant::now();
    let _guard = InterruptGuard::new();
    let mut types = Types::new();
    let total = dbsize(session)?;
    out.write_all(BIG_HEADER.as_bytes())?;
    readonly(session)?;
    no_touch(session)?;
    let mut sampled = 0u64;
    let mut totlen = 0u64;
    let mut cursor = 0;
    let mut loops = 0;
    let mut pct;
    loop {
        pct = percent(100.0 * sampled as f64 / total as f64);
        let keys = scan(session, config, &mut cursor)?;
        loops += 1;
        let kinds = key_types(session, &keys, &mut types)?;
        let sizes = key_sizes(session, &keys, &kinds, &types, memory, samples, err)?;
        for ((key, kind), size) in keys.iter().zip(kinds).zip(sizes) {
            let Some(kind) = kind else { continue };
            let info = &mut types.entries[kind];
            totlen = totlen.wrapping_add(key.len() as u64);
            sampled = sampled.wrapping_add(1);
            if info.update(key, size) && !tty {
                out.write_all(&typed(
                    format!("[{pct}%] Biggest "),
                    &info.name,
                    6,
                    true,
                    format!(
                        " found so far {} with {size} {}\n",
                        info.key.as_deref().unwrap_or(""),
                        if memory { "bytes" } else { info.unit }
                    ),
                ))?;
            }
            if sampled.is_multiple_of(1_000_000) && !tty {
                writeln!(out, "[{pct}%] Sampled {sampled} keys so far")?;
            }
            if tty && refresh.elapsed() > Duration::from_millis(300) {
                refresh = Instant::now();
                let mut text = Text::new(tty);
                text.progress(sampled, total);
                text.line("");
                for i in types.order() {
                    let t = &types.entries[i];
                    if let Some(key) = &t.key {
                        text.line(typed(
                            b"Biggest ",
                            &t.name,
                            9,
                            true,
                            format!(
                                " found so far {key} with {} {}",
                                t.biggest,
                                if memory { "bytes" } else { t.unit }
                            ),
                        ));
                    }
                }
                text.up();
                text.flush(out, err)?;
            }
        }
        sleep(config, loops);
        if CANCELLED.load(Ordering::Relaxed) || cursor == 0 {
            break;
        }
    }
    if tty {
        let mut text = Text::new(tty);
        text.progress(sampled, total);
        let mut clear = Text::new(tty);
        for _ in types.order() {
            clear.line("");
        }
        clear.up();
        text.raw(clear.bytes);
        text.flush(out, err)?;
    }
    out.write_all(b"\n-------- summary -------\n\n")?;
    if !tty {
        if CANCELLED.load(Ordering::Relaxed) {
            write!(out, "[{pct}%] ")?;
        }
        writeln!(out, "Sampled {sampled} keys in the keyspace!")?;
    }
    writeln!(
        out,
        "Total key length in bytes is {totlen} (avg len {:.2})\n",
        if totlen == 0 {
            0.0
        } else {
            totlen as f64 / sampled as f64
        }
    )?;
    for i in types.order() {
        let t = &types.entries[i];
        if let Some(key) = &t.key {
            out.write_all(&typed(
                b"Biggest ",
                &t.name,
                6,
                false,
                format!(
                    " found {key} has {} {}\n",
                    t.biggest,
                    if memory { "bytes" } else { t.unit }
                ),
            ))?;
        }
    }
    writeln!(out)?;
    for i in types.order() {
        let t = &types.entries[i];
        out.write_all(&typed(
            format!("{} ", t.count),
            &t.name,
            0,
            true,
            format!(
                "s with {} {} ({:05.2}% of keys, avg size {:.2})\n",
                t.total,
                if memory { "bytes" } else { t.unit },
                if sampled == 0 {
                    0.0
                } else {
                    100.0 * t.count as f64 / sampled as f64
                },
                if t.count == 0 {
                    0.0
                } else {
                    t.total as f64 / t.count as f64
                }
            ),
        ))?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct KeyInfo {
    size: u64,
    kind: usize,
    key: String,
}
fn update_top(top: &mut Vec<KeyInfo>, key: KeyInfo, limit: u64) {
    if limit != 0
        && top.len() as u64 == limit
        && top.last().is_some_and(|last| key.size <= last.size)
    {
        return;
    }
    let index = top
        .iter()
        .position(|other| key.size > other.size)
        .unwrap_or(top.len());
    top.insert(index, key);
    // Preserve the pinned --top 0 behavior: the first insertion is trimmed.
    if top.len() as u64 == limit.wrapping_add(1) {
        top.pop();
    }
}
#[derive(Default)]
struct LengthDist {
    count: u64,
    total: u64,
    max: u64,
    buckets: [u64; 8],
}
const LENGTH_LIMITS: [u64; 7] = [32, 256, 65536, 1 << 20, 16 << 20, 128 << 20, 512 << 20];
impl LengthDist {
    fn add(&mut self, size: u64) {
        self.count += 1;
        self.total = self.total.wrapping_add(size);
        self.max = self.max.max(size);
        let i = LENGTH_LIMITS
            .iter()
            .position(|bound| size <= *bound)
            .unwrap_or(7);
        self.buckets[i] += 1;
    }
    fn report(&self, text: &mut Text) {
        text.line("Key name length Percentile Total keys");
        text.line("--------------- ---------- -----------");
        let mut total = 0;
        for (i, bound) in LENGTH_LIMITS.iter().enumerate() {
            if self.buckets[i] > 0 {
                total += self.buckets[i];
                text.line(format!(
                    "{:>15} {:9.4}% {total:11}",
                    human(self.max.min(*bound)),
                    100.0 * total as f64 / self.count as f64
                ));
            }
        }
        if total < self.count {
            text.line(format!("           inf {:9.4}% {:11}", 100.0, self.count));
        }
        text.line(format!(
            "Total key length is {} ({} avg)",
            human(self.total),
            self.total
                .checked_div(self.count)
                .map(human)
                .unwrap_or_else(|| "0".to_owned())
        ));
    }
}
struct Stats {
    sampled: u64,
    total_size: u64,
    mem: Types,
    big: Types,
    top: Vec<KeyInfo>,
    length: LengthDist,
    histogram: Histogram<u64>,
}
impl Stats {
    fn new() -> Result<Self> {
        Ok(Self {
            sampled: 0,
            total_size: 0,
            mem: Types::new(),
            big: Types::new(),
            top: Vec::new(),
            length: LengthDist::default(),
            histogram: Histogram::new_with_bounds(1, 1 << 40, 4)
                .map_err(|_| fail(b"Keystats hdr init error\n".to_vec()))?,
        })
    }
    fn report(&self, text: &mut Text, total: u64, limit: u64) {
        text.progress(self.sampled, total);
        text.line(format!("Keys size:    {}", human(self.total_size)));
        text.line("");
        text.line(format!("--- Top {limit} key sizes ---"));
        for (i, key) in self.top.iter().enumerate() {
            let kind = &self.mem.entries[key.kind].name;
            let kind = &kind[..kind.len().min(9)];
            text.line(typed(
                format!("{:3} {:>8} ", i + 1, human(key.size)),
                kind,
                10,
                true,
                format!(" {}", key.key),
            ));
        }
        text.line("");
        text.line("--- Top size per type ---");
        for i in self.mem.order() {
            let t = &self.mem.entries[i];
            if let Some(key) = &t.key {
                text.line(typed(
                    b"",
                    &t.name,
                    10,
                    true,
                    format!(" {key} is {}", human(t.biggest)),
                ));
            }
        }
        text.line("");
        text.line("--- Top length and cardinality per type ---");
        for i in self.big.order() {
            let t = &self.big.entries[i];
            if let Some(key) = &t.key {
                text.line(typed(
                    b"",
                    &t.name,
                    10,
                    true,
                    format!(
                        " {key} has {}",
                        if t.unit == "bytes" {
                            human(t.biggest)
                        } else {
                            format!("{} {}", t.biggest, t.unit)
                        }
                    ),
                ));
            }
        }
    }
    fn histogram_report(&self, text: &mut Text) {
        if self.histogram.is_empty() {
            text.line("No key size samples collected");
            return;
        }
        text.line("Key size Percentile Total keys");
        text.line("-------- ---------- -----------");
        let mut cumulative = 0;
        let mut previous = 0;
        for entry in self.histogram.iter_quantiles(1) {
            cumulative += entry.count_since_last_iteration();
            if cumulative != previous {
                text.line(format!(
                    "{:>8} {:9.4}% {cumulative:11}",
                    human(entry.value_iterated_to()),
                    100.0 * cumulative as f64 / self.histogram.len() as f64
                ));
                previous = cumulative;
            }
        }
        text.line(format!(
            "Note: 0.01% size precision, Mean: {}, StdDeviation: {}",
            human(self.histogram.mean() as u64),
            human(self.histogram.stdev() as u64)
        ));
    }
    fn types_report(&self, text: &mut Text) {
        text.line(
            "Type        Total keys  Keys % Tot size Avg size  Total length/card Avg ln/card",
        );
        text.line(
            "--------- ------------ ------- -------- -------- ------------------ -----------",
        );
        for i in self.mem.order() {
            let t = &self.mem.entries[i];
            if t.count == 0 {
                continue;
            }
            let mut length = " - ".to_owned();
            let mut average = " - ".to_owned();
            if let Some(big) = self.big.entries.iter().find(|b| b.name == t.name)
                && big.command.is_some()
                && big.count != 0
            {
                let avg = big.total as f64 / big.count as f64;
                if big.unit == "bytes" {
                    length = human(big.total);
                    average = human(avg.round() as u64);
                } else {
                    length = format!("{} {}", big.total, big.unit);
                    average = format!("{avg:.2}");
                }
            }
            text.line(typed(
                b"",
                &t.name,
                10,
                true,
                format!(
                    " {:11} {:6.2}% {:>8} {:>8} {:>18} {:>11}",
                    t.count,
                    if self.sampled == 0 {
                        0.0
                    } else {
                        100.0 * t.count as f64 / self.sampled as f64
                    },
                    human(t.total),
                    human(t.total / t.count),
                    length,
                    average
                ),
            ));
        }
    }
}
fn no_match_message(cursor: u64, start: u64) -> &'static str {
    if cursor != 0 {
        "Scan interrupted: no keys matched the specified pattern in the scanned portion."
    } else if start != 0 {
        "No keys matched the specified pattern in the scanned portion of the keyspace."
    } else {
        "No keys matched the specified pattern."
    }
}
fn key_stats<C: Commands, W: Write, E: Write>(
    session: &mut C,
    config: &Config,
    options: &AnalysisOptions,
    tty: bool,
    out: &mut W,
    err: &mut E,
) -> Result<()> {
    let mut refresh = Instant::now();
    let total = dbsize(session)?;
    if total == 0 {
        out.write_all(b"The database is empty.\n")?;
        return Ok(());
    }
    let mut stats = Stats::new()?;
    let _guard = InterruptGuard::new();
    out.write_all(STATS_HEADER.as_bytes())?;
    readonly(session)?;
    no_touch(session)?;
    let mut cursor = options.cursor;
    let mut loops = 0;
    loop {
        let keys = scan(session, config, &mut cursor)?;
        loops += 1;
        let mem_kinds = key_types(session, &keys, &mut stats.mem)?;
        let mem_sizes = key_sizes(
            session,
            &keys,
            &mem_kinds,
            &stats.mem,
            true,
            options.samples,
            err,
        )?;
        let big_kinds = key_types(session, &keys, &mut stats.big)?;
        let big_sizes = key_sizes(
            session,
            &keys,
            &big_kinds,
            &stats.big,
            false,
            options.samples,
            err,
        )?;
        for i in 0..keys.len() {
            let (Some(mem), Some(big)) = (mem_kinds[i], big_kinds[i]) else {
                continue;
            };
            let key = &keys[i];
            let size = mem_sizes[i];
            stats.total_size = stats.total_size.wrapping_add(size);
            stats.sampled += 1;
            update_top(
                &mut stats.top,
                KeyInfo {
                    size,
                    kind: mem,
                    key: repr(key),
                },
                options.top,
            );
            stats.mem.entries[mem].update(key, size);
            stats.big.entries[big].update(key, big_sizes[i]);
            if stats.histogram.record(size).is_err() {
                writeln!(err, "Value {size} not added in the hdr histogram.")?;
            }
            stats.length.add(key.len() as u64);
        }
        if tty && refresh.elapsed() > Duration::from_millis(300) {
            let mut text = Text::new(tty);
            stats.report(&mut text, total, options.top);
            text.up();
            text.flush(out, err)?;
            refresh = Instant::now();
        }
        sleep(config, loops);
        if CANCELLED.load(Ordering::Relaxed) || cursor == 0 {
            break;
        }
    }
    let mut text = Text::new(tty);
    if config.pattern.is_some() && stats.sampled == 0 {
        if tty {
            text.raw(b"\x1b[0J");
        }
        text.line(no_match_message(cursor, options.cursor));
    } else {
        stats.report(&mut text, total, options.top);
        text.line("");
        stats.histogram_report(&mut text);
        text.line("");
        stats.length.report(&mut text);
        text.line("");
        stats.types_report(&mut text);
        if cursor != 0 {
            text.line("");
            text.line("Scan interrupted.");
        }
    }
    if cursor != 0 {
        text.line(format!(
            "Use 'redis-cli --keystats --cursor {cursor}' to restart from the last cursor."
        ));
    }
    text.flush(out, err)?;
    Ok(())
}

fn update_hot(pool: &mut [Option<(u64, String)>; 16], frequency: u64, key: &[u8]) -> Option<usize> {
    let mut i = 0;
    while i < 16 && frequency > pool[i].as_ref().map_or(0, |e| e.0) {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    i -= 1;
    if i != 0 && pool[i].as_ref().is_some_and(|e| e.0 != 0) {
        for j in 0..i {
            pool[j] = pool[j + 1].take();
        }
    }
    pool[i] = Some((frequency, repr(key)));
    Some(i)
}
fn hot_keys<C: Commands, W: Write, E: Write>(
    session: &mut C,
    config: &Config,
    tty: bool,
    out: &mut W,
    err: &mut E,
) -> Result<()> {
    let mut refresh = Instant::now();
    let _guard = InterruptGuard::new();
    let total = dbsize(session)?;
    out.write_all(HOT_HEADER.as_bytes())?;
    readonly(session)?;
    let mut pool: [Option<(u64, String)>; 16] = std::array::from_fn(|_| None);
    let mut sampled = 0u64;
    let mut cursor = 0;
    let mut loops = 0;
    let mut pct;
    loop {
        pct = percent(100.0 * sampled as f64 / total as f64);
        let keys = scan(session, config, &mut cursor)?;
        loops += 1;
        for key in &keys {
            session.send(&args(&[b"OBJECT", b"FREQ", key]))?;
        }
        let mut frequencies = Vec::new();
        for key in &keys {
            let reply = session.read().map_err(|e| {
                let (code, message) = context_error(&e);
                fail(format!(
                    "Error getting freq for key '{}' ({code}: {message})\n",
                    repr(key)
                ))
            })?;
            match reply {
                Reply::Integer(f) => frequencies.push(f as u64),
                Reply::Error(e) => return Err(fail(parts(&[b"Error: ", cstr(&e), b"\n"]))),
                _ => {
                    writeln!(
                        err,
                        "Warning: OBJECT freq on '{}' failed (may have been deleted)",
                        repr(key)
                    )?;
                    frequencies.push(0);
                }
            }
        }
        for (key, frequency) in keys.iter().zip(frequencies) {
            sampled += 1;
            if !tty && sampled.is_multiple_of(1_000_000) {
                writeln!(out, "[{pct}%] Sampled {sampled} keys so far")?;
            }
            if let Some(i) = update_hot(&mut pool, frequency, key)
                && !tty
            {
                writeln!(
                    out,
                    "[{pct}%] Hot key {} found so far with counter {frequency}",
                    pool[i].as_ref().map_or("", |e| e.1.as_str())
                )?;
            }
        }
        if tty && refresh.elapsed() > Duration::from_millis(300) {
            refresh = Instant::now();
            let mut text = Text::new(tty);
            text.progress(sampled, total);
            text.line("");
            for (frequency, key) in pool.iter().rev().flatten() {
                text.line(format!(
                    "hot key found with counter: {frequency}\tkeyname: {key}"
                ));
            }
            text.up();
            text.flush(out, err)?;
        }
        sleep(config, loops);
        if CANCELLED.load(Ordering::Relaxed) || cursor == 0 {
            break;
        }
    }
    if tty {
        let mut text = Text::new(tty);
        text.progress(sampled, total);
        let mut clear = Text::new(tty);
        for _ in 0..=16 {
            clear.line("");
        }
        clear.up();
        text.raw(clear.bytes);
        text.flush(out, err)?;
    }
    out.write_all(b"\n-------- summary -------\n\n")?;
    if !tty {
        if CANCELLED.load(Ordering::Relaxed) {
            write!(out, "[{pct}%] ")?;
        }
        writeln!(out, "Sampled {sampled} keys in the keyspace!")?;
    }
    for (frequency, key) in pool.iter().rev().flatten() {
        writeln!(
            out,
            "hot key found with counter: {frequency}\tkeyname: {key}"
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn name(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }
    #[derive(Default)]
    struct Fixture {
        replies: std::collections::VecDeque<Reply>,
        events: Vec<Vec<Vec<u8>>>,
    }
    impl Commands for Fixture {
        fn send(&mut self, args: &[Vec<u8>]) -> io::Result<()> {
            self.events.push(args.to_vec());
            Ok(())
        }
        fn read(&mut self) -> io::Result<Reply> {
            self.events.push(Vec::new());
            self.replies
                .pop_front()
                .ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
        }
    }
    #[test]
    fn no_touch_error_is_ignored_and_keystats_empty_never_scans() {
        // Original Tcl: key size analysis continues when CLIENT NO-TOUCH is
        // unavailable; keystats exits before scanning an empty database.
        let mut fixture = Fixture {
            replies: [Reply::Error(b"NOPERM denied".to_vec())].into(),
            ..Fixture::default()
        };
        no_touch(&mut fixture).unwrap();
        assert_eq!(fixture.events[0], args(&[b"CLIENT", b"NO-TOUCH", b"ON"]));
        let mut fixture = Fixture {
            replies: [Reply::Integer(0)].into(),
            ..Fixture::default()
        };
        let mut out = Vec::new();
        key_stats(
            &mut fixture,
            &Config::default(),
            &AnalysisOptions::default(),
            true,
            &mut out,
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(out, b"The database is empty.\n");
        assert_eq!(fixture.events, vec![args(&[b"DBSIZE"]), vec![]]);
    }
    #[test]
    fn types_and_sizes_pipeline_preserve_binary_keys_and_skip_deleted() {
        let keys = vec![b"a\0\xff".to_vec(), b"gone".to_vec(), b"bm".to_vec()];
        let mut fixture = Fixture {
            replies: [
                Reply::Simple(b"string".to_vec()),
                Reply::Simple(b"none".to_vec()),
                Reply::Simple(b"bitmap".to_vec()),
                Reply::Integer(4),
                Reply::Integer(0),
            ]
            .into(),
            ..Fixture::default()
        };
        let mut types = Types::new();
        let kinds = key_types(&mut fixture, &keys, &mut types).unwrap();
        assert_eq!(kinds, vec![Some(0), None, Some(6)]);
        assert_eq!(
            fixture.events[..3],
            keys.iter()
                .map(|key| args(&[b"TYPE", key]))
                .collect::<Vec<_>>()
        );
        assert!(fixture.events[3..6].iter().all(Vec::is_empty));
        let sizes = key_sizes(
            &mut fixture,
            &keys,
            &kinds,
            &types,
            false,
            -1,
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(sizes, vec![4, 0, 0]);
        assert_eq!(fixture.events[6], args(&[b"STRLEN", &keys[0]]));
        assert_eq!(fixture.events[7], args(&[b"BITCOUNT", b"bm"]));
    }
    #[test]
    fn histogram_percentiles_and_length_table_match_source() {
        let mut stats = Stats::new().unwrap();
        for size in [1, 100, 1000] {
            stats.histogram.record(size).unwrap();
        }
        let mut text = Text::new(false);
        stats.histogram_report(&mut text);
        assert_eq!(text.bytes,b"Key size Percentile Total keys\n-------- ---------- -----------\n      1B   33.3333%           1\n    100B   66.6667%           2\n   1000B  100.0000%           3\nNote: 0.01% size precision, Mean: 367B, StdDeviation: 449B\n");
        let mut dist = LengthDist::default();
        dist.add(1);
        dist.add(40);
        let mut text = Text::new(false);
        dist.report(&mut text);
        assert_eq!(text.bytes,b"Key name length Percentile Total keys\n--------------- ---------- -----------\n            32B   50.0000%           1\n            40B  100.0000%           2\nTotal key length is 41B (20B avg)\n");
    }
    static MODE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    #[test]
    fn memory_warning_survives_later_type_failure() {
        let _lock = MODE_TEST.lock().unwrap();
        let mut fixture = Fixture {
            replies: [
                Reply::Integer(1),
                Reply::Error(b"ERR This instance has cluster support disabled".to_vec()),
                Reply::Simple(b"OK".to_vec()),
                Reply::Array(vec![
                    Reply::Bulk(b"0".to_vec()),
                    Reply::Array(vec![Reply::Bulk(b"k".to_vec())]),
                ]),
                Reply::Simple(b"string".to_vec()),
                Reply::Nil,
                Reply::Error(b"ERR denied".to_vec()),
            ]
            .into(),
            ..Fixture::default()
        };
        let mut err = Vec::new();
        let result = key_stats(
            &mut fixture,
            &Config::default(),
            &AnalysisOptions::default(),
            false,
            &mut Vec::new(),
            &mut err,
        );
        assert!(result.is_err());
        assert_eq!(
            err,
            b"Warning:  MEMORY USAGE on 'k' failed (may have changed type)\n"
        );
    }
    #[test]
    fn scan_cursor_matches_strtoull_prefix_rules() {
        assert_eq!(scan_cursor(b"1-2"), 1);
        assert_eq!(scan_cursor(b"\x0b +12suffix"), 12);
        assert_eq!(scan_cursor(b"-1suffix"), u64::MAX);
    }
    #[test]
    fn zero_dbsize_concurrent_insert_progress_matches_c_nan() {
        // Exact fake-server regression: DBSIZE 0, then SCAN ["k"].
        // Pinned printf emits a space-padded negative nan, not Rust 00NaN.
        assert_eq!(percent(f64::NAN), " -nan");
        assert_eq!(percent(f64::INFINITY), "  inf");
        assert_eq!(percent(0.0), "00.00");
    }
    #[test]
    fn type_reports_preserve_non_utf8_labels_and_byte_padding() {
        let mut stats = Stats::new().unwrap();
        let i = stats.mem.find(b"x\xff").unwrap();
        stats.mem.entries[i].update(b"k", 100);
        stats.sampled = 1;
        let mut text = Text::new(false);
        stats.types_report(&mut text);
        assert!(
            text.bytes
                .windows(b"x\xff         ".len())
                .any(|w| w == b"x\xff         ")
        );
        assert!(!text.bytes.windows(3).any(|w| w == b"\xef\xbf\xbd"));
    }
    #[test]
    fn binary_size_warning_uses_c_string_bytes() {
        let keys = vec![b"k\xff\0ignored".to_vec()];
        let mut fixture = Fixture {
            replies: [Reply::Nil].into(),
            ..Fixture::default()
        };
        let mut warnings = Vec::new();
        assert_eq!(
            key_sizes(
                &mut fixture,
                &keys,
                &[Some(0)],
                &Types::new(),
                false,
                -1,
                &mut warnings
            )
            .unwrap(),
            vec![0]
        );
        assert_eq!(
            warnings,
            b"Warning:  STRLEN on 'k\xff' failed (may have changed type)\n"
        );
    }
    #[test]
    fn live_refresh_clock_includes_initial_dbsize_time() {
        let _lock = MODE_TEST.lock().unwrap();
        // Regression fixture: initial DBSIZE takes >300ms. Upstream starts
        // refresh_time at entry, so the very first sampled key refreshes live.
        struct Delayed {
            fixture: Fixture,
            first: bool,
        }
        impl Commands for Delayed {
            fn send(&mut self, args: &[Vec<u8>]) -> io::Result<()> {
                self.fixture.send(args)
            }
            fn read(&mut self) -> io::Result<Reply> {
                if self.first {
                    self.first = false;
                    std::thread::sleep(Duration::from_millis(350));
                }
                self.fixture.read()
            }
        }
        let mut fixture = Delayed {
            first: true,
            fixture: Fixture {
                replies: [
                    Reply::Integer(1),
                    Reply::Error(b"ERR This instance has cluster support disabled".to_vec()),
                    Reply::Simple(b"OK".to_vec()),
                    Reply::Array(vec![
                        Reply::Bulk(b"0".to_vec()),
                        Reply::Array(vec![Reply::Bulk(b"k".to_vec())]),
                    ]),
                    Reply::Simple(b"string".to_vec()),
                    Reply::Integer(7),
                ]
                .into(),
                ..Fixture::default()
            },
        };
        let mut out = Vec::new();
        big_keys(
            &mut fixture,
            &Config::default(),
            false,
            -1,
            true,
            &mut out,
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(
            out.windows(b"Keys sampled: 1".len())
                .filter(|w| *w == b"Keys sampled: 1")
                .count(),
            2
        );
    }
    #[test]
    fn module_type_iteration_matches_reference_dictionary() {
        // Minimal regression from fake TYPE modA/modB/modC fixture. Exact
        // summary order observed in the pinned redis-cli executable.
        let mut types = Types::new();
        for kind in [b"modA", b"modB", b"modC"] {
            types.find(kind);
        }
        assert_eq!(
            types
                .order()
                .iter()
                .map(|i| name(&types.entries[*i].name))
                .collect::<Vec<_>>(),
            [
                "modA", "string", "set", "stream", "modB", "modC", "list", "hash", "zset", "bitmap"
            ]
        );
    }
    #[test]
    fn option_defaults_and_order() {
        let mut o = AnalysisOptions::default();
        assert!(!o.enabled());
        assert_eq!(o.samples, -1);
        assert_eq!(o.top, 10);
        let a = args(&[b"--memkeys-samples", b"0", b"--keystats"]);
        assert_eq!(parse_option(&mut o, &a, 0), Ok(Some(2)));
        assert!(o.memkeys && o.keystats);
        assert_eq!(o.samples, 0);
        assert_eq!(parse_option(&mut o, &a, 2), Ok(Some(3)));
        assert_eq!(o.samples, -1);
    }
    #[test]
    fn exact_option_diagnostics() {
        for (flag, value, expected) in [
            (
                b"--top".as_slice(),
                b"-1".as_slice(),
                b"--top should be followed by a positive integer.\n".as_slice(),
            ),
            (b"--cursor", b"bad", b"--cursor conversion error.\n"),
            (
                b"--memkeys-samples",
                b"-1",
                b"--memkeys-samples value should be positive.\n",
            ),
            (
                b"--keystats-samples",
                b"1x",
                b"--keystats-samples conversion error.\n",
            ),
        ] {
            assert_eq!(
                parse_option(&mut AnalysisOptions::default(), &args(&[flag, value]), 0),
                Err(expected.to_vec())
            );
        }
    }
    #[test]
    fn numeric_c_semantics() {
        assert_eq!(number(b"", true), Some(0));
        assert_eq!(number(b" ", true), None);
        assert_eq!(number(b" -1", true), Some(u64::MAX));
        assert_eq!(number(b"18446744073709551616", true), Some(u64::MAX));
        assert_eq!(number(b"9223372036854775808", false), Some(i64::MAX as u64));
    }
    // Original redis-cli.tcl native bitmap/zero-size regressions.
    #[test]
    fn zero_size_biggest_and_native_bitmap() {
        let mut t = Types::new();
        assert!(t.entries[0].update(b"foo", 0));
        assert_eq!(t.entries[0].key.as_deref(), Some("\"foo\""));
        let i = t.find(b"bitmap").unwrap();
        assert_eq!(t.entries[i].command, Some(b"BITCOUNT".as_slice()));
        assert!(t.entries[i].update(b"bitmap:zero", 0));
        assert_eq!(t.entries[i].unit, "set bits");
    }
    #[test]
    fn stable_top_ties_and_zero_limit() {
        let mut top = vec![];
        for (key, size) in [(b"a".as_slice(), 10), (b"b", 10), (b"c", 20), (b"d", 10)] {
            update_top(
                &mut top,
                KeyInfo {
                    size,
                    kind: 0,
                    key: repr(key),
                },
                2,
            );
        }
        assert_eq!(
            top.iter().map(|k| k.key.as_str()).collect::<Vec<_>>(),
            ["\"c\"", "\"a\""]
        );
        let mut top = vec![];
        update_top(
            &mut top,
            KeyInfo {
                size: 1,
                kind: 0,
                key: "a".into(),
            },
            0,
        );
        assert!(top.is_empty());
    }
    #[test]
    fn no_match_resume_and_interrupt() {
        assert_eq!(
            no_match_message(0, 0),
            "No keys matched the specified pattern."
        );
        assert_eq!(
            no_match_message(0, 1),
            "No keys matched the specified pattern in the scanned portion of the keyspace."
        );
        assert_eq!(
            no_match_message(1, 0),
            "Scan interrupted: no keys matched the specified pattern in the scanned portion."
        );
    }
    #[test]
    fn human_sizes_and_clean_terminal_lines() {
        assert_eq!(human(1023), "1023B");
        assert_eq!(human(1024), "1.00K");
        let mut t = Text::new(true);
        t.line("hello");
        assert_eq!(t.bytes, b"\x1b[2K\rhello\n");
        assert_eq!(t.lines, 1);
    }
    #[test]
    fn hot_pool_is_strict_and_preserves_ties() {
        let mut p = std::array::from_fn(|_| None);
        assert_eq!(update_hot(&mut p, 0, b"no"), None);
        update_hot(&mut p, 5, b"first");
        update_hot(&mut p, 5, b"second");
        assert_eq!(p[15], Some((5, "\"first\"".into())));
        assert_eq!(p[14], Some((5, "\"second\"".into())));
    }
}
