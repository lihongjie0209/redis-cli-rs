//! Binary-safe Redis SDS command tokenizer.

/// View bytes as a C string, stopping at the first NUL byte.
pub fn c_string(value: &[u8]) -> &[u8] {
    &value[..value.iter().position(|&c| c == 0).unwrap_or(value.len())]
}

/// Rejection reasons for a numeric REPL repetition prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatError {
    NonPositive,
    Overflow,
}

/// Interpret the REPL's first token as upstream `strtol(..., 10)` does.
/// The caller applies this only when there is a following command argument.
/// `None` means trailing bytes or no conversion leave a nonnumeric command.
/// The empty C string is an upstream special case: no conversion leaves the
/// end pointer at NUL, so it is rejected as a zero repetition prefix.
pub fn repeat_prefix(value: &[u8]) -> Option<Result<i64, RepeatError>> {
    let value = c_string(value);
    if value.is_empty() {
        return Some(Err(RepeatError::NonPositive));
    }
    let mut p = 0;
    while p < value.len() && space(value[p]) {
        p += 1;
    }
    let negative = value.get(p) == Some(&b'-');
    if negative || value.get(p) == Some(&b'+') {
        p += 1;
    }
    let start = p;
    let limit = i64::MAX as u64 + u64::from(negative);
    let mut number = 0_u64;
    let mut overflow = false;
    while let Some(c @ b'0'..=b'9') = value.get(p) {
        let digit = u64::from(c - b'0');
        if number > (limit - digit) / 10 {
            overflow = true;
        } else if !overflow {
            number = number * 10 + digit;
        }
        p += 1;
    }
    // strtol leaves endptr at the ORIGINAL pointer if it consumed no digits.
    if p == start || p != value.len() {
        return None;
    }
    if overflow {
        Some(Err(RepeatError::Overflow))
    } else if negative || number == 0 {
        Some(Err(RepeatError::NonPositive))
    } else {
        Some(Ok(number as i64))
    }
}

/// Split using the pinned upstream `sdssplitargs` grammar. A literal NUL ends input.
/// Errors describe the interactive CLI diagnostic; callers may need a different
/// diagnostic (notably `--quoted-input`, which prints to stdout).
pub fn split_args(line: &[u8]) -> Result<Vec<Vec<u8>>, Vec<u8>> {
    let line = c_string(line);
    let mut args = Vec::new();
    let mut p = 0;
    while p < line.len() {
        while p < line.len() && space(line[p]) {
            p += 1;
        }
        if p == line.len() {
            break;
        }
        let mut word = Vec::new();
        let mut quote = 0;
        loop {
            let c = line.get(p).copied().unwrap_or(0);
            if quote != 0 {
                if c == 0 {
                    return Err(b"Invalid argument(s)\n".to_vec());
                }
                if quote == b'"'
                    && c == b'\\'
                    && line.get(p + 1) == Some(&b'x')
                    && line.get(p + 2).and_then(|c| hex(*c)).is_some()
                    && line.get(p + 3).and_then(|c| hex(*c)).is_some()
                {
                    word.push(hex(line[p + 2]).unwrap_or(0) * 16 + hex(line[p + 3]).unwrap_or(0));
                    p += 4;
                    continue;
                }
                if c == b'\\' && p + 1 < line.len() && (quote == b'"' || line[p + 1] == b'\'') {
                    p += 1;
                    word.push(if quote == b'"' {
                        match line[p] {
                            b'n' => b'\n',
                            b'r' => b'\r',
                            b't' => b'\t',
                            b'b' => 8,
                            b'a' => 7,
                            c => c,
                        }
                    } else {
                        b'\''
                    });
                } else if c == quote {
                    if p + 1 < line.len() && !space(line[p + 1]) {
                        return Err(b"Invalid argument(s)\n".to_vec());
                    }
                    p += 1;
                    break;
                } else {
                    word.push(c);
                }
            } else {
                match c {
                    0 | b' ' | b'\n' | b'\r' | b'\t' => {
                        if c != 0 {
                            p += 1;
                        }
                        break;
                    }
                    b'"' | b'\'' => quote = c,
                    c => word.push(c),
                }
            }
            p += 1;
        }
        args.push(word);
    }
    Ok(args)
}

fn space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 11 | 12)
}
fn hex(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Provenance: Redis 666220065 tests/integration/redis-cli.tcl,
    // "Parsing quotes" and "Non-interactive CLI with --quoted-input".
    #[test]
    fn upstream_quoted_binary_arguments() {
        assert_eq!(
            split_args(br#"get "\x00\x00""#).unwrap(),
            vec![b"get".to_vec(), vec![0, 0]]
        );
        assert_eq!(split_args(br#""\x41\x41""#).unwrap(), vec![b"AA".to_vec()]);
        assert_eq!(
            split_args(br#"abc"def""#).unwrap(),
            vec![b"abcdef".to_vec()]
        );
    }
    #[test]
    fn malformed_quotes_and_multiple_tokens() {
        assert!(split_args(br#""Unterminated"#).is_err());
        assert_eq!(split_args(br#""arg1" "arg2""#).unwrap().len(), 2);
        assert!(split_args(br#""x"suffix"#).is_err());
    }
    #[test]
    fn sds_escapes_and_nul_termination() {
        assert_eq!(
            split_args(br#""\n\r\t\b\a\q\xFF" 'a\'b\n'"#).unwrap(),
            vec![vec![10, 13, 9, 8, 7, b'q', 255], b"a'b\\n".to_vec()]
        );
        assert_eq!(split_args(b"a\0b").unwrap(), vec![b"a".to_vec()]);
        assert_eq!(
            split_args(b"a\x0bb \x0c c").unwrap(),
            vec![b"a\x0bb".to_vec(), b"c".to_vec()]
        );
    }
    // Argument/value projections of all quote cases in
    // tests/integration/redis-cli.tcl:377-395, "Parsing quotes".
    // Server OK and GET assertions remain integration-test responsibilities.
    #[test]
    fn upstream_parsing_quotes_all_argument_projections() {
        for (line, expected) in [
            (br#"set key "bar""#.as_slice(), b"bar".as_slice()),
            (br#"set key " bar ""#, b" bar "),
            (br#"set key "\"bar\"""#, br#""bar""#),
            (b"set key \"\tbar\t\"", b"\tbar\t"),
        ] {
            let args = split_args(line).unwrap();
            assert_eq!(
                args,
                vec![b"set".to_vec(), b"key".to_vec(), expected.to_vec()]
            );
        }
        for line in [br#"get ""key"#.as_slice(), br#"get "key"x"#] {
            assert_eq!(split_args(line).unwrap_err(), b"Invalid argument(s)\n");
        }
        assert_eq!(
            split_args(br#"set key"" bar"#).unwrap(),
            vec![b"set".to_vec(), b"key".to_vec(), b"bar".to_vec()]
        );
    }
    #[test]
    fn repeat_prefix_accepts_c_whitespace_sign_and_nul_termination() {
        for value in [
            b"2".as_slice(),
            b"+2",
            b" 2",
            b"\t\r\n\x0b\x0c +2",
            b"2\0suffix",
        ] {
            assert_eq!(repeat_prefix(value), Some(Ok(2)), "{value:?}");
        }
        assert_eq!(repeat_prefix(b"9223372036854775807"), Some(Ok(i64::MAX)));
    }
    #[test]
    fn repeat_prefix_distinguishes_commands_from_invalid_numeric_tokens() {
        for value in [
            b"PING".as_slice(),
            b"2tail",
            b"2 ",
            b"+",
            b"-",
            b" ",
            b"\t+",
            b"0x2",
            b"999999999999999999999999tail",
        ] {
            assert_eq!(repeat_prefix(value), None, "{value:?}");
        }
        for value in [
            b"".as_slice(),
            b"\0suffix",
            b"0",
            b"-0",
            b"-2",
            b"-9223372036854775808",
        ] {
            assert_eq!(
                repeat_prefix(value),
                Some(Err(RepeatError::NonPositive)),
                "{value:?}"
            );
        }
        for value in [
            b"9223372036854775808".as_slice(),
            b"-9223372036854775809",
            b"999999999999999999999999",
        ] {
            assert_eq!(
                repeat_prefix(value),
                Some(Err(RepeatError::Overflow)),
                "{value:?}"
            );
        }
    }
    // Differential regressions against pinned redis-cli.c:3726-3743.
    // Non-TTY lines: `9223372036854775808 PING`, `"" PING`, and `" 2" PING`.
    #[test]
    fn confirmed_non_tty_repeat_regressions() {
        for (line, expected) in [
            (
                b"9223372036854775808 PING".as_slice(),
                Some(Err(RepeatError::Overflow)),
            ),
            (br#""" PING"#, Some(Err(RepeatError::NonPositive))),
            (br#"" 2" PING"#, Some(Ok(2))),
        ] {
            let args = split_args(line).unwrap();
            assert_eq!(repeat_prefix(&args[0]), expected);
        }
    }
    #[test]
    fn c_string_reproduces_tag_and_uri_auth_c_views() {
        assert_eq!(c_string(b"tag\0suffix"), b"tag");
        assert_eq!(c_string(b"pw\0suffix"), b"pw");
        assert_eq!(c_string(b"\0"), b"");
        assert_eq!(c_string(b""), b"");
        assert_eq!(c_string(b"unmodified"), b"unmodified");
    }
}

/// The C CLI's argument/pipe readers bypass the stdio buffer used by password
/// and REPL input. In particular, prefetched password bytes must stay there.
#[cfg(unix)]
fn read_raw_fd(fd: std::os::fd::RawFd, buffer: &mut [u8]) -> std::io::Result<usize> {
    // SAFETY: the descriptor is borrowed and buffer is writable for its length.
    let size = unsafe { libc::read(fd, buffer.as_mut_ptr().cast(), buffer.len()) };
    if size < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(size as usize)
    }
}
pub fn read_stdin_chunk(buffer: &mut [u8]) -> std::io::Result<usize> {
    #[cfg(unix)]
    {
        read_raw_fd(0, buffer)
    }
    #[cfg(not(unix))]
    {
        use std::io::Read;
        std::io::stdin().read(buffer)
    }
}
pub fn read_stdin_argument() -> std::io::Result<Vec<u8>> {
    let mut value = Vec::new();
    let mut chunk = [0; 1024];
    loop {
        let size = read_stdin_chunk(&mut chunk)?;
        if size == 0 {
            return Ok(value);
        }
        value.extend_from_slice(&chunk[..size]);
    }
}
#[cfg(all(test, unix))]
mod raw_stdin_regressions {
    use super::*;
    use std::io::{BufRead, Read, Write};
    use std::os::fd::AsRawFd;
    #[test]
    fn argument_reader_does_not_reuse_password_reader_prefetched_payload() {
        let (reader, mut writer) = std::os::unix::net::UnixStream::pair().unwrap();
        writer.write_all(b"pw\npayload").unwrap();
        writer.shutdown(std::net::Shutdown::Write).unwrap();
        let mut buffered = std::io::BufReader::new(&reader);
        let mut password = String::new();
        buffered.read_line(&mut password).unwrap();
        assert_eq!(password, "pw\n");
        let mut bytes = [0; 1024];
        assert_eq!(read_raw_fd(reader.as_raw_fd(), &mut bytes).unwrap(), 0);
        let mut retained = Vec::new();
        buffered.read_to_end(&mut retained).unwrap();
        assert_eq!(retained, b"payload");
    }
}

/// Truncate a double as the pinned x86 CLI's signed-long conversion does.
/// Out-of-range values and NaN yield the cvttsd2si integer-indefinite value.
/// This models the pinned binary, not portable behavior for undefined C casts.
pub fn signed_long(value: f64) -> i64 {
    if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&value) {
        value as i64
    } else {
        // Pinned x86 cvttsd2si returns the integer-indefinite value here.
        i64::MIN
    }
}
/// Convert seconds to the pinned x86 CLI's signed-long microseconds.
pub fn interval_micros(seconds: f64) -> i64 {
    signed_long(seconds * 1_000_000.0)
}
#[cfg(test)]
mod interval_regressions {
    use super::{interval_micros, signed_long};
    #[test]
    fn signed_long_truncates_and_models_pinned_x86_range_edges() {
        for value in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1e100,
            -1e100,
            9_223_372_036_854_775_808.0,
            -9_223_372_036_854_777_856.0,
        ] {
            assert_eq!(signed_long(value), i64::MIN);
        }
        assert_eq!(signed_long(-9_223_372_036_854_775_808.0), i64::MIN);
        assert_eq!(
            signed_long(9_223_372_036_854_774_784.0),
            9_223_372_036_854_774_784
        );
        assert_eq!(signed_long(1.9), 1);
        assert_eq!(signed_long(-1.9), -1);
        assert_eq!(signed_long(-0.0), 0);
    }
    #[test]
    fn source_x86_out_of_range_float_conversion_returns_long_min() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e100, -1e100] {
            assert_eq!(interval_micros(value), i64::MIN);
        }
        assert_eq!(interval_micros(0.0000009), 0);
        assert_eq!(interval_micros(0.0000019), 1);
        assert_eq!(interval_micros(-0.0000019), -1);
        assert_eq!(interval_micros(4294.967296), 4294967296);
    }
}
