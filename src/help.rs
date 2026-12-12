//! Online COMMAND DOCS and offline pinned command documentation.
//! Embedded command data retains upstream licensing; see commands.json provenance.
#[path = "help_validation.rs"]
mod validation;

/// Enforce only intentional source assertions before parsing online metadata.
pub fn validate_docs(reply: &crate::resp::Reply) {
    if let Err(assertion) = validation::checked_docs(reply) {
        crate::upstream_assert::fail(assertion);
    }
}

/// Preserve the defined INFO SERVER assertion used by legacy help discovery.
pub fn validate_server_info(reply: &crate::resp::Reply) {
    if let Err(assertion) = validation::checked_server_info(reply) {
        crate::upstream_assert::fail(assertion);
    }
}

use crate::hints::{Argument, make_hint};
use crate::input::{c_string, split_args};
use crate::resp::Reply;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelpError {
    /// COMMAND DOCS is unavailable; use builtin/version/legacy COMMAND fallback.
    Unsupported,
    /// A malformed reply had an invalid type. Never panic on server metadata.
    Invalid(&'static str),
}
impl std::fmt::Display for HelpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for HelpError {}

#[derive(Clone, Debug, Default)]
struct Entry {
    words: Vec<Vec<u8>>,
    full: Vec<u8>,
    summary: Option<Vec<u8>>,
    since: Option<Vec<u8>>,
    group: Option<Vec<u8>>,
    args: Option<Vec<Argument>>,
    params: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
pub struct Help {
    entries: Vec<Entry>,
    groups: BTreeSet<Vec<u8>>,
}

fn blob(reply: &Reply) -> Result<&[u8], HelpError> {
    match reply {
        Reply::Bulk(v) | Reply::Simple(v) => Ok(c_string(v)),
        _ => Err(HelpError::Invalid("expected string")),
    }
}

/// Pair complete elements only: upstream ignores dangling keys at every map level.
fn pairs(reply: &Reply) -> Result<Vec<(&Reply, &Reply)>, HelpError> {
    match reply {
        Reply::Array(v) => Ok(v.chunks_exact(2).map(|p| (&p[0], &p[1])).collect()),
        Reply::Map(v) => Ok(v.iter().map(|(k, v)| (k, v)).collect()),
        _ => Err(HelpError::Invalid("expected map or pair array")),
    }
}
fn array(reply: &Reply) -> Result<&[Reply], HelpError> {
    match reply {
        Reply::Array(v) | Reply::Set(v) => Ok(v),
        _ => Err(HelpError::Invalid("expected array")),
    }
}

fn parse_args(reply: &Reply) -> Result<Vec<Argument>, HelpError> {
    let _ = array(reply)?;
    parse_args_mode(reply, false)
}
fn parse_args_mode(reply: &Reply, offline: bool) -> Result<Vec<Argument>, HelpError> {
    (0..validation::element_count(reply))
        .filter_map(|index| validation::element(reply, index))
        .map(|value| {
            let mut arg = Argument::default();
            // Upstream ignores non-map argument records. Keep their zero defaults.
            if !matches!(value, Reply::Map(_) | Reply::Array(_)) {
                return Ok(arg);
            }
            for (key, value) in pairs(value)? {
                match blob(key)? {
                    b"name" => arg.name = blob(value)?.to_vec(),
                    b"display_text" => arg.display = Some(blob(value)?.to_vec()),
                    b"token" => arg.token = Some(blob(value)?.to_vec()),
                    b"type" => {
                        let kind = blob(value)?;
                        if matches!(
                            kind,
                            b"string"
                                | b"integer"
                                | b"double"
                                | b"key"
                                | b"pattern"
                                | b"unix-time"
                                | b"pure-token"
                                | b"oneof"
                                | b"block"
                        ) {
                            arg.kind = kind.to_vec();
                        }
                    }
                    b"since" if offline => arg.since = Some(blob(value)?.to_vec()),
                    b"arguments" => arg.args = parse_args_mode(value, offline)?,
                    b"flags" => {
                        for flag in array(value)? {
                            match blob(flag)? {
                                b"optional" => arg.optional = true,
                                b"multiple" => arg.multiple = true,
                                b"multiple_token" => arg.multiple_token = true,
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(arg)
        })
        .collect()
}

impl Help {
    /// Parse an online COMMAND DOCS reply. Odd trailing map keys are ignored;
    /// only one subcommand level is accepted, as in the pinned reference.
    pub fn from_reply(reply: &Reply) -> Result<Self, HelpError> {
        Self::from_reply_mode(reply, false)
    }
    fn from_reply_mode(reply: &Reply, offline: bool) -> Result<Self, HelpError> {
        if matches!(reply, Reply::Error(_) | Reply::Nil) {
            return Err(HelpError::Unsupported);
        }
        let mut help = Self::default();
        let commands = pairs(reply)?;
        for (name, spec) in commands {
            help.add_entry(blob(name)?, None, spec, offline)?;
        }
        help.entries.sort_by(|a, b| a.full.cmp(&b.full));
        Ok(help)
    }

    fn add_entry(
        &mut self,
        name: &[u8],
        sub: Option<&[u8]>,
        spec: &Reply,
        offline: bool,
    ) -> Result<(), HelpError> {
        let mut words = vec![name.to_ascii_uppercase()];
        if let Some(sub) = sub {
            let sub = sub
                .iter()
                .position(|&c| c == b'|')
                .map_or(sub, |p| &sub[p + 1..]);
            words.push(sub.to_ascii_uppercase());
        }
        let full = words.join(&b' ');
        let mut entry = Entry {
            words,
            full,
            ..Entry::default()
        };
        // Reserve parent position before children, preserving source traversal order
        // until the single final sort.
        let slot = self.entries.len();
        self.entries.push(Entry::default());
        for (key, value) in pairs(spec)? {
            match blob(key)? {
                b"summary" => entry.summary = Some(blob(value)?.to_vec()),
                b"since" => entry.since = Some(blob(value)?.to_vec()),
                b"group" => {
                    let group = blob(value)?.to_vec();
                    self.groups.insert(group.clone());
                    entry.group = Some(group);
                }
                b"arguments" => {
                    let _ = array(value)?;
                    let args = if offline {
                        parse_args_mode(value, true)?
                    } else {
                        parse_args(value)?
                    };
                    entry.params = Some(make_hint(&args, &[]));
                    entry.args = Some(args);
                }
                b"subcommands" if sub.is_none() => {
                    for (child, spec) in pairs(value)? {
                        self.add_entry(name, Some(blob(child)?), spec, offline)?;
                    }
                }
                _ => {}
            }
        }
        self.entries[slot] = entry;
        Ok(())
    }

    /// Pinned offline metadata; no source checkout or server is needed at runtime.
    pub fn builtin() -> Self {
        Self::builtin_for_version(None)
    }

    /// Legacy fallback filters commands AND nested arguments against INFO's version.
    /// None means disconnected; Some(empty) reproduces an INFO error's empty version.
    pub fn builtin_for_version(version: Option<&[u8]>) -> Self {
        let value: serde_json::Value =
            match serde_json::from_slice(include_bytes!("../data/commands.json")) {
                Ok(value) => value,
                Err(_) => return Self::default(), // Generated artifact validity is tested below.
            };
        let reply = json_reply(&value["commands"]);
        let mut help = Self::from_reply_mode(&reply, true).unwrap_or_default();
        if let Some(version) = version {
            help.entries.retain(|e| {
                version_supported(version, e.since.as_deref())
                    && version_supported(
                        version,
                        help_parent_since(&value["commands"], &e.words).as_deref(),
                    )
            });
            help.groups.clear();
            for entry in &mut help.entries {
                if let Some(args) = &mut entry.args {
                    filter_args(args, version);
                    entry.params = Some(make_hint(args, &[]));
                }
                if let Some(group) = &entry.group {
                    help.groups.insert(group.clone());
                }
            }
        }
        help
    }

    /// Add unknown legacy COMMAND entries, respecting upstream's 4096-entry scan
    /// and +/-1024 arity bounds. Invalid entries stop scanning; hostile arity is skipped.
    pub fn integrate_legacy(&mut self, reply: &Reply) {
        let Reply::Array(entries) = reply else {
            return;
        };
        for raw in entries.iter().take(4096) {
            let Reply::Array(fields) = raw else {
                break;
            };
            if fields.len() < 4 {
                break;
            }
            let (Ok(name), Reply::Integer(arity), Reply::Integer(first_key)) =
                (blob(&fields[0]), &fields[1], &fields[3])
            else {
                break;
            };
            if !(-1024..=1024).contains(arity) {
                continue;
            }
            if self
                .entries
                .iter()
                .any(|entry| entry.words[0].eq_ignore_ascii_case(name))
            {
                continue;
            }
            let mut n = arity.abs() - 1;
            let mut params = Vec::new();
            if *first_key == 1 {
                params.extend_from_slice(b"key ");
                n -= 1;
            }
            for _ in 0..n {
                params.extend_from_slice(b"arg ");
            }
            if *arity < 0 {
                params.extend_from_slice(b"...options...");
            }
            let full = name.to_ascii_uppercase();
            self.entries.push(Entry {
                words: vec![full.clone()],
                full,
                summary: Some(b"Help not available".to_vec()),
                since: Some(b"Not known".to_vec()),
                group: Some(b"generic".to_vec()),
                params: Some(params),
                args: None,
            });
        }
    }

    /// Redis HELP output, including fixed ANSI colors and CRLF regardless of TTY.
    pub fn help(&self, args: &[Vec<u8>]) -> Vec<u8> {
        if args.is_empty() {
            return include_bytes!("../data/repl-help.txt").to_vec();
        }
        let group = c_string(&args[0]).strip_prefix(b"@");
        let mut out = Vec::new();
        for entry in &self.entries {
            let matches = if let Some(group) = group {
                entry
                    .group
                    .as_deref()
                    .is_some_and(|g| g.eq_ignore_ascii_case(group))
            } else {
                args.len() <= entry.words.len()
                    && args
                        .iter()
                        .zip(&entry.words)
                        .all(|(a, b)| c_string(a).eq_ignore_ascii_case(b))
            };
            if !matches {
                continue;
            }
            out.extend_from_slice(b"\r\n  \x1b[1m");
            out.extend_from_slice(&entry.full);
            out.extend_from_slice(b"\x1b[0m \x1b[90m");
            out.extend_from_slice(entry.params.as_deref().unwrap_or(b"(null)"));
            out.extend_from_slice(b"\x1b[0m\r\n  \x1b[33msummary:\x1b[0m ");
            out.extend_from_slice(entry.summary.as_deref().unwrap_or(b"(null)"));
            out.extend_from_slice(b"\r\n");
            if let Some(since) = &entry.since {
                out.extend_from_slice(b"  \x1b[33msince:\x1b[0m ");
                out.extend_from_slice(since);
                out.extend_from_slice(b"\r\n");
            }
            if group.is_none() {
                out.extend_from_slice(b"  \x1b[33mgroup:\x1b[0m ");
                out.extend_from_slice(entry.group.as_deref().unwrap_or(b"(null)"));
                out.extend_from_slice(b"\r\n");
            }
        }
        out.extend_from_slice(b"\r\n");
        out
    }

    /// Linenoise completion replacements, including the original HELP prefix.
    pub fn complete(&self, line: &[u8]) -> Vec<Vec<u8>> {
        let line = c_string(line);
        let is_help = line
            .get(..5)
            .is_some_and(|v| v.eq_ignore_ascii_case(b"help "));
        let mut start = if is_help { 5 } else { 0 };
        while is_help && line.get(start).is_some_and(|&c| space(c)) {
            start += 1;
        }
        let mut topics: Vec<Vec<u8>> = Vec::new();
        if is_help {
            for group in &self.groups {
                let mut topic = vec![b'@'];
                topic.extend_from_slice(group);
                topics.push(topic);
            }
        }
        topics.extend(self.entries.iter().map(|e| e.full.clone()));
        topics
            .into_iter()
            .filter(|topic| {
                topic
                    .get(..line.len() - start)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(&line[start..]))
            })
            .map(|topic| {
                let mut result = line[..start].to_vec();
                result.extend_from_slice(&topic);
                result
            })
            .collect()
    }

    /// Raw getHintForInput result. Terminal callers add a leading space when the
    /// input does not end in C whitespace; --test_hint prints raw bytes + newline.
    pub fn hint(&self, line: &[u8]) -> Option<Vec<u8>> {
        let line = c_string(line);
        let words = split_args(line).ok()?;
        let matched = if line.last().is_some_and(|&c| space(c)) {
            words.len()
        } else {
            words.len().saturating_sub(1)
        };
        let entry = self
            .entries
            .iter()
            .filter(|e| {
                e.words.len() <= matched
                    && e.words
                        .iter()
                        .zip(&words)
                        .all(|(a, b)| a.eq_ignore_ascii_case(c_string(b)))
            })
            .max_by_key(|e| e.words.len())?;
        if let Some(args) = &entry.args {
            Some(make_hint(args, &words[entry.words.len()..matched]))
        } else if matched <= entry.words.len() {
            Some(entry.params.clone().unwrap_or_default())
        } else {
            Some(Vec::new())
        }
    }
}

fn space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 11 | 12)
}
fn help_parent_since(commands: &serde_json::Value, words: &[Vec<u8>]) -> Option<Vec<u8>> {
    if words.len() < 2 {
        return None;
    }
    let name = String::from_utf8_lossy(&words[0]).to_ascii_lowercase();
    commands[&name]["since"]
        .as_str()
        .map(|s| s.as_bytes().to_vec())
}
fn filter_args(args: &mut Vec<Argument>, version: &[u8]) {
    args.retain(|arg| version_supported(version, arg.since.as_deref()));
    for arg in args {
        filter_args(&mut arg.args, version);
    }
}

/// Preserve upstream's non-semver three-component atoi comparison, including
/// rejection of unequal component counts and equal four-component versions.
pub fn version_supported(version: &[u8], since: Option<&[u8]>) -> bool {
    let Some(since) = since else {
        return true;
    };
    let mut version = c_string(version);
    let mut since = c_string(since);
    for _ in 0..3 {
        let number = |v: &[u8]| {
            let mut data = v.to_vec();
            data.push(0);
            // SAFETY: data is a live NUL-terminated allocation; atoi reads only.
            unsafe { libc::atoi(data.as_ptr().cast()) }
        };
        match number(version).cmp(&number(since)) {
            std::cmp::Ordering::Greater => return true,
            std::cmp::Ordering::Less => return false,
            _ => {}
        }
        match (
            version.iter().position(|&c| c == b'.'),
            since.iter().position(|&c| c == b'.'),
        ) {
            (None, None) => return true,
            (Some(a), Some(b)) => {
                version = &version[a + 1..];
                since = &since[b + 1..];
            }
            _ => return false,
        }
    }
    false
}

fn json_reply(value: &serde_json::Value) -> Reply {
    match value {
        serde_json::Value::Object(map) => Reply::Map(
            map.iter()
                .map(|(k, v)| (Reply::Bulk(k.as_bytes().to_vec()), json_reply(v)))
                .collect(),
        ),
        serde_json::Value::Array(values) => Reply::Array(values.iter().map(json_reply).collect()),
        serde_json::Value::String(s) => Reply::Bulk(s.as_bytes().to_vec()),
        serde_json::Value::Number(n) => Reply::Integer(n.as_i64().unwrap_or_default()),
        _ => Reply::Nil,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entire_pinned_hint_suite_preserves_original_vectors() {
        let value: serde_json::Value =
            serde_json::from_slice(include_bytes!("../data/commands.json")).unwrap();
        let help = Help::builtin();
        assert_eq!(help.entries.len(), 479);
        let (mut passed, mut malformed) = (0, 0);
        for (line_number, line) in value["hint_suite"].as_str().unwrap().lines().enumerate() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let words = match split_args(line.as_bytes()) {
                Ok(words) => words,
                Err(_) => {
                    assert_eq!(line_number + 1, 95);
                    malformed += 1;
                    continue;
                }
            };
            assert!(words.len() >= 2);
            let mut hint = help.hint(&words[0]).unwrap();
            while hint.last() == Some(&b' ') {
                hint.pop();
            }
            assert_eq!(
                hint,
                words[1],
                "upstream suite line {} input {:?}",
                line_number + 1,
                String::from_utf8_lossy(&words[0])
            );
            passed += 1;
        }
        assert_eq!((passed, malformed), (69, 1));
    }
    // Minimal regression before regeneration: upstream create_command skips
    // EXPERIMENTAL JSON entries (notably SFLUSH) even in offline help.
    #[test]
    fn builtin_excludes_experimental_commands_like_upstream_generator() {
        let help = Help::builtin();
        assert_eq!(help.help(&[b"SFLUSH".to_vec()]), b"\r\n");
        assert!(help.complete(b"SFLUSH").is_empty());
    }
    #[test]
    fn builtin_help_exact_get_and_unknown() {
        assert_eq!(Help::builtin().help(&[b"get".to_vec()]), b"\r\n  \x1b[1mGET\x1b[0m \x1b[90mkey\x1b[0m\r\n  \x1b[33msummary:\x1b[0m Returns the string value of a key.\r\n  \x1b[33msince:\x1b[0m 1.0.0\r\n  \x1b[33mgroup:\x1b[0m string\r\n\r\n");
        assert_eq!(Help::builtin().help(&[b"NONEXISTENT".to_vec()]), b"\r\n");
    }
}

#[cfg(test)]
mod metadata_regressions {
    use super::*;
    fn bulk(v: &[u8]) -> Reply {
        Reply::Bulk(v.to_vec())
    }
    fn map(fields: &[(&[u8], Reply)]) -> Reply {
        Reply::Array(
            fields
                .iter()
                .flat_map(|(k, v)| [bulk(k), v.clone()])
                .collect(),
        )
    }
    fn syntest() -> Reply {
        map(&[
            (b"summary", bulk(b"synthetic test command")),
            (b"since", bulk(b"1.0.0")),
            (b"group", bulk(b"generic")),
            (
                b"arguments",
                Reply::Array(vec![map(&[
                    (b"name", bulk(b"synarg123")),
                    (b"type", bulk(b"string")),
                ])]),
            ),
        ])
    }
    // Exact semantic sentinel assertion from tests/integration/redis-cli.tcl:
    // "redis-cli survives malformed COMMAND DOCS reply", all five modes.
    #[test]
    fn upstream_malformed_docs_keep_following_sentinel_usable() {
        let grandchildren = Reply::Array(
            (0..64)
                .flat_map(|i| {
                    [
                        bulk(format!("foo|bar|baz{i}").as_bytes()),
                        Reply::Array(vec![]),
                    ]
                })
                .collect(),
        );
        let nested = map(&[(
            b"subcommands",
            map(&[(b"foo|bar", map(&[(b"subcommands", grandchildren)]))]),
        )]);
        let oddspec = Reply::Array(vec![
            bulk(b"summary"),
            bulk(b"a summary"),
            bulk(b"subcommands"),
        ]);
        let oddsubs = map(&[(
            b"subcommands",
            Reply::Array(vec![
                bulk(b"foo|bar"),
                Reply::Array(vec![]),
                bulk(b"foo|extra"),
            ]),
        )]);
        let oddargs = map(&[(
            b"arguments",
            Reply::Array(vec![Reply::Array(vec![
                bulk(b"name"),
                bulk(b"myarg"),
                bulk(b"type"),
            ])]),
        )]);
        for (mode, spec) in [
            ("nested", nested),
            ("oddlen", Reply::Array(vec![])),
            ("oddspec", oddspec),
            ("oddsubs", oddsubs),
            ("oddargs", oddargs),
        ] {
            let mut reply = vec![bulk(b"foo"), spec, bulk(b"SYNTEST"), syntest()];
            if mode == "oddlen" {
                reply.push(bulk(b"extra"));
            }
            let help = Help::from_reply(&Reply::Array(reply)).unwrap();
            assert_eq!(
                help.hint(b"SYNTEST "),
                Some(b"synarg123".to_vec()),
                "{mode}"
            );
            assert!(
                !help
                    .entries
                    .iter()
                    .any(|e| e.full.windows(3).any(|w| w == b"BAZ"))
            );
        }
    }
    // tests/integration/redis-cli.tcl: "redis-cli parses well-formed COMMAND DOCS with subcommands".
    #[test]
    fn upstream_wellformed_parent_and_child_hints() {
        let child = map(&[(
            b"arguments",
            Reply::Array(vec![map(&[
                (b"name", bulk(b"childval")),
                (b"type", bulk(b"string")),
            ])]),
        )]);
        let parent = map(&[
            (
                b"arguments",
                Reply::Array(vec![map(&[
                    (b"name", bulk(b"parentkey")),
                    (b"type", bulk(b"key")),
                ])]),
            ),
            (b"subcommands", map(&[(b"SYNPARENT|CHILD", child)])),
        ]);
        let help = Help::from_reply(&map(&[(b"SYNPARENT", parent)])).unwrap();
        assert_eq!(help.hint(b"SYNPARENT "), Some(b"parentkey".to_vec()));
        assert_eq!(help.hint(b"SYNPARENT CHILD "), Some(b"childval".to_vec()));
    }
    fn legacy(name: &[u8], arity: i64) -> Reply {
        Reply::Array(vec![
            bulk(name),
            Reply::Integer(arity),
            Reply::Array(vec![]),
            Reply::Integer(0),
        ])
    }
    // tests/integration/redis-cli.tcl: "redis-cli bounds hostile legacy help entries and arities".
    #[test]
    fn upstream_legacy_arity_and_entry_limits() {
        let mut help = Help::builtin();
        help.integrate_legacy(&Reply::Array(vec![
            legacy(b"EVILCMD", 1000000),
            legacy(b"EVILMIN", i64::MIN),
            legacy(b"SAFEENTRY", 2),
        ]));
        assert_eq!(help.help(&[b"EVILCMD".to_vec()]), b"\r\n");
        assert_eq!(help.help(&[b"EVILMIN".to_vec()]), b"\r\n");
        assert!(
            help.help(&[b"SAFEENTRY".to_vec()])
                .windows(9)
                .any(|v| v == b"SAFEENTRY")
        );
        let mut entries = vec![legacy(b"SAFEENTRY", 2)];
        entries.extend((0..4096).map(|i| legacy(format!("INJECTED{i}").as_bytes(), 1)));
        help.integrate_legacy(&Reply::Array(entries));
        assert_ne!(help.help(&[b"INJECTED4094".to_vec()]), b"\r\n");
        assert_eq!(help.help(&[b"INJECTED4095".to_vec()]), b"\r\n");
    }
    #[test]
    fn completion_prefix_group_and_hint_c_string_boundaries() {
        let help = Help::builtin();
        assert_eq!(
            help.complete(b"gEt"),
            vec![
                b"GET".to_vec(),
                b"GETBIT".to_vec(),
                b"GETDEL".to_vec(),
                b"GETEX".to_vec(),
                b"GETRANGE".to_vec(),
                b"GETSET".to_vec()
            ]
        );
        assert_eq!(
            help.complete(b"HeLp  @str"),
            vec![b"HeLp  @stream".to_vec(), b"HeLp  @string".to_vec()]
        );
        assert_eq!(help.hint(b"GET "), Some(b"key".to_vec()));
        assert_eq!(help.hint(b"GET"), None);
        assert_eq!(help.hint(b"GET k"), Some(b"key".to_vec()));
        assert_eq!(help.hint(b"GET k "), Some(vec![]));
        assert_eq!(help.hint(b"GET \0suffix"), Some(b"key".to_vec()));
        assert_eq!(help.hint(b"UNKNOWN "), None);
    }
    #[test]
    fn unknown_argument_type_keeps_the_prior_recognized_type() {
        let docs = map(&[(
            b"EXAMPLE",
            map(&[(
                b"arguments",
                Reply::Array(vec![Reply::Array(vec![
                    bulk(b"name"),
                    bulk(b"container"),
                    bulk(b"type"),
                    bulk(b"block"),
                    bulk(b"type"),
                    bulk(b"unknown"),
                    bulk(b"arguments"),
                    Reply::Array(vec![map(&[
                        (b"name", bulk(b"child")),
                        (b"type", bulk(b"string")),
                    ])]),
                ])]),
            )]),
        )]);
        let help = Help::from_reply(&docs).unwrap();
        assert_eq!(help.hint(b"EXAMPLE "), Some(b"child".to_vec()));
    }

    #[test]
    fn online_argument_since_is_unknown_even_when_not_a_string() {
        let docs = map(&[(
            b"EXAMPLE",
            map(&[(
                b"arguments",
                Reply::Array(vec![map(&[
                    (b"name", bulk(b"value")),
                    (b"type", bulk(b"string")),
                    (b"since", Reply::Integer(123)),
                ])]),
            )]),
        )]);
        let help = Help::from_reply(&docs).unwrap();
        assert_eq!(help.hint(b"EXAMPLE "), Some(b"value".to_vec()));
    }

    #[test]
    fn unsupported_and_invalid_metadata_are_fallible_not_panics() {
        assert!(matches!(
            Help::from_reply(&Reply::Error(b"ERR".to_vec())),
            Err(HelpError::Unsupported)
        ));
        for reply in [
            Reply::Integer(1),
            Reply::Array(vec![Reply::Integer(1), Reply::Array(vec![])]),
            map(&[(b"x", bulk(b"invalid spec"))]),
        ] {
            assert!(matches!(
                Help::from_reply(&reply),
                Err(HelpError::Invalid(_))
            ));
        }
        assert!(
            Help::from_reply(&Reply::Map(vec![]))
                .unwrap()
                .entries
                .is_empty()
        );
    }
    #[test]
    fn legacy_version_filters_commands_subcommands_and_arguments() {
        let help = Help::builtin_for_version(Some(b"6.0.0"));
        assert_eq!(help.help(&[b"GETDEL".to_vec()]), b"\r\n");
        assert_eq!(help.hint(b"LPOP key "), Some(vec![]));
        assert_eq!(
            help.hint(b"SET k v "),
            Some(b"[NX|XX] [EX seconds|PX milliseconds|KEEPTTL]".to_vec())
        );
        assert!(version_supported(b"6.0.0", Some(b"5.9.9")));
        assert!(!version_supported(b"6.0", Some(b"6.0.0")));
        assert!(!version_supported(b"6.0.0.0", Some(b"6.0.0.0")));
    }
}

#[cfg(test)]
mod docs_bounds_regressions {
    use super::*;
    fn argument(children: Option<Reply>) -> Reply {
        let mut pairs = vec![
            (Reply::Bulk(b"name".to_vec()), Reply::Bulk(b"key".to_vec())),
            (
                Reply::Bulk(b"type".to_vec()),
                Reply::Bulk(if children.is_some() {
                    b"block".to_vec()
                } else {
                    b"string".to_vec()
                }),
            ),
        ];
        if let Some(children) = children {
            pairs.push((Reply::Bulk(b"arguments".to_vec()), children));
        }
        Reply::Map(pairs)
    }
    #[test]
    fn command_docs_accepts_more_than_private_argument_depth_or_count() {
        let many = Reply::Array(vec![argument(None); 16_385]);
        assert_eq!(parse_args(&many).unwrap().len(), 16_385);
        let mut nested = Reply::Array(vec![argument(None)]);
        for _ in 0..80 {
            nested = Reply::Array(vec![argument(Some(nested))]);
        }
        assert!(parse_args(&nested).is_ok());
    }
}
