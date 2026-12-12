//! Lua debugger reply rendering and local command splitting.
use crate::input::{c_string, split_args};
use crate::output::{OutputMode, try_format_reply};
use crate::resp::Reply;

#[derive(Debug, Clone, Default)]
pub struct DebugState {
    pub enabled: Option<bool>,
    pub active: bool,
    pub ended: bool,
    pub sync: bool,
    pub file_prompt: bool,
}
impl DebugState {
    pub fn start(&mut self, sync: bool, file_prompt: bool) {
        self.enabled = Some(sync);
        self.active = true;
        self.sync = sync;
        self.file_prompt = file_prompt;
        self.ended = false;
    }
}

pub fn split_line(line: &[u8], debugging: bool) -> Result<Vec<Vec<u8>>, Vec<u8>> {
    if debugging {
        for prefix in [b"eval ".as_slice(), b"e "] {
            if let Some(script) = c_string(line).strip_prefix(prefix) {
                return Ok(vec![prefix[..prefix.len() - 1].to_vec(), script.to_vec()]);
            }
        }
    }
    split_args(line)
}

pub fn format_reply(
    reply: &Reply,
    state: &mut DebugState,
    delimiter: &[u8],
    bulk_delimiter: &[u8],
    color: bool,
) -> Result<Vec<u8>, &'static str> {
    fn render(
        reply: &Reply,
        state: &mut DebugState,
        separator: &[u8],
        color: bool,
    ) -> Result<Vec<u8>, &'static str> {
        match reply {
            Reply::Simple(value) if state.active => {
                if c_string(value).starts_with(b"<endsession>") {
                    state.active = false;
                    state.ended = true;
                    state.enabled = None;
                    Ok(Vec::new())
                } else {
                    Ok(colorize(value, color))
                }
            }
            Reply::Array(entries) | Reply::Set(entries) | Reply::Push(entries) => {
                let mut output = Vec::new();
                for (index, entry) in entries.iter().enumerate() {
                    if index != 0 {
                        output.extend_from_slice(separator);
                    }
                    output.extend(render(entry, state, separator, color)?);
                }
                Ok(output)
            }
            Reply::Map(entries) => {
                let mut output = Vec::new();
                for (index, (key, value)) in entries.iter().enumerate() {
                    if index != 0 {
                        output.extend_from_slice(separator);
                    }
                    output.extend(render(key, state, separator, color)?);
                    output.push(b' ');
                    output.extend(render(value, state, separator, color)?);
                }
                Ok(output)
            }
            _ => try_format_reply(reply, OutputMode::Raw, b"", separator),
        }
    }
    let mut output = render(reply, state, bulk_delimiter, color)?;
    output.extend_from_slice(delimiter);
    Ok(output)
}

fn colorize(value: &[u8], enabled: bool) -> Vec<u8> {
    if !enabled {
        return value.to_vec();
    }
    let mut code = 37;
    let mut bold = 0;
    let text = c_string(value);
    for (needle, color, strong) in [
        (b"<debug>".as_slice(), 37, 1),
        (b"<redis>", 32, 0),
        (b"<reply>", 36, 0),
        (b"<error>", 31, 0),
        (b"<hint>", 37, 1),
        (b"<value>", 35, 0),
        (b"<retval>", 35, 0),
    ] {
        if text.windows(needle.len()).any(|part| part == needle) {
            code = color;
            bold = strong;
        }
    }
    if value.len() > 4 && value[3].is_ascii_digit() {
        if value[1] == b'>' {
            code = 33;
            bold = 0;
        } else if value[2] == b'#' {
            code = 37;
            bold = 1;
        }
    }
    [
        format!("\x1b[{bold};{code};49m").into_bytes(),
        value.to_vec(),
        b"\x1b[0m".to_vec(),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn debugger_eval_preserves_entire_lua_source_as_one_argument() {
        assert_eq!(
            split_line(b"eval return 'unterminated", true).unwrap(),
            vec![b"eval".to_vec(), b"return 'unterminated".to_vec()]
        );
        assert!(split_line(b"eval return 'unterminated", false).is_err());
    }
    #[test]
    fn ending_marker_switches_state_but_preserves_array_delimiters() {
        let mut state = DebugState::default();
        state.start(false, true);
        let reply = Reply::Array(vec![
            Reply::Simple(b"<reply> value".to_vec()),
            Reply::Simple(b"<endsession>".to_vec()),
        ]);
        assert_eq!(
            format_reply(&reply, &mut state, b"\n", b"\n", false).unwrap(),
            b"<reply> value\n\n"
        );
        assert!(state.ended);
        assert!(!state.active);
        assert!(state.enabled.is_none());
    }
    #[test]
    fn debug_status_color_priority_matches_redis_cli() {
        assert_eq!(
            colorize(b"<error> bad", true),
            b"\x1b[0;31;49m<error> bad\x1b[0m"
        );
        assert_eq!(
            colorize(b"-> 1 return 42", true),
            b"\x1b[0;33;49m-> 1 return 42\x1b[0m"
        );
        assert_eq!(colorize(b"<hint> next", false), b"<hint> next");
    }
}
