//! Argument matching and syntax hints following pinned redis-cli.c's grammar.
//! Upstream behavior includes partially matched optional/repeated bracket quirks.
use crate::input::c_string;

#[derive(Clone, Debug, Default)]
pub(crate) struct Argument {
    pub name: Vec<u8>,
    pub display: Option<Vec<u8>>,
    pub token: Option<Vec<u8>>,
    pub kind: Vec<u8>,
    pub since: Option<Vec<u8>>,
    pub optional: bool,
    pub multiple: bool,
    pub multiple_token: bool,
    pub args: Vec<Argument>,
    matched: usize,
    matched_token: bool,
    matched_name: bool,
    matched_all: bool,
}

impl Argument {
    fn clear(&mut self) {
        self.matched = 0;
        self.matched_token = false;
        self.matched_name = false;
        self.matched_all = false;
        for arg in &mut self.args {
            arg.clear();
        }
    }

    fn match_body(&mut self, words: &[Vec<u8>]) -> usize {
        match self.kind.as_slice() {
            b"block" => {
                self.matched += match_args(words, &mut self.args);
                self.matched_all = self.args.iter().all(|a| a.matched_all);
            }
            b"oneof" => {
                for arg in &mut self.args {
                    if arg.match_many(words) != 0 {
                        self.matched += arg.matched;
                        self.matched_all = arg.matched_all;
                        break;
                    }
                }
            }
            b"integer" | b"unix-time" | b"double" => {
                if words
                    .first()
                    .is_some_and(|word| number_matches(word, self.kind == b"double"))
                {
                    self.matched += 1;
                    self.matched_name = true;
                    self.matched_all = true;
                } else {
                    self.matched = 0;
                    self.matched_name = false;
                }
            }
            _ => {
                self.matched += 1;
                self.matched_name = true;
                self.matched_all = true;
            }
        }
        self.matched
    }

    fn match_once(&mut self, words: &[Vec<u8>]) -> usize {
        if let Some(token) = &self.token {
            if !words
                .first()
                .is_some_and(|w| c_string(w).eq_ignore_ascii_case(c_string(token)))
            {
                return 0;
            }
            self.matched_token = true;
            self.matched = 1;
            if self.kind == b"pure-token" {
                self.matched_all = true;
                return 1;
            }
            if words.len() == 1 {
                return 1;
            }
            if self.match_body(&words[1..]) == 0 {
                return 0;
            }
        } else if self.match_body(words) == 0 {
            return 0;
        }
        self.matched
    }

    fn match_many(&mut self, words: &[Vec<u8>]) -> usize {
        let mut matched = self.match_once(words);
        if !self.multiple {
            return matched;
        }
        while self.matched_all && matched < words.len() {
            self.clear();
            let once = if self.token.is_some() && !self.multiple_token {
                let n = self.match_body(&words[matched..]);
                if self.matched != 0 {
                    self.matched_token = true;
                }
                n
            } else {
                self.match_once(&words[matched..])
            };
            matched += once;
            // Malformed server argument graphs must never cause a zero-progress loop.
            if once == 0 {
                break;
            }
        }
        self.matched_all = false;
        matched
    }

    fn render(&mut self, hint: &mut Vec<u8>) {
        if self.matched_all {
            return;
        }
        if self.optional && self.matched == 0 {
            hint.push(b'[');
        }
        if let Some(token) = &self.token
            && !self.matched_token
        {
            append_word(hint, token);
            if self.kind != b"pure-token" {
                hint.push(b' ');
            }
        }
        match self.kind.as_slice() {
            b"oneof" => {
                if self.matched == 0 {
                    render_args(hint, &mut self.args, b'|');
                } else {
                    for arg in &mut self.args {
                        if arg.matched != 0 {
                            arg.render(hint);
                        }
                    }
                }
            }
            b"block" => render_args(hint, &mut self.args, b' '),
            b"pure-token" => {}
            _ if !self.matched_name => {
                append_word(hint, self.display.as_deref().unwrap_or(&self.name))
            }
            _ => {}
        }
        if self.multiple {
            self.clear();
            if !c_string(hint).is_empty() {
                hint.push(b' ');
            }
            hint.push(b'[');
            if self.multiple_token {
                append_word(hint, self.token.as_deref().unwrap_or_default());
                if self.kind != b"pure-token" {
                    hint.push(b' ');
                }
            }
            match self.kind.as_slice() {
                b"oneof" => render_args(hint, &mut self.args, b'|'),
                b"block" => render_args(hint, &mut self.args, b' '),
                b"pure-token" => {}
                _ => append_word(hint, self.display.as_deref().unwrap_or(&self.name)),
            }
            hint.extend_from_slice(b" ...]");
        }
        if self.optional && self.matched == 0 {
            hint.push(b']');
        }
    }
}

fn append_word(out: &mut Vec<u8>, word: &[u8]) {
    let word = c_string(word);
    if word.is_empty() {
        out.extend_from_slice(b"\"\"");
    } else {
        out.extend_from_slice(word);
    }
}

fn number_matches(word: &[u8], double: bool) -> bool {
    let mut terminated = c_string(word).to_vec();
    terminated.push(0);
    let start = terminated.as_ptr().cast::<libc::c_char>();
    let mut end = std::ptr::null_mut();
    // SAFETY: start points to our live NUL-terminated allocation; end is a valid
    // out pointer. Only conversion success matters, as with sscanf %lld/%lf.
    unsafe {
        if double {
            libc::strtod(start, &mut end);
        } else {
            libc::strtoll(start, &mut end, 10);
        }
    }
    !std::ptr::eq(start, end)
}

fn match_optional(words: &[Vec<u8>], args: &mut [Argument]) -> usize {
    let mut next = 0;
    let mut last: Option<usize> = None;
    while next < words.len() {
        let found = args.iter_mut().enumerate().find_map(|(i, arg)| {
            if arg.matched != 0 {
                return None;
            }
            let n = arg.match_many(&words[next..]);
            (n != 0).then_some((i, n))
        });
        let Some((i, n)) = found else {
            break;
        };
        if let Some(last) = last {
            args[last].matched_all = true;
        }
        last = Some(i);
        next += n;
    }
    next
}

fn match_args(words: &[Vec<u8>], args: &mut [Argument]) -> usize {
    let (mut word, mut arg) = (0, 0);
    while word < words.len() && arg < args.len() {
        if args[arg].optional {
            let end = args[arg..]
                .iter()
                .position(|a| !a.optional)
                .map_or(args.len(), |n| arg + n);
            word += match_optional(&words[word..], &mut args[arg..end]);
            arg = end;
        } else {
            let n = args[arg].match_many(&words[word..]);
            if n == 0 {
                return 0;
            }
            word += n;
            arg += 1;
        }
    }
    word
}

fn separator(hint: &mut Vec<u8>, len: &mut usize, sep: u8, last: bool) {
    if hint.len() > *len && !last {
        hint.push(sep);
        *len = hint.len();
    }
}

fn render_args(hint: &mut Vec<u8>, args: &mut [Argument], sep: u8) {
    let mut len = hint.len();
    let n = args.len();
    let mut i = 0;
    while i < n {
        if !args[i].optional {
            args[i].render(hint);
            separator(hint, &mut len, sep, i == n - 1);
            i += 1;
            continue;
        }
        let end = args[i..]
            .iter()
            .position(|a| !a.optional)
            .map_or(n, |j| i + j);
        let mut incomplete = None;
        for (j, arg) in args.iter_mut().enumerate().take(end).skip(i) {
            if arg.matched != 0 && !arg.matched_all {
                arg.render(hint);
                separator(hint, &mut len, sep, i == n - 1);
                incomplete = Some(j);
            }
        }
        if end == n || args[end].matched == 0 {
            for (j, arg) in args.iter_mut().enumerate().take(end).skip(i) {
                if incomplete != Some(j) {
                    arg.render(hint);
                    separator(hint, &mut len, sep, j == n - 1);
                }
            }
        }
        i = end;
    }
}

pub(crate) fn make_hint(spec: &[Argument], words: &[Vec<u8>]) -> Vec<u8> {
    let mut args = spec.to_vec();
    let matched = if words.is_empty() {
        0
    } else {
        match_args(words, &mut args)
    };
    let mut hint = Vec::new();
    if matched == words.len() {
        render_args(&mut hint, &mut args, b' ');
    }
    hint
}
