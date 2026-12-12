//! Binary-safe RESP reader and command encoder.
use std::io::{self, BufRead, Write};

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
const MAX_DEPTH: usize = 128;
const MAX_BYTES: usize = 512 * 1024 * 1024;
const MAX_ELEMENTS: usize = 1_048_576;
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn line<R: BufRead>(r: &mut R) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let b = r.fill_buf()?;
        if b.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Incomplete RESP line",
            ));
        }
        let n = b
            .iter()
            .position(|&v| v == b'\n')
            .map_or(b.len(), |v| v + 1);
        if out.len().saturating_add(n) > MAX_BYTES {
            return Err(invalid("RESP line too large"));
        }
        out.extend_from_slice(&b[..n]);
        r.consume(n);
        if out.last() == Some(&b'\n') {
            break;
        }
    }
    if !out.ends_with(b"\r\n") {
        return Err(invalid("Invalid RESP line ending"));
    }
    out.truncate(out.len() - 2);
    Ok(out)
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
pub fn read_reply<R: BufRead>(reader: &mut R) -> io::Result<Reply> {
    parse(reader, 0)
}
fn parse<R: BufRead>(r: &mut R, depth: usize) -> io::Result<Reply> {
    if depth > MAX_DEPTH {
        return Err(invalid("RESP nesting limit exceeded"));
    }
    let mut tag = [0];
    r.read_exact(&mut tag)?;
    let s = line(r)?;
    Ok(match tag[0] {
        b'+' | b'-' => {
            if s.iter().any(|b| *b == b'\r' || *b == b'\n') {
                return Err(invalid("Bad simple string value"));
            }
            if tag[0] == b'+' {
                Reply::Simple(s)
            } else {
                Reply::Error(s)
            }
        }
        b':' => Reply::Integer(number(&s)?),
        b'_' if s.is_empty() => Reply::Nil,
        b'#' if s == b"t" || s == b"T" => Reply::Boolean(true),
        b'#' if s == b"f" || s == b"F" => Reply::Boolean(false),
        b',' => {
            let t = std::str::from_utf8(&s).map_err(|_| invalid("Bad double value"))?;
            let special = matches!(
                t.to_ascii_lowercase().as_str(),
                "inf" | "-inf" | "nan" | "-nan"
            );
            if s.len() >= 326 || (!special && !t.parse::<f64>().is_ok_and(|n| n.is_finite())) {
                return Err(invalid("Bad double value"));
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
            let n = number(&s)?;
            if n == -1 {
                return Ok(Reply::Nil);
            }
            let n = usize::try_from(n).map_err(|_| invalid("Bulk string length out of range"))?;
            if n > MAX_BYTES {
                return Err(invalid("Bulk string length out of range"));
            }
            let mut data = Vec::new();
            data.try_reserve_exact(n)
                .map_err(|_| invalid("Allocation failed"))?;
            data.resize(n, 0);
            r.read_exact(&mut data)?;
            let mut end = [0; 2];
            r.read_exact(&mut end)?;
            if end != *b"\r\n" {
                return Err(invalid("Invalid bulk terminator"));
            }
            if tag[0] == b'=' {
                if data.len() < 4 || data[3] != b':' {
                    return Err(invalid("Invalid verbatim type"));
                }
                Reply::Verbatim(data[..3].to_vec(), data[4..].to_vec())
            } else {
                Reply::Bulk(data)
            }
        }
        b'*' | b'%' | b'~' | b'>' => {
            let n = number(&s)?;
            if n == -1 {
                return Ok(Reply::Nil);
            }
            let n = usize::try_from(n).map_err(|_| invalid("Multi-bulk length out of range"))?;
            if n > MAX_ELEMENTS {
                return Err(invalid("Multi-bulk length out of range"));
            }
            if tag[0] == b'%' {
                let mut pairs = Vec::new();
                for _ in 0..n {
                    pairs.push((parse(r, depth + 1)?, parse(r, depth + 1)?));
                }
                Reply::Map(pairs)
            } else {
                let mut values = Vec::new();
                for _ in 0..n {
                    values.push(parse(r, depth + 1)?);
                }
                match tag[0] {
                    b'*' => Reply::Array(values),
                    b'~' => Reply::Set(values),
                    _ => Reply::Push(values),
                }
            }
        }
        _ => return Err(invalid("Protocol error, invalid RESP type or value")),
    })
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
            b"$2\r\nxx!!",
            b"#yes\r\n",
            b"=3\r\nabc\r\n",
            b"*-2\r\n",
            b":9223372036854775808\r\n",
        ] {
            assert!(read_reply(&mut &frame[..]).is_err(), "{frame:?}");
        }
    }
    #[test]
    fn bounded_depth() {
        let mut frame = b"*1\r\n".repeat(130);
        frame.extend_from_slice(b"_\r\n");
        assert!(read_reply(&mut frame.as_slice()).is_err());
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
