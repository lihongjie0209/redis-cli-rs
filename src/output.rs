//! redis-cli reply rendering. All strings remain byte sequences.
use crate::resp::Reply;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    Standard,
    Raw,
    Csv,
    Json,
    QuotedJson,
}
fn cstr(s: &[u8]) -> &[u8] {
    &s[..s.iter().position(|b| *b == 0).unwrap_or(s.len())]
}
fn quote(s: &[u8], json: bool) -> Vec<u8> {
    let mut o = vec![b'"'];
    for &b in s {
        match b {
            b'"' | b'\\' => {
                o.push(b'\\');
                o.push(b);
            }
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\r' => o.extend_from_slice(b"\\r"),
            b'\t' => o.extend_from_slice(b"\\t"),
            8 => o.extend_from_slice(b"\\b"),
            7 if !json => o.extend_from_slice(b"\\a"),
            12 if json => o.extend_from_slice(b"\\f"),
            _ if (json && b < 32) || (!json && !(32..127).contains(&b)) => {
                o.extend_from_slice(if json { b"\\u00" } else { b"\\x" });
                o.push(b"0123456789abcdef"[(b >> 4) as usize]);
                o.push(b"0123456789abcdef"[(b & 15) as usize]);
            }
            _ => o.push(b),
        }
    }
    o.push(b'"');
    o
}
fn string(s: &[u8], mode: OutputMode) -> Vec<u8> {
    let q = quote(s, mode == OutputMode::Json);
    if mode == OutputMode::QuotedJson {
        let mut o = Vec::new();
        for b in q {
            o.push(b);
            if b == b'\\' {
                o.push(b);
            }
        }
        o
    } else {
        q
    }
}
/// Fallible compatibility entry point: upstream exits for unhandled big numbers.
/// The caller writes the diagnostic plus a newline to stderr and exits with 1.
pub fn try_format_reply(
    reply: &Reply,
    mode: OutputMode,
    delimiter: &[u8],
    bulk_delimiter: &[u8],
) -> Result<Vec<u8>, &'static str> {
    fn supported(reply: &Reply) -> bool {
        match reply {
            Reply::BigNumber(_) => false,
            Reply::Array(v) | Reply::Set(v) | Reply::Push(v) => v.iter().all(supported),
            Reply::Map(v) => v.iter().all(|(k, v)| supported(k) && supported(v)),
            _ => true,
        }
    }
    if !supported(reply) {
        return Err("Unknown reply type: 13");
    }
    Ok(format_reply(reply, mode, delimiter, bulk_delimiter))
}

const INVALIDATION_KEY_ASSERTION: crate::upstream_assert::Assertion =
    crate::upstream_assert::Assertion {
        expression: c"key->type == REDIS_REPLY_STRING",
        file: c"redis-cli.c",
        line: 1878,
        function: c"cliFormatInvalidateTTY",
    };

// cliFormatInvalidateTTY validates keys only for Standard invalidate pushes.
fn invalidation_assertion(
    reply: &Reply,
    mode: OutputMode,
) -> Option<crate::upstream_assert::Assertion> {
    if mode == OutputMode::Standard
        && let Reply::Push(elements) = reply
        && elements.len() == 2
        && let Reply::Bulk(kind) = &elements[0]
        && kind.starts_with(b"invalidate")
        && let Reply::Array(keys) = &elements[1]
        && keys.iter().any(|key| !matches!(key, Reply::Bulk(_)))
    {
        Some(INVALIDATION_KEY_ASSERTION)
    } else {
        None
    }
}

/// Format a spontaneous RESP3 push independently of the active command.
pub fn format_push_reply(
    reply: &Reply,
    mode: OutputMode,
    delimiter: &[u8],
    bulk_delimiter: &[u8],
) -> Result<Vec<u8>, &'static str> {
    if let Some(assertion) = invalidation_assertion(reply, mode) {
        crate::upstream_assert::fail(assertion);
    }

    if mode == OutputMode::Standard
        && let Reply::Push(elements) = reply
        && elements.len() == 2
        && let Reply::Bulk(kind) = &elements[0]
        && kind.starts_with(b"invalidate")
        && let Reply::Array(keys) = &elements[1]
    {
        let mut out = b"-> invalidate: ".to_vec();
        for (index, key) in keys.iter().enumerate() {
            let Reply::Bulk(key) = key else {
                crate::upstream_assert::fail(INVALIDATION_KEY_ASSERTION)
            };
            if index > 0 {
                out.extend_from_slice(b", ");
            }
            out.push(b'\'');
            out.extend_from_slice(cstr(key));
            out.push(b'\'');
        }
        out.push(b'\n');
        return Ok(out);
    }
    try_format_reply(reply, mode, delimiter, bulk_delimiter)
}

pub fn format_reply(
    reply: &Reply,
    mode: OutputMode,
    delimiter: &[u8],
    bulk_delimiter: &[u8],
) -> Vec<u8> {
    let mut out = if mode == OutputMode::Standard {
        standard(reply, b"")
    } else {
        render(reply, mode, bulk_delimiter)
    };
    match mode {
        OutputMode::Raw => out.extend_from_slice(delimiter),
        OutputMode::Standard => {}
        _ => out.push(b'\n'),
    }
    out
}
fn render(r: &Reply, mode: OutputMode, delim: &[u8]) -> Vec<u8> {
    use Reply::*;
    let raw = mode == OutputMode::Raw;
    let csv = mode == OutputMode::Csv;
    match r {
        Simple(s) | Bulk(s) | Verbatim(_, s) => {
            if raw {
                s.clone()
            } else {
                string(s, mode)
            }
        }
        Error(s) => {
            let mut o = if raw {
                s.clone()
            } else {
                if csv {
                    b"ERROR,".to_vec()
                } else {
                    b"error:".to_vec()
                }
            };
            if raw {
                o.push(b'\n')
            } else {
                o.extend(string(cstr(s), mode))
            }
            o
        }
        Integer(n) => n.to_string().into_bytes(),
        Double(s) | BigNumber(s) => cstr(s).to_vec(),
        Boolean(b) => {
            if raw {
                if *b {
                    b"(true)".to_vec()
                } else {
                    b"(false)".to_vec()
                }
            } else if *b {
                b"true".to_vec()
            } else {
                b"false".to_vec()
            }
        }
        Nil => {
            if raw {
                vec![]
            } else if csv {
                b"NULL".to_vec()
            } else {
                b"null".to_vec()
            }
        }
        Array(v) | Set(v) | Push(v) => {
            let mut o = Vec::new();
            if !raw && !csv {
                o.push(b'[')
            }
            for (i, x) in v.iter().enumerate() {
                if i > 0 {
                    o.extend_from_slice(if raw { cstr(delim) } else { b"," })
                }
                o.extend(render(x, mode, delim));
            }
            if !raw && !csv {
                o.push(b']')
            }
            o
        }
        Map(v) => {
            let mut o = Vec::new();
            if !raw && !csv {
                o.push(b'{')
            }
            for (i, (k, x)) in v.iter().enumerate() {
                if i > 0 {
                    o.extend_from_slice(if raw { cstr(delim) } else { b"," })
                }
                let key = render(k, mode, delim);
                if !raw
                    && !csv
                    && !matches!(k, Simple(_) | Error(_) | Bulk(_) | Verbatim(_, _))
                    && key.first() != Some(&b'"')
                {
                    o.push(b'"');
                    o.extend(key);
                    o.push(b'"')
                } else {
                    o.extend(key)
                }
                o.extend_from_slice(if raw {
                    b" "
                } else if csv {
                    b","
                } else {
                    b":"
                });
                o.extend(render(x, mode, delim));
            }
            if !raw && !csv {
                o.push(b'}')
            }
            o
        }
    }
}
fn multiline(r: &Reply) -> bool {
    match r {
        Reply::Array(v) | Reply::Set(v) | Reply::Push(v) => {
            v.len() > 1 || v.first().is_some_and(multiline)
        }
        Reply::Map(v) => v.len() > 1 || v.first().is_some_and(|(_, v)| multiline(v)),
        _ => false,
    }
}
fn standard(r: &Reply, prefix: &[u8]) -> Vec<u8> {
    use Reply::*;
    let mut o = Vec::new();
    match r {
        Simple(s) => o.extend_from_slice(cstr(s)),
        Error(s) => {
            o.extend_from_slice(b"(error) ");
            o.extend_from_slice(cstr(s));
        }
        Integer(n) => o.extend_from_slice(format!("(integer) {n}").as_bytes()),
        Double(s) => {
            o.extend_from_slice(b"(double) ");
            o.extend_from_slice(cstr(s));
        }
        BigNumber(s) => o.extend_from_slice(s),
        Bulk(s) => o.extend(quote(s, false)),
        Verbatim(_, s) => o.extend_from_slice(s),
        Nil => o.extend_from_slice(b"(nil)"),
        Boolean(b) => o.extend_from_slice(if *b { b"(true)" } else { b"(false)" }),
        Array(v) | Set(v) | Push(v) => {
            if v.is_empty() {
                o.extend_from_slice(match r {
                    Array(_) => b"(empty array)",
                    Set(_) => b"(empty set)",
                    _ => b"(empty push)",
                });
            } else {
                let width = v.len().to_string().len();
                let mut next = prefix.to_vec();
                next.resize(next.len() + width + 2, b' ');
                for (i, x) in v.iter().enumerate() {
                    if i > 0 {
                        o.extend_from_slice(prefix)
                    }
                    o.extend_from_slice(
                        format!(
                            "{:>width$}{} ",
                            i + 1,
                            if matches!(r, Set(_)) { '~' } else { ')' }
                        )
                        .as_bytes(),
                    );
                    o.extend(standard(x, &next));
                }
                return o;
            }
        }
        Map(v) => {
            if v.is_empty() {
                o.extend_from_slice(b"(empty hash)");
            } else {
                let width = v.len().to_string().len();
                let mut next = prefix.to_vec();
                next.resize(next.len() + width + 2, b' ');
                for (i, (k, x)) in v.iter().enumerate() {
                    if i > 0 {
                        o.extend_from_slice(prefix)
                    }
                    o.extend_from_slice(format!("{:>width$}# ", i + 1).as_bytes());
                    o.extend(standard(k, &next));
                    o.pop();
                    o.extend_from_slice(b" => ");
                    if multiline(x) {
                        o.push(b'\n');
                        o.extend_from_slice(&next)
                    }
                    o.extend(standard(x, &next));
                }
                return o;
            }
        }
    }
    o.push(b'\n');
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_error_delimiters() {
        assert_eq!(
            format_reply(
                &Reply::Error(b"ERR x".to_vec()),
                OutputMode::Raw,
                b"!",
                b"|"
            ),
            b"ERR x\n!"
        );
    }
    #[test]
    fn binary_quotes() {
        let r = Reply::Bulk(vec![0, 255, 7, b'"']);
        assert_eq!(
            format_reply(&r, OutputMode::Csv, b"", b""),
            b"\"\\x00\\xff\\a\\\"\"\n"
        );
        assert_eq!(
            format_reply(&r, OutputMode::Json, b"", b""),
            b"\"\\u0000\xff\\u0007\\\"\"\n"
        );
    }
    #[test]
    fn nested_alignment() {
        let r = Reply::Array(vec![
            Reply::Array(vec![Reply::Integer(1), Reply::Nil]),
            Reply::Boolean(true),
        ]);
        assert_eq!(
            format_reply(&r, OutputMode::Standard, b"", b""),
            b"1) 1) (integer) 1\n   2) (nil)\n2) (true)\n"
        );
    }
    #[test]
    fn map_modes() {
        let r = Reply::Map(vec![(Reply::Integer(1), Reply::Bulk(b"x".to_vec()))]);
        assert_eq!(
            format_reply(&r, OutputMode::Json, b"", b""),
            b"{\"1\":\"x\"}\n"
        );
        assert_eq!(format_reply(&r, OutputMode::Raw, b"!", b"|"), b"1 x!");
    }
}

#[cfg(test)]
mod upstream_tests {
    use super::*;
    // Adapted assertions from Redis 666220065b7cd5073fde6d176dbd278b510c263c,
    // tests/integration/redis-cli.tcl: Status/Integer/Bulk/Multi-bulk reply
    // and Escape character in JSON mode (lines 364-384, 472-560).
    // Tcl helpers trim final newlines; this API returns them, so expected
    // byte strings explicitly include those delimiters rather than trimming.
    #[test]
    fn upstream_tty_scalar_replies() {
        for (r, expected) in [
            (Reply::Simple(b"OK".to_vec()), b"OK\n".as_slice()),
            (Reply::Integer(1), b"(integer) 1\n"),
            (Reply::Bulk(b"foo".to_vec()), b"\"foo\"\n"),
            (
                Reply::Bulk(b"tab\tnewline\n".to_vec()),
                b"\"tab\\tnewline\\n\"\n",
            ),
        ] {
            assert_eq!(
                format_reply(&r, OutputMode::Standard, b"\n", b"\n"),
                expected
            );
        }
    }
    #[test]
    fn upstream_tty_and_nontty_multibulk() {
        let r = Reply::Array(vec![
            Reply::Bulk(b"foo".to_vec()),
            Reply::Bulk(b"bar".to_vec()),
        ]);
        assert_eq!(
            format_reply(&r, OutputMode::Standard, b"\n", b"\n"),
            b"1) \"foo\"\n2) \"bar\"\n"
        );
        assert_eq!(
            format_reply(&r, OutputMode::Raw, b"\n", b"\n"),
            b"foo\nbar\n"
        );
    }
    #[test]
    fn upstream_nontty_scalar_replies() {
        for (r, expected) in [
            (Reply::Simple(b"OK".to_vec()), b"OK\n".as_slice()),
            (Reply::Integer(1), b"1\n"),
            (Reply::Bulk(b"tab\tnewline\n".to_vec()), b"tab\tnewline\n\n"),
        ] {
            assert_eq!(format_reply(&r, OutputMode::Raw, b"\n", b"\n"), expected);
        }
    }
    #[test]
    fn upstream_json_non_utf8() {
        let r = Reply::Bulk(vec![0xf0, b'e']);
        assert_eq!(
            format_reply(&r, OutputMode::Standard, b"\n", b"\n"),
            b"\"\\xf0e\"\n"
        );
        assert_eq!(
            format_reply(&r, OutputMode::Json, b"\n", b"\n"),
            b"\"\xf0e\"\n"
        );
        assert_eq!(
            format_reply(&r, OutputMode::QuotedJson, b"\n", b"\n"),
            b"\"\\\\xf0e\"\n"
        );
    }
    #[test]
    fn upstream_json_control_characters() {
        let r = Reply::Bulk(b"Hello\x00\x01\x02\x03World".to_vec());
        assert_eq!(
            format_reply(&r, OutputMode::Json, b"\n", b"\n"),
            b"\"Hello\\u0000\\u0001\\u0002\\u0003World\"\n"
        );
    }
    #[test]
    fn upstream_json_map_keys() {
        let r = Reply::Map(vec![(
            Reply::Bulk(b"1".to_vec()),
            Reply::Bulk(b"One".to_vec()),
        )]);
        assert_eq!(
            format_reply(&r, OutputMode::Json, b"\n", b"\n"),
            b"{\"1\":\"One\"}\n"
        );
        let r = Reply::Map(vec![(
            Reply::Bulk(b"K\0\x01ey".to_vec()),
            Reply::Bulk(b"V\0\x01alue".to_vec()),
        )]);
        assert_eq!(
            format_reply(&r, OutputMode::Json, b"\n", b"\n"),
            b"{\"K\\u0000\\u0001ey\":\"V\\u0000\\u0001alue\"}\n"
        );
        assert_eq!(
            format_reply(&r, OutputMode::QuotedJson, b"\n", b"\n"),
            b"{\"K\\\\x00\\\\x01ey\":\"V\\\\x00\\\\x01alue\"}\n"
        );
    }
    #[test]
    fn upstream_pubsub_push_rendering() {
        let r = Reply::Push(vec![
            Reply::Bulk(b"subscribe".to_vec()),
            Reply::Bulk(b"ch1".to_vec()),
            Reply::Integer(1),
        ]);
        assert_eq!(
            format_reply(&r, OutputMode::Standard, b"\n", b"\n"),
            b"1) \"subscribe\"\n2) \"ch1\"\n3) (integer) 1\n"
        );
        assert_eq!(
            format_reply(&r, OutputMode::Raw, b"\n", b"\n"),
            b"subscribe\nch1\n1\n"
        );
    }
}

#[cfg(test)]
mod failure_tests {
    use super::*;
    // redis-cli.c cliFormatReplyTTY/Raw/CSV/Json default switch branch emits
    // Unknown reply type: 13 and exits(1), even for a nested BigNumber.
    #[test]
    fn upstream_bignumber_failure() {
        for mode in [
            OutputMode::Standard,
            OutputMode::Raw,
            OutputMode::Csv,
            OutputMode::Json,
            OutputMode::QuotedJson,
        ] {
            for r in [
                Reply::BigNumber(b"123".to_vec()),
                Reply::Map(vec![(
                    Reply::Nil,
                    Reply::Array(vec![Reply::BigNumber(b"123".to_vec())]),
                )]),
            ] {
                assert_eq!(
                    try_format_reply(&r, mode, b"\n", b"\n"),
                    Err("Unknown reply type: 13")
                );
            }
            assert_eq!(
                try_format_reply(&Reply::Integer(1), mode, b"\n", b"\n").unwrap(),
                format_reply(&Reply::Integer(1), mode, b"\n", b"\n")
            );
        }
    }
}

#[cfg(test)]
mod push_tests {
    use super::*;
    // Redis 666220065b7cd5073fde6d176dbd278b510c263c,
    // redis-cli.c cliPushHandler / isInvalidateReply / cliFormatInvalidateTTY.
    #[test]
    fn standard_invalidation_exact_bytes() {
        let r = Reply::Push(vec![
            Reply::Bulk(b"invalidate".to_vec()),
            Reply::Array(vec![Reply::Bulk(b"k".to_vec())]),
        ]);
        assert_eq!(
            format_push_reply(&r, OutputMode::Standard, b"END", b"|"),
            Ok(b"-> invalidate: 'k'\n".to_vec())
        );
        assert_eq!(
            format_push_reply(&r, OutputMode::Raw, b"END", b"|"),
            Ok(b"invalidate|kEND".to_vec())
        );
        assert_eq!(
            format_push_reply(&r, OutputMode::Json, b"END", b"|"),
            Ok(b"[\"invalidate\",[\"k\"]]\n".to_vec())
        );
    }
    #[test]
    fn invalidation_uses_c_strings_without_escaping() {
        let r = Reply::Push(vec![
            Reply::Bulk(b"invalidate-suffix".to_vec()),
            Reply::Array(vec![
                Reply::Bulk(b"a'\n\xff\0ignored".to_vec()),
                Reply::Bulk(b"b".to_vec()),
            ]),
        ]);
        assert_eq!(
            format_push_reply(&r, OutputMode::Standard, b"", b""),
            Ok(b"-> invalidate: 'a'\n\xff', 'b'\n".to_vec())
        );
    }
    #[test]
    fn empty_and_nonarray_invalidations() {
        let empty = Reply::Push(vec![
            Reply::Bulk(b"invalidate".to_vec()),
            Reply::Array(vec![]),
        ]);
        assert_eq!(
            format_push_reply(&empty, OutputMode::Standard, b"", b""),
            Ok(b"-> invalidate: \n".to_vec())
        );
        let all = Reply::Push(vec![Reply::Bulk(b"invalidate".to_vec()), Reply::Nil]);
        assert_eq!(
            format_push_reply(&all, OutputMode::Standard, b"", b""),
            try_format_reply(&all, OutputMode::Standard, b"", b"")
        );
    }
    #[test]
    fn standard_invalidation_keys_preserve_source_intentional_assertion() {
        use crate::upstream_assert::Assertion;
        let expected = Assertion {
            expression: c"key->type == REDIS_REPLY_STRING",
            file: c"redis-cli.c",
            line: 1878,
            function: c"cliFormatInvalidateTTY",
        };
        for key in [
            Reply::Nil,
            Reply::Integer(1),
            Reply::Simple(b"key".to_vec()),
            Reply::Array(vec![]),
        ] {
            let reply = Reply::Push(vec![
                Reply::Bulk(b"invalidate".to_vec()),
                Reply::Array(vec![Reply::Bulk(b"good".to_vec()), key]),
            ]);
            assert_eq!(
                invalidation_assertion(&reply, OutputMode::Standard),
                Some(expected)
            );
            for mode in [
                OutputMode::Raw,
                OutputMode::Csv,
                OutputMode::Json,
                OutputMode::QuotedJson,
            ] {
                assert_eq!(invalidation_assertion(&reply, mode), None);
            }
        }
        for reply in [
            Reply::Push(vec![
                Reply::Bulk(b"invalidate".to_vec()),
                Reply::Array(vec![]),
            ]),
            Reply::Push(vec![
                Reply::Simple(b"invalidate".to_vec()),
                Reply::Array(vec![Reply::Nil]),
            ]),
            Reply::Push(vec![
                Reply::Bulk(b"other".to_vec()),
                Reply::Array(vec![Reply::Nil]),
            ]),
            Reply::Push(vec![Reply::Bulk(b"invalidate".to_vec()), Reply::Nil]),
        ] {
            assert_eq!(invalidation_assertion(&reply, OutputMode::Standard), None);
        }
    }

    #[test]
    fn info_push_uses_normal_standard_mode() {
        let r = Reply::Push(vec![Reply::Bulk(b"foo".to_vec()), Reply::Integer(1)]);
        assert_eq!(
            format_push_reply(&r, OutputMode::Standard, b"\n", b"\n"),
            Ok(b"1) \"foo\"\n2) (integer) 1\n".to_vec())
        );
    }
}
