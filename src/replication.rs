//! Raw replication preamble, ported from Redis 666220065b7cd5073fde6d176dbd278b510c263c
//! src/redis-cli.c:9385–9458 (`sendSync`). This deliberately does not parse RESP.
use crate::session::Session;
use std::io::{self, Write};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncHeader {
    pub length: Option<u64>,
    pub marker: Option<[u8; 40]>,
    pub full_mode: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncError(pub Vec<u8>);

/// Send SYNC (or flush an already sent PSYNC) and consume only its raw preamble.
/// Errors contain the exact upstream stderr bytes; successful PSYNC diagnostics
/// are written immediately to `diagnostic`, including any retained CR.
pub fn send_sync(
    session: &mut Session,
    send_sync: bool,
    diagnostic: &mut dyn Write,
) -> Result<SyncHeader, SyncError> {
    send_sync_io(session, send_sync, diagnostic)
}

trait SyncIo {
    fn write_sync(&mut self, bytes: &[u8]) -> io::Result<()>;
    fn read_byte(&mut self, byte: &mut [u8; 1]) -> io::Result<usize>;
}
impl SyncIo for Session {
    fn write_sync(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.write_raw(bytes)
    }
    fn read_byte(&mut self, byte: &mut [u8; 1]) -> io::Result<usize> {
        self.read_raw(byte)
    }
}

fn header(io: &mut impl SyncIo, psync: bool) -> Result<Vec<u8>, SyncError> {
    let mut line = Vec::new();
    loop {
        let mut byte = [0];
        if !matches!(io.read_byte(&mut byte), Ok(1)) {
            return Err(SyncError(if psync {
                b"Error reading bulk length while PSYNCing\n".to_vec()
            } else {
                b"Error reading bulk length while SYNCing\n".to_vec()
            }));
        }
        if byte[0] == b'\n' {
            if !line.is_empty() {
                return Ok(line);
            }
        } else {
            line.push(byte[0]);
            // C reserves one byte of its 4096-byte buffer for NUL. It returns
            // immediately at this limit, leaving the rest (even LF) unread.
            if line.len() == 4095 {
                return Ok(line);
            }
        }
    }
}

fn c_string(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())]
}

// strtoull(base 10), including C whitespace, prefixes, signed negation and
// ERANGE saturation. No locale-dependent byte is whitespace in the C locale.
fn unsigned_prefix(bytes: &[u8]) -> u64 {
    let mut bytes = bytes;
    while bytes
        .first()
        .is_some_and(|b| b" \t\n\r\x0b\x0c".contains(b))
    {
        bytes = &bytes[1..];
    }
    let negative = bytes.first() == Some(&b'-');
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        bytes = &bytes[1..];
    }
    let mut value = 0u64;
    let mut overflow = false;
    for &byte in bytes.iter().take_while(|b| b.is_ascii_digit()) {
        match value
            .checked_mul(10)
            .and_then(|v| v.checked_add(u64::from(byte - b'0')))
        {
            Some(v) => value = v,
            None => overflow = true,
        }
    }
    if overflow {
        u64::MAX
    } else if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

fn send_sync_io(
    io: &mut impl SyncIo,
    send_sync: bool,
    diagnostic: &mut dyn Write,
) -> Result<SyncHeader, SyncError> {
    io.write_sync(if send_sync { b"SYNC\r\n" } else { b"" })
        .map_err(|_| SyncError(b"Error writing to master\n".to_vec()))?;
    let mut line = header(io, false)?;
    if line.first() == Some(&b'-') {
        let mut error = b"SYNC with master failed: ".to_vec();
        error.extend_from_slice(c_string(&line));
        error.push(b'\n');
        return Err(SyncError(error));
    }
    let partial = line.starts_with(b"+CONTINUE");
    if partial || line.starts_with(b"+FULLRESYNC") {
        // Upstream ignores fprintf errors and still reads the second line.
        let _ = diagnostic.write_all(b"PSYNC replied ");
        let _ = diagnostic.write_all(c_string(&line));
        let _ = diagnostic.write_all(b"\n");
        line = header(io, true)?;
        if partial {
            return Ok(SyncHeader {
                length: None,
                marker: None,
                full_mode: false,
            });
        }
    }
    if line.get(1..5) == Some(b"EOF:") {
        let suffix = c_string(&line[5..]);
        if suffix.len() >= 40 {
            let mut marker = [0; 40];
            marker.copy_from_slice(&suffix[..40]);
            return Ok(SyncHeader {
                length: None,
                marker: Some(marker),
                full_mode: true,
            });
        }
    }
    let length = unsigned_prefix(line.get(1..).unwrap_or_default());
    Ok(SyncHeader {
        length: (length != 0).then_some(length),
        marker: (length == 0).then_some([0; 40]),
        full_mode: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};
    struct Peer {
        input: Cursor<Vec<u8>>,
        written: Vec<u8>,
        fail_write: bool,
    }
    impl SyncIo for Peer {
        fn write_sync(&mut self, bytes: &[u8]) -> io::Result<()> {
            if self.fail_write {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            self.written.extend_from_slice(bytes);
            Ok(())
        }
        fn read_byte(&mut self, byte: &mut [u8; 1]) -> io::Result<usize> {
            self.input.read(byte)
        }
    }
    fn peer(bytes: &[u8]) -> Peer {
        Peer {
            input: Cursor::new(bytes.to_vec()),
            written: Vec::new(),
            fail_write: false,
        }
    }
    // Migrated unchanged assertions formerly in modes.rs, now exercising the
    // shared raw preamble parser rather than an independent stricter grammar.
    #[test]
    fn replication_header_distinguishes_length_and_eof_delimiter() {
        let h = send_sync_io(&mut peer(b"$42\r\n"), false, &mut Vec::new()).unwrap();
        assert_eq!(h.length, Some(42));
        assert_eq!(h.marker, None);
        let h = send_sync_io(
            &mut peer(b"$EOF:0123456789012345678901234567890123456789\r\n"),
            false,
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(h.length, None);
        assert_eq!(h.marker, Some(*b"0123456789012345678901234567890123456789"));
    }
    // Source-derived assertions: pinned redis-cli.c sendSync, not RESP grammar.
    #[test]
    fn numeric_prefix_and_strtoull_edges() {
        for (bytes, expected) in [
            (&b"12junk"[..], 12),
            (b" \t\r\x0b\x0c+42", 42),
            (b"-1", u64::MAX),
            (b"-18446744073709551615", 1),
            (b"18446744073709551616", u64::MAX),
            (b"-18446744073709551616", u64::MAX),
            (b"0x20", 0),
            (b"+x", 0),
            (b"12\0more", 12),
            (b"", 0),
        ] {
            assert_eq!(unsigned_prefix(bytes), expected, "{bytes:?}");
        }
    }
    #[test]
    fn skips_only_leading_lf_and_preserves_payload() {
        let mut p = peer(b"\n\n$12suffix\r\nPAYLOAD");
        let h = send_sync_io(&mut p, true, &mut Vec::new()).unwrap();
        assert_eq!(h.length, Some(12));
        assert_eq!(p.written, b"SYNC\r\n");
        assert_eq!(
            &p.input.get_ref()[p.input.position() as usize..],
            b"PAYLOAD"
        );
        let mut p = peer(b"\r\n$12\r\n");
        assert_eq!(
            send_sync_io(&mut p, false, &mut Vec::new()).unwrap().marker,
            Some([0; 40])
        );
        assert!(p.written.is_empty());
    }
    #[test]
    fn errors_are_raw_c_strings_and_second_line_is_not_error_checked() {
        let mut p = peer(b"-ERR \xff\r\n");
        assert_eq!(
            send_sync_io(&mut p, true, &mut Vec::new()),
            Err(SyncError(
                b"SYNC with master failed: -ERR \xff\r\n".to_vec()
            ))
        );
        let mut p = peer(b"-ERR\0hidden\r\n");
        assert_eq!(
            send_sync_io(&mut p, true, &mut Vec::new()),
            Err(SyncError(b"SYNC with master failed: -ERR\n".to_vec()))
        );
        let mut p = peer(b"+FULLRESYNC suffix\r\n-ERR\r\n");
        let mut diag = Vec::new();
        assert_eq!(
            send_sync_io(&mut p, false, &mut diag).unwrap().marker,
            Some([0; 40])
        );
        assert_eq!(diag, b"PSYNC replied +FULLRESYNC suffix\r\n");
    }
    #[test]
    fn continue_requires_second_line_even_without_rdb() {
        let mut p = peer(b"+CONTINUE extra\r\n\n*1\r\nrest");
        let mut diag = Vec::new();
        assert_eq!(
            send_sync_io(&mut p, false, &mut diag).unwrap(),
            SyncHeader {
                length: None,
                marker: None,
                full_mode: false
            }
        );
        assert_eq!(diag, b"PSYNC replied +CONTINUE extra\r\n");
        assert_eq!(&p.input.get_ref()[p.input.position() as usize..], b"rest");
        let mut p = peer(b"+CONTINUE\r\n");
        assert_eq!(
            send_sync_io(&mut p, false, &mut Vec::new()),
            Err(SyncError(
                b"Error reading bulk length while PSYNCing\n".to_vec()
            ))
        );
    }
    #[test]
    fn eof_marker_exactly_forty_and_numeric_zero_marker() {
        let marker = [b'x'; 40];
        let mut bytes = b"$EOF:".to_vec();
        bytes.extend(marker);
        bytes.extend(b"extra\r\npayload");
        let mut p = peer(&bytes);
        assert_eq!(
            send_sync_io(&mut p, true, &mut Vec::new()).unwrap().marker,
            Some(marker)
        );
        for bytes in [
            &b"$EOF:short\r\n"[..],
            b"$0\r\n",
            b"$\r\n",
            b"$EOF:123\0hiddenhiddenhiddenhiddenhiddenhiddenhidden\r\n",
        ] {
            assert_eq!(
                send_sync_io(&mut peer(bytes), true, &mut Vec::new())
                    .unwrap()
                    .marker,
                Some([0; 40])
            );
        }
    }
    #[test]
    fn header_limit_leaves_newline_unconsumed() {
        let mut bytes = b"$1".to_vec();
        bytes.resize(4095, b'x');
        bytes.extend(b"\nrest");
        let mut p = peer(&bytes);
        assert_eq!(
            send_sync_io(&mut p, true, &mut Vec::new()).unwrap().length,
            Some(1)
        );
        assert_eq!(p.input.position(), 4095);
        assert_eq!(&p.input.get_ref()[4095..], b"\nrest");
    }
    #[test]
    fn read_and_write_failure_diagnostics() {
        for bytes in [&b""[..], b"\n", b"$123"] {
            assert_eq!(
                send_sync_io(&mut peer(bytes), true, &mut Vec::new()),
                Err(SyncError(
                    b"Error reading bulk length while SYNCing\n".to_vec()
                ))
            );
        }
        let mut p = peer(b"");
        p.fail_write = true;
        for send in [true, false] {
            assert_eq!(
                send_sync_io(&mut p, send, &mut Vec::new()),
                Err(SyncError(b"Error writing to master\n".to_vec()))
            );
        }
    }
}
