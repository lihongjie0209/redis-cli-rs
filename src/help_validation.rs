//! Intentional assertions in pinned redis-cli.c COMMAND DOCS initialization.
use crate::{input::c_string, resp::Reply, upstream_assert::Assertion};
use std::ffi::CStr;

type Checked = Result<(), Assertion>;
fn require(valid: bool, expression: &'static CStr, line: u32, function: &'static CStr) -> Checked {
    if valid {
        Ok(())
    } else {
        Err(Assertion {
            expression,
            file: c"redis-cli.c",
            line,
            function,
        })
    }
}
fn mapping(reply: &Reply) -> bool {
    matches!(reply, Reply::Map(_) | Reply::Array(_))
}
pub(super) fn element_count(reply: &Reply) -> usize {
    match reply {
        Reply::Map(v) => v.len().wrapping_mul(2),
        Reply::Array(v) | Reply::Set(v) | Reply::Push(v) => v.len(),
        _ => 0,
    }
}
pub(super) fn element(reply: &Reply, index: usize) -> Option<&Reply> {
    match reply {
        Reply::Map(v) => v
            .get(index / 2)
            .map(|(k, v)| if index.is_multiple_of(2) { k } else { v }),
        Reply::Array(v) | Reply::Set(v) | Reply::Push(v) => v.get(index),
        _ => None,
    }
}
fn pairs(reply: &Reply) -> impl Iterator<Item = (&Reply, &Reply)> {
    (0..element_count(reply).saturating_sub(1))
        .step_by(2)
        .filter_map(|i| Some((element(reply, i)?, element(reply, i + 1)?)))
}
fn text(reply: &Reply) -> &[u8] {
    match reply {
        Reply::Bulk(v) => c_string(v),
        _ => b"",
    }
}
pub(super) fn checked_server_info(reply: &Reply) -> Checked {
    require(
        matches!(
            reply,
            Reply::Error(_) | Reply::Bulk(_) | Reply::Verbatim(..)
        ),
        c"serverInfo->type == REDIS_REPLY_STRING || serverInfo->type == REDIS_REPLY_VERB",
        933,
        c"cliGetServerVersionFromContext",
    )
}
pub(super) fn checked_docs(reply: &Reply) -> Checked {
    if !mapping(reply) {
        return Ok(());
    }
    let mut allocated = element_count(reply) / 2;
    // Count every top-level command before visiting any fill-only assertions.
    for (name, spec) in pairs(reply) {
        require(
            matches!(name, Reply::Bulk(_)),
            c"commandTable->element[i]->type == REDIS_REPLY_STRING",
            732,
            c"cliCountCommands",
        )?;
        require(mapping(spec),c"commandTable->element[i + 1]->type == REDIS_REPLY_MAP || commandTable->element[i + 1]->type == REDIS_REPLY_ARRAY",733,c"cliCountCommands")?;
        for (key, value) in pairs(spec) {
            require(
                matches!(key, Reply::Bulk(_)),
                c"map->element[j]->type == REDIS_REPLY_STRING",
                737,
                c"cliCountCommands",
            )?;
            if text(key) == b"subcommands" {
                require(mapping(value),c"subcommands->type == REDIS_REPLY_MAP || subcommands->type == REDIS_REPLY_ARRAY",741,c"cliCountCommands")?;
                allocated = allocated.wrapping_add(element_count(value) / 2);
            }
        }
    }
    for (_, spec) in pairs(reply) {
        fill(spec, false, &mut allocated)?;
    }
    Ok(())
}
fn fill(spec: &Reply, subcommand: bool, remaining: &mut usize) -> Checked {
    if *remaining == 0 {
        return Ok(());
    }
    *remaining -= 1;
    require(
        mapping(spec),
        c"specs->type == REDIS_REPLY_MAP || specs->type == REDIS_REPLY_ARRAY",
        675,
        c"cliInitCommandHelpEntry",
    )?;
    for (key, value) in pairs(spec) {
        require(
            matches!(key, Reply::Bulk(_)),
            c"specs->element[j]->type == REDIS_REPLY_STRING",
            677,
            c"cliInitCommandHelpEntry",
        )?;
        match text(key) {
            b"summary" => require(
                matches!(value, Reply::Bulk(_)),
                c"reply->type == REDIS_REPLY_STRING",
                681,
                c"cliInitCommandHelpEntry",
            )?,
            b"since" => require(
                matches!(value, Reply::Bulk(_)),
                c"reply->type == REDIS_REPLY_STRING",
                685,
                c"cliInitCommandHelpEntry",
            )?,
            b"group" => require(
                matches!(value, Reply::Bulk(_)),
                c"reply->type == REDIS_REPLY_STRING",
                689,
                c"cliInitCommandHelpEntry",
            )?,
            b"arguments" => {
                require(
                    matches!(value, Reply::Array(_)),
                    c"arguments->type == REDIS_REPLY_ARRAY",
                    697,
                    c"cliInitCommandHelpEntry",
                )?;
                arguments(value)?;
            }
            b"subcommands" if !subcommand => {
                require(mapping(value),c"subcommands->type == REDIS_REPLY_MAP || subcommands->type == REDIS_REPLY_ARRAY",708,c"cliInitCommandHelpEntry")?;
                for (name, spec) in pairs(value) {
                    require(
                        matches!(name, Reply::Bulk(_)),
                        c"subcommands->element[i]->type == REDIS_REPLY_STRING",
                        710,
                        c"cliInitCommandHelpEntry",
                    )?;
                    require(mapping(spec),c"subcommand->type == REDIS_REPLY_MAP || subcommand->type == REDIS_REPLY_ARRAY",713,c"cliInitCommandHelpEntry")?;
                    fill(spec, true, remaining)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
// Explicit traversal stack preserves nested argument visit order without an
// artificial count/depth cap or recursive Rust validator stack growth.
fn arguments(reply: &Reply) -> Checked {
    enum Visit<'a> {
        Arguments(&'a Reply, usize),
        Fields(&'a Reply, usize),
    }
    let mut work = vec![Visit::Arguments(reply, 0)];
    while let Some(visit) = work.pop() {
        match visit {
            Visit::Arguments(args, index) => {
                if let Some(record) = element(args, index) {
                    work.push(Visit::Arguments(args, index + 1));
                    if mapping(record) {
                        work.push(Visit::Fields(record, 0));
                    }
                }
            }
            Visit::Fields(record, index) => {
                let (Some(key), Some(value)) = (element(record, index), element(record, index + 1))
                else {
                    continue;
                };
                require(
                    matches!(key, Reply::Bulk(_)),
                    c"argMap->element[i]->type == REDIS_REPLY_STRING",
                    570,
                    c"cliAddCommandDocArg",
                )?;
                work.push(Visit::Fields(record, index + 2));
                match text(key) {
                    b"name" | b"display_text" | b"token" | b"type" => {
                        let line = match text(key) {
                            b"name" => 573,
                            b"display_text" => 576,
                            b"token" => 579,
                            _ => 582,
                        };
                        require(
                            matches!(value, Reply::Bulk(_)),
                            c"argMap->element[i + 1]->type == REDIS_REPLY_STRING",
                            line,
                            c"cliAddCommandDocArg",
                        )?;
                    }
                    b"arguments" => work.push(Visit::Arguments(value, 0)),
                    b"flags" => {
                        require(
                            matches!(value, Reply::Set(_) | Reply::Array(_)),
                            c"flags->type == REDIS_REPLY_SET || flags->type == REDIS_REPLY_ARRAY",
                            610,
                            c"cliAddCommandDocArg",
                        )?;
                        for index in 0..element_count(value) {
                            require(
                                matches!(element(value, index), Some(Reply::Simple(_))),
                                c"flags->element[j]->type == REDIS_REPLY_STATUS",
                                612,
                                c"cliAddCommandDocArg",
                            )?;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn b(v: &[u8]) -> Reply {
        Reply::Bulk(v.to_vec())
    }
    fn m(v: Vec<(&[u8], Reply)>) -> Reply {
        Reply::Map(v.into_iter().map(|(k, v)| (b(k), v)).collect())
    }
    fn docs(spec: Reply) -> Reply {
        m(vec![(b"example", spec)])
    }
    fn arg(fields: Vec<(&[u8], Reply)>) -> Reply {
        docs(m(vec![(b"arguments", Reply::Array(vec![m(fields)]))]))
    }
    fn failure(reply: &Reply, line: u32, function: &'static CStr, expression: &'static CStr) {
        assert_eq!(
            checked_docs(reply),
            Err(Assertion {
                expression,
                file: c"redis-cli.c",
                line,
                function
            })
        );
    }
    #[test]
    fn count_pass_precedes_every_fill_and_checks_all_top_commands() {
        failure(
            &Reply::Array(vec![Reply::Integer(1), m(vec![])]),
            732,
            c"cliCountCommands",
            c"commandTable->element[i]->type == REDIS_REPLY_STRING",
        );
        failure(&docs(Reply::Nil),733,c"cliCountCommands",c"commandTable->element[i + 1]->type == REDIS_REPLY_MAP || commandTable->element[i + 1]->type == REDIS_REPLY_ARRAY");
        failure(
            &docs(Reply::Array(vec![Reply::Integer(1), Reply::Nil])),
            737,
            c"cliCountCommands",
            c"map->element[j]->type == REDIS_REPLY_STRING",
        );
        failure(
            &docs(m(vec![(b"subcommands", Reply::Nil)])),
            741,
            c"cliCountCommands",
            c"subcommands->type == REDIS_REPLY_MAP || subcommands->type == REDIS_REPLY_ARRAY",
        );
        // Bad summary in command1 must not mask bad top-level name in command2.
        let reply = Reply::Array(vec![
            b(b"first"),
            m(vec![(b"summary", Reply::Nil)]),
            Reply::Integer(1),
            m(vec![]),
        ]);
        failure(
            &reply,
            732,
            c"cliCountCommands",
            c"commandTable->element[i]->type == REDIS_REPLY_STRING",
        );
        for reply in [
            Reply::Nil,
            Reply::Integer(1),
            Reply::Error(b"ERR".to_vec()),
            Reply::Set(vec![Reply::Nil, Reply::Nil]),
        ] {
            assert_eq!(checked_docs(&reply), Ok(()));
        }
    }
    #[test]
    fn fill_assertions_metadata_depth_and_allocated_bound() {
        for (key, line) in [
            (b"summary".as_slice(), 681),
            (b"since", 685),
            (b"group", 689),
        ] {
            failure(
                &docs(m(vec![(key, Reply::Integer(1))])),
                line,
                c"cliInitCommandHelpEntry",
                c"reply->type == REDIS_REPLY_STRING",
            );
        }
        failure(
            &docs(m(vec![(b"arguments", Reply::Set(vec![]))])),
            697,
            c"cliInitCommandHelpEntry",
            c"arguments->type == REDIS_REPLY_ARRAY",
        );
        failure(
            &docs(m(vec![(
                b"subcommands",
                Reply::Array(vec![Reply::Integer(1), m(vec![])]),
            )])),
            710,
            c"cliInitCommandHelpEntry",
            c"subcommands->element[i]->type == REDIS_REPLY_STRING",
        );
        failure(
            &docs(m(vec![(b"subcommands", m(vec![(b"child", Reply::Nil)]))])),
            713,
            c"cliInitCommandHelpEntry",
            c"subcommand->type == REDIS_REPLY_MAP || subcommand->type == REDIS_REPLY_ARRAY",
        );
        failure(
            &docs(m(vec![(
                b"subcommands",
                m(vec![(
                    b"child",
                    Reply::Array(vec![Reply::Integer(1), Reply::Nil]),
                )]),
            )])),
            677,
            c"cliInitCommandHelpEntry",
            c"specs->element[j]->type == REDIS_REPLY_STRING",
        );
        let mut remaining = 0;
        assert_eq!(fill(&Reply::Nil, false, &mut remaining), Ok(()));
        assert_eq!(
            checked_docs(&docs(m(vec![(
                b"subcommands",
                m(vec![(b"child", m(vec![(b"subcommands", Reply::Nil)]))])
            )]))),
            Ok(())
        );
        assert_eq!(
            checked_docs(&Reply::Array(vec![
                b(b"cmd"),
                Reply::Array(vec![b(b"unknown"), Reply::Nil, Reply::Integer(1)]),
                Reply::Integer(1)
            ])),
            Ok(())
        );
    }
    #[test]
    fn argument_assertions_and_unrestricted_nested_element_types() {
        failure(
            &docs(m(vec![(
                b"arguments",
                Reply::Array(vec![Reply::Array(vec![Reply::Integer(1), Reply::Nil])]),
            )])),
            570,
            c"cliAddCommandDocArg",
            c"argMap->element[i]->type == REDIS_REPLY_STRING",
        );
        for (key, line) in [
            (b"name".as_slice(), 573),
            (b"display_text", 576),
            (b"token", 579),
            (b"type", 582),
        ] {
            failure(
                &arg(vec![(key, Reply::Integer(1))]),
                line,
                c"cliAddCommandDocArg",
                c"argMap->element[i + 1]->type == REDIS_REPLY_STRING",
            );
        }
        failure(
            &arg(vec![(b"flags", Reply::Map(vec![]))]),
            610,
            c"cliAddCommandDocArg",
            c"flags->type == REDIS_REPLY_SET || flags->type == REDIS_REPLY_ARRAY",
        );
        failure(
            &arg(vec![(b"flags", Reply::Array(vec![b(b"optional")]))]),
            612,
            c"cliAddCommandDocArg",
            c"flags->element[j]->type == REDIS_REPLY_STATUS",
        );
        // Nested arguments inspect ANY aggregate's elements, including flattenedMap.
        let bad = m(vec![(b"name", Reply::Integer(1))]);
        for nested in [
            Reply::Array(vec![bad.clone()]),
            Reply::Set(vec![bad.clone()]),
            Reply::Push(vec![bad.clone()]),
            Reply::Map(vec![(bad, Reply::Nil)]),
        ] {
            failure(
                &arg(vec![(b"arguments", nested), (b"name", Reply::Nil)]),
                573,
                c"cliAddCommandDocArg",
                c"argMap->element[i + 1]->type == REDIS_REPLY_STRING",
            );
        }
        for nested in [Reply::Nil, Reply::Integer(1), Reply::Bulk(b"x".to_vec())] {
            assert_eq!(
                checked_docs(&arg(vec![
                    (b"arguments", nested),
                    (b"since", Reply::Integer(1))
                ])),
                Ok(())
            );
        }
        assert_eq!(
            checked_docs(&docs(m(vec![(
                b"arguments",
                Reply::Array(vec![Reply::Nil, Reply::Integer(1)])
            )]))),
            Ok(())
        );
    }
    #[test]
    fn depth_first_order_and_no_private_argument_limits() {
        let nested = m(vec![(b"type", Reply::Integer(1))]);
        failure(
            &arg(vec![
                (b"arguments", Reply::Array(vec![nested])),
                (b"name", Reply::Nil),
            ]),
            582,
            c"cliAddCommandDocArg",
            c"argMap->element[i + 1]->type == REDIS_REPLY_STRING",
        );
        let mut budget = 1;
        assert_eq!(
            fill(&Reply::Nil, false, &mut budget),
            Err(Assertion {
                expression: c"specs->type == REDIS_REPLY_MAP || specs->type == REDIS_REPLY_ARRAY",
                file: c"redis-cli.c",
                line: 675,
                function: c"cliInitCommandHelpEntry"
            })
        );
        let mut budget = 1;
        assert_eq!(fill(&m(vec![(b"subcommands",Reply::Nil)]),false,&mut budget),Err(Assertion {expression:c"subcommands->type == REDIS_REPLY_MAP || subcommands->type == REDIS_REPLY_ARRAY",file:c"redis-cli.c",line:708,function:c"cliInitCommandHelpEntry"}));
        let record = m(vec![(b"name", b(b"x")), (b"type", b(b"string"))]);
        assert_eq!(
            checked_docs(&docs(m(vec![(
                b"arguments",
                Reply::Array(vec![record.clone(); 16_385])
            )]))),
            Ok(())
        );
        let mut nested = Reply::Array(vec![record]);
        for _ in 0..100 {
            nested = Reply::Array(vec![m(vec![
                (b"type", b(b"block")),
                (b"arguments", nested),
            ])]);
        }
        assert_eq!(checked_docs(&docs(m(vec![(b"arguments", nested)]))), Ok(()));
    }

    #[test]
    fn info_server_early_error_return_and_intentional_type_assert() {
        for reply in [
            Reply::Error(b"ERR".to_vec()),
            b(b"# Server\r\n"),
            Reply::Verbatim(b"txt".to_vec(), b"info".to_vec()),
        ] {
            assert_eq!(checked_server_info(&reply), Ok(()));
        }
        for reply in [
            Reply::Nil,
            Reply::Integer(1),
            Reply::Simple(b"OK".to_vec()),
            Reply::Map(vec![]),
            Reply::Array(vec![]),
        ] {
            assert_eq!(checked_server_info(&reply),Err(Assertion{expression:c"serverInfo->type == REDIS_REPLY_STRING || serverInfo->type == REDIS_REPLY_VERB",file:c"redis-cli.c",line:933,function:c"cliGetServerVersionFromContext"}));
        }
    }
}
