//! Binary-safe RESP reader and command encoder.
use std::io::{self, BufRead, Write};

#[cfg(not(all(windows, target_env = "gnu")))]
use libc::strtod as reply_strtod;

// MinGW's C99 stdlib.h redirects strtod to this standard runtime function;
// libc::strtod instead binds the legacy MSVCRT entry point on GNU Windows.
// This is libmingwex, not a Redis/hiredis parser or subprocess wrapper.
#[cfg(all(windows, target_env = "gnu"))]
#[link(name = "mingwex")]
unsafe extern "C" {
    #[link_name = "__mingw_strtod"]
    fn reply_strtod(input: *const libc::c_char, end: *mut *mut libc::c_char) -> libc::c_double;
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Simple(Vec<u8>),
    Error(Vec<u8>),
    Integer(i64),
    Bulk(Vec<u8>),
    Nil,
    Array(Vec<Reply>),
    Map(Vec<(Reply, Reply)>),
    Set(Vec<Reply>),
    Double(Vec<u8>),
    Boolean(bool),
    BigNumber(Vec<u8>),
    Verbatim(Vec<u8>, Vec<u8>),
    Push(Vec<Reply>),
}
const MAX_ELEMENTS: usize = u32::MAX as usize;
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn line<R: BufRead>(reader: &mut R) -> io::Result<Vec<u8>> {
    let mut line = Vec::new();
    loop {
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if line.ends_with(b"\r\n") {
            line.truncate(line.len() - 2);
            return Ok(line);
        }
    }
}
fn number(s: &[u8]) -> io::Result<i64> {
    if s.is_empty()
        || s == b"-0"
        || s[0] == b'+'
        || (s.len() > 1 && s[0] == b'0')
        || (s.starts_with(b"-0") && s.len() > 2)
    {
        return Err(invalid("Bad integer value"));
    }
    let t = std::str::from_utf8(s).map_err(|_| invalid("Bad integer value"))?;
    if !s
        .iter()
        .enumerate()
        .all(|(i, b)| b.is_ascii_digit() || (i == 0 && *b == b'-'))
    {
        return Err(invalid("Bad integer value"));
    }
    t.parse().map_err(|_| invalid("Bad integer value"))
}
enum Item {
    Value(Reply),
    Aggregate(u8, usize),
}
struct Frame {
    tag: u8,
    expected: usize,
    values: Vec<Reply>,
}
fn aggregate(tag: u8, values: Vec<Reply>) -> Reply {
    match tag {
        b'*' => Reply::Array(values),
        b'~' => Reply::Set(values),
        b'>' => Reply::Push(values),
        _ => {
            let mut pairs = Vec::new();
            let mut values = values.into_iter();
            while let (Some(key), Some(value)) = (values.next(), values.next()) {
                pairs.push((key, value));
            }
            Reply::Map(pairs)
        }
    }
}
pub fn read_reply<R: BufRead>(reader: &mut R) -> io::Result<Reply> {
    let mut stack: Vec<Frame> = Vec::new();
    loop {
        let mut value = match read_item(reader)? {
            Item::Value(reply) => reply,
            Item::Aggregate(tag, expected) => {
                stack.try_reserve(1).map_err(|_| invalid("Out of memory"))?;
                stack.push(Frame {
                    tag,
                    expected,
                    values: Vec::new(),
                });
                continue;
            }
        };
        loop {
            let Some(frame) = stack.last_mut() else {
                return Ok(value);
            };
            frame
                .values
                .try_reserve(1)
                .map_err(|_| invalid("Out of memory"))?;
            frame.values.push(value);
            if frame.values.len() != frame.expected {
                break;
            }
            if let Some(frame) = stack.pop() {
                value = aggregate(frame.tag, frame.values);
            } else {
                return Err(invalid("Invalid aggregate parser state"));
            }
        }
    }
}
fn protocol_byte(byte: u8) -> io::Error {
    let escaped = match byte {
        b'\\' => "\\\\".to_owned(),
        b'"' => "\\\"".to_owned(),
        b'\n' => "\\n".to_owned(),
        b'\r' => "\\r".to_owned(),
        b'\t' => "\\t".to_owned(),
        7 => "\\a".to_owned(),
        8 => "\\b".to_owned(),
        32..=126 => (byte as char).to_string(),
        _ => format!("\\x{byte:02x}"),
    };
    invalid(&format!(
        "Protocol error, got \"{escaped}\" as reply type byte"
    ))
}
fn read_item<R: BufRead>(r: &mut R) -> io::Result<Item> {
    let mut tag = [0];
    r.read_exact(&mut tag)?;
    if !matches!(
        tag[0],
        b'+' | b'-' | b':' | b'_' | b'#' | b',' | b'(' | b'$' | b'=' | b'*' | b'%' | b'~' | b'>'
    ) {
        return Err(protocol_byte(tag[0]));
    }
    let s = line(r)?;
    let reply = match tag[0] {
        b'+' | b'-' => {
            if s.iter().any(|byte| matches!(byte, b'\r' | b'\n')) {
                return Err(invalid("Bad simple string value"));
            }
            if tag[0] == b'+' {
                Reply::Simple(s)
            } else {
                Reply::Error(s)
            }
        }
        b':' => Reply::Integer(number(&s)?),
        b'_' => {
            if !s.is_empty() {
                return Err(invalid("Bad nil value"));
            }
            Reply::Nil
        }
        b'#' if s == b"t" || s == b"T" => Reply::Boolean(true),
        b'#' if s == b"f" || s == b"F" => Reply::Boolean(false),
        b'#' => return Err(invalid("Bad bool value")),
        b',' => {
            if s.len() >= 326 {
                return Err(invalid("Double value is too large"));
            }
            let special = s.eq_ignore_ascii_case(b"inf")
                || s.eq_ignore_ascii_case(b"-inf")
                || s.eq_ignore_ascii_case(b"nan")
                || s.eq_ignore_ascii_case(b"-nan");
            if !special {
                let mut terminated = s.clone();
                terminated.push(0);
                let mut end = std::ptr::null_mut();
                // SAFETY: terminated is NUL terminated; end receives a pointer inside it.
                let value = unsafe { reply_strtod(terminated.as_ptr().cast(), &mut end) };
                if s.is_empty()
                    || !value.is_finite()
                    || end as usize != terminated.as_ptr() as usize + s.len()
                {
                    return Err(invalid("Bad double value"));
                }
            }
            Reply::Double(s)
        }
        b'(' => {
            if !s
                .iter()
                .enumerate()
                .all(|(i, b)| b.is_ascii_digit() || (i == 0 && *b == b'-'))
            {
                return Err(invalid("Bad bignum value"));
            }
            Reply::BigNumber(s)
        }
        b'$' | b'=' => {
            let n = number(&s).map_err(|_| invalid("Bad bulk string length"))?;
            if n == -1 {
                return Ok(Item::Value(Reply::Nil));
            }
            let n = usize::try_from(n).map_err(|_| invalid("Bulk string length out of range"))?;
            let mut data = Vec::new();
            let mut remaining = n;
            let mut bytes = [0; 16384];
            while remaining > 0 {
                let size = r.read(&mut bytes[..remaining.min(16384)])?;
                if size == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                data.try_reserve(size)
                    .map_err(|_| invalid("Out of memory"))?;
                data.extend_from_slice(&bytes[..size]);
                remaining -= size;
            }
            // hiredis consumes, but deliberately does not validate, these two bytes.
            let mut end = [0; 2];
            r.read_exact(&mut end)?;
            if tag[0] == b'=' {
                if data.len() < 4 || data[3] != b':' {
                    return Err(invalid(
                        "Verbatim string 4 bytes of content type are missing or incorrectly encoded.",
                    ));
                }
                Reply::Verbatim(data[..3].to_vec(), data[4..].to_vec())
            } else {
                Reply::Bulk(data)
            }
        }
        b'*' | b'%' | b'~' | b'>' => {
            let n = number(&s).map_err(|_| invalid("Bad multi-bulk length"))?;
            if n == -1 {
                return Ok(Item::Value(Reply::Nil));
            }
            let n = usize::try_from(n).map_err(|_| invalid("Multi-bulk length out of range"))?;
            if n > MAX_ELEMENTS {
                return Err(invalid("Multi-bulk length out of range"));
            }
            let expected = if tag[0] == b'%' {
                n.checked_mul(2)
                    .ok_or_else(|| invalid("Multi-bulk length out of range"))?
            } else {
                n
            };
            if expected == 0 {
                aggregate(tag[0], Vec::new())
            } else {
                return Ok(Item::Aggregate(tag[0], expected));
            }
        }
        _ => return Err(protocol_byte(tag[0])),
    };
    Ok(Item::Value(reply))
}
pub fn write_command<W: Write>(writer: &mut W, args: &[Vec<u8>]) -> io::Result<()> {
    write!(writer, "*{}\r\n", args.len())?;
    for arg in args {
        write!(writer, "${}\r\n", arg.len())?;
        writer.write_all(arg)?;
        writer.write_all(b"\r\n")?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binary_and_pipeline() {
        let mut r = &b"$3\r\n\0\xffx\r\n:42\r\n"[..];
        assert_eq!(read_reply(&mut r).unwrap(), Reply::Bulk(vec![0, 255, b'x']));
        assert_eq!(read_reply(&mut r).unwrap(), Reply::Integer(42));
    }
    #[test]
    fn rejects_malformed() {
        for frame in [
            b":01\r\n".as_slice(),
            b"#yes\r\n",
            b"=3\r\nabc\r\n",
            b"*-2\r\n",
            b":9223372036854775808\r\n",
        ] {
            assert!(read_reply(&mut &frame[..]).is_err(), "{frame:?}");
        }
    }
    #[test]
    fn accepts_deep_upstream_aggregate() {
        let mut frame = b"*1\r\n".repeat(130);
        frame.extend_from_slice(b"_\r\n");
        assert!(read_reply(&mut frame.as_slice()).is_ok());
    }
    #[test]
    fn encode_binary() {
        let mut out = Vec::new();
        write_command(&mut out, &[b"SET".to_vec(), vec![0, 255]]).unwrap();
        assert_eq!(out, b"*2\r\n$3\r\nSET\r\n$2\r\n\0\xff\r\n");
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;
    #[test]
    fn resp3_types_and_fragmentation() {
        let frame=b"%2\r\n+k\r\n~3\r\n#T\r\n,1.250\r\n(123456789012345678901\r\n+v\r\n>2\r\n=7\r\ntxt:abc\r\n_\r\n";
        let expected = Reply::Map(vec![
            (
                Reply::Simple(b"k".to_vec()),
                Reply::Set(vec![
                    Reply::Boolean(true),
                    Reply::Double(b"1.250".to_vec()),
                    Reply::BigNumber(b"123456789012345678901".to_vec()),
                ]),
            ),
            (
                Reply::Simple(b"v".to_vec()),
                Reply::Push(vec![
                    Reply::Verbatim(b"txt".to_vec(), b"abc".to_vec()),
                    Reply::Nil,
                ]),
            ),
        ]);
        for capacity in 1..=frame.len() {
            let mut reader = std::io::BufReader::with_capacity(capacity, frame.as_slice());
            assert_eq!(read_reply(&mut reader).unwrap(), expected);
        }
    }
    #[test]
    fn every_truncation_is_eof() {
        let frame = b"*2\r\n$3\r\na\0b\r\n:42\r\n";
        for end in 0..frame.len() {
            assert_eq!(
                read_reply(&mut &frame[..end]).unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
        }
    }
    #[test]
    fn integer_extremes() {
        assert_eq!(
            read_reply(&mut b":-9223372036854775808\r\n".as_slice()).unwrap(),
            Reply::Integer(i64::MIN)
        );
        assert_eq!(
            read_reply(&mut b":9223372036854775807\r\n".as_slice()).unwrap(),
            Reply::Integer(i64::MAX)
        );
    }
}

#[cfg(test)]
mod hiredis_tests {
    use super::*;
    // Migrated from deps/hiredis/test.c test_reply_reader, Redis commit
    // 666220065b7cd5073fde6d176dbd278b510c263c (lines 464-833).
    // Preserve frame bytes and type/value/error assertions. Blocking BufRead
    // replaces feed/getReply, so fragmentation is tested using capacity 1.
    #[test]
    fn upstream_malformed_errors() {
        for (frame, message) in [
            (b":9223372036854775808\r\n".as_slice(), "Bad integer value"),
            (b":-9223372036854775809\r\n", "Bad integer value"),
            (b"*-2\r\n+asdf\r\n", "Multi-bulk length out of range"),
            (b"$-2\r\nasdf\r\n", "Bulk string length out of range"),
            (b",3.14159\x00265358979323846\r\n", "Bad double value"),
            (b"_nil\r\n", "Bad nil value"),
            (b"#foobar\r\n", "Bad bool value"),
        ] {
            let mut reader = frame;
            let error = read_reply(&mut reader).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert_eq!(error.to_string(), message);
        }
    }
    #[test]
    fn unknown_tag_errors_before_waiting_for_line() {
        assert_eq!(
            read_reply(&mut b"@".as_slice()).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
    #[test]
    fn upstream_nested_multibulk() {
        let mut frame = b"*1\r\n".repeat(128);
        frame.extend_from_slice(b"$6\r\nLOLWUT\r\n");
        let root = read_reply(&mut frame.as_slice()).unwrap();
        let mut current = &root;
        for _ in 0..128 {
            let Reply::Array(v) = current else {
                panic!("expected array")
            };
            assert_eq!(v.len(), 1);
            current = &v[0];
        }
        assert_eq!(current, &Reply::Bulk(b"LOLWUT".to_vec()));
    }
    #[test]
    fn upstream_resp3_scalar_frames() {
        for (frame, expected) in [
            (
                b"=10\r\ntxt:LOLWUT\r\n".as_slice(),
                Reply::Verbatim(b"txt".to_vec(), b"LOLWUT".to_vec()),
            ),
            (
                b",3.14159265358979323846\r\n",
                Reply::Double(b"3.14159265358979323846".to_vec()),
            ),
            (b",inf\r\n", Reply::Double(b"inf".to_vec())),
            (b",nan\r\n", Reply::Double(b"nan".to_vec())),
            (b",-nan\r\n", Reply::Double(b"-nan".to_vec())),
            (b"_\r\n", Reply::Nil),
            (b"#t\r\n", Reply::Boolean(true)),
            (b"#f\r\n", Reply::Boolean(false)),
            (
                b"(3492890328409238509324850943850943825024385\r\n",
                Reply::BigNumber(b"3492890328409238509324850943850943825024385".to_vec()),
            ),
            (b"*0\r\n", Reply::Array(vec![])),
        ] {
            assert_eq!(
                read_reply(&mut std::io::BufReader::with_capacity(1, frame)).unwrap(),
                expected
            );
        }
    }
    #[test]
    fn upstream_resp3_aggregate_frames() {
        for (frame, expected) in [
            (
                b">2\r\n$6\r\nLOLWUT\r\n:42\r\n".as_slice(),
                Reply::Push(vec![Reply::Bulk(b"LOLWUT".to_vec()), Reply::Integer(42)]),
            ),
            (
                b"%2\r\n+first\r\n:123\r\n$6\r\nsecond\r\n#t\r\n",
                Reply::Map(vec![
                    (Reply::Simple(b"first".to_vec()), Reply::Integer(123)),
                    (Reply::Bulk(b"second".to_vec()), Reply::Boolean(true)),
                ]),
            ),
            (
                b"~5\r\n+orange\r\n$5\r\napple\r\n#f\r\n:100\r\n:999\r\n",
                Reply::Set(vec![
                    Reply::Simple(b"orange".to_vec()),
                    Reply::Bulk(b"apple".to_vec()),
                    Reply::Boolean(false),
                    Reply::Integer(100),
                    Reply::Integer(999),
                ]),
            ),
            (
                b"*1\r\n,3.14159265358979323846\r\n",
                Reply::Array(vec![Reply::Double(b"3.14159265358979323846".to_vec())]),
            ),
        ] {
            let mut reader = frame;
            assert_eq!(read_reply(&mut reader).unwrap(), expected);
        }
    }
}

#[cfg(test)]
mod parser_parity_regressions {
    use super::*;
    #[test]
    fn accepts_upstream_bulk_trailer_and_rejects_simple_embedded_linefeed() {
        assert_eq!(
            read_reply(&mut b"$2\r\nxx!!".as_slice()).unwrap(),
            Reply::Bulk(b"xx".to_vec())
        );
        for frame in [b"+a\nb\r\n".as_slice(), b"-ERR a\nb\r\n"] {
            assert_eq!(
                read_reply(&mut &frame[..]).unwrap_err().to_string(),
                "Bad simple string value"
            );
        }
    }
    #[test]
    fn accepts_c_double_syntax_and_exact_large_double_error() {
        assert_eq!(
            read_reply(&mut b",0x1p2\r\n".as_slice()).unwrap(),
            Reply::Double(b"0x1p2".to_vec())
        );
        let frame = [b",".as_slice(), b"1".repeat(326).as_slice(), b"\r\n"].concat();
        assert_eq!(
            read_reply(&mut frame.as_slice()).unwrap_err().to_string(),
            "Double value is too large"
        );
    }
    // Provenance: parent Windows standard-C99 MinGW strtod oracle,
    // artifacts/windows-adapter-root-checks/c99-strtod-oracle.{c,stdout}.
    // These are RESP frames, not calls to a reference CLI/parser wrapper.
    #[test]
    fn c99_hex_double_finite_rounding_and_underflow_preserve_frame_bytes() {
        for payload in [
            b"0x1p2".as_slice(),
            b"0X.8p+1",
            b"0x1.fffffffffffff7p1023",
            b"0x1p-99999",
            b"0x0p99999",
            b"1.25",
            b" 0x1p2",
        ] {
            let frame = [b",".as_slice(), payload, b"\r\n+NEXT\r\n"].concat();
            let mut input = frame.as_slice();
            assert_eq!(
                read_reply(&mut input).unwrap(),
                Reply::Double(payload.to_vec())
            );
            assert_eq!(
                read_reply(&mut input).unwrap(),
                Reply::Simple(b"NEXT".to_vec())
            );
        }
    }
    #[test]
    fn c99_hex_double_overflow_and_incomplete_consumption_are_bad_frames() {
        for payload in [b"0x1.fffffffffffff8p1023".as_slice(), b"0x1p+", b"0x1p2 "] {
            let frame = [b",".as_slice(), payload, b"\r\n"].concat();
            let error = read_reply(&mut frame.as_slice()).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert_eq!(error.to_string(), "Bad double value");
        }
    }
    #[test]
    fn incomplete_large_headers_are_not_rejected_by_lower_private_caps() {
        for frame in [b"*1048577\r\n".as_slice(), b"$536870913\r\n"] {
            assert_eq!(
                read_reply(&mut &frame[..]).unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
        }
    }
    #[test]
    fn deep_aggregates_and_unknown_byte_match_hiredis() {
        let frame = [b"*1\r\n".repeat(300), b"_\r\n".to_vec()].concat();
        let mut reply = read_reply(&mut frame.as_slice()).unwrap();
        let mut count = 0;
        while let Reply::Array(mut children) = reply {
            reply = children.remove(0);
            count += 1;
        }
        assert_eq!(count, 300);
        assert_eq!(
            read_reply(&mut b"x".as_slice()).unwrap_err().to_string(),
            "Protocol error, got \"x\" as reply type byte"
        );
    }
}
