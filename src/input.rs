//! Binary-safe Redis SDS command tokenizer.

/// Split using the pinned upstream `sdssplitargs` grammar. A literal NUL ends input.
/// Errors describe the interactive CLI diagnostic; callers may need a different
/// diagnostic (notably `--quoted-input`, which prints to stdout).
pub fn split_args(line: &[u8]) -> Result<Vec<Vec<u8>>, Vec<u8>> {
    let line = &line[..line.iter().position(|&c| c == 0).unwrap_or(line.len())];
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
}
