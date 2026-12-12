//! Byte-oriented multiline editor ported from the pinned Redis linenoise.
//!
//! Behavioral provenance: Redis 666220065b7cd5073fde6d176dbd278b510c263c,
//! deps/linenoise/linenoise.c and redis-cli.c hintsCallback.
//!
//! Copyright (c) 2010-2016, Salvatore Sanfilippo <antirez at gmail dot com>
//! Copyright (c) 2010-2013, Pieter Noordhuis <pcnoordhuis at gmail dot com>
//! All rights reserved.
//!
//! Redistribution and use in source and binary forms, with or without
//! modification, are permitted provided that the following conditions are met:
//! * Redistributions of source code must retain the above copyright notice,
//!   this list of conditions and the following disclaimer.
//! * Redistributions in binary form must reproduce the above copyright
//!   notice, this list of conditions and the following disclaimer in the
//!   documentation and/or other materials provided with the distribution.
//!
//! THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
//! "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
//! TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR
//! PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
//! CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
//! EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
//! PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS;
//! OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
//! WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR
//! OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF
//! ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

#[cfg(any(unix, test))]
use std::fs;
use std::fs::{File, OpenOptions};
use std::io::{self, IsTerminal, Read, Write};
use std::path::PathBuf;

// Upstream uses stdio for non-TTY/unsupported terminals and read(2) for
// editing. Sharing the C stdin buffer preserves password prefetch boundaries
// when subsequent -x/-X or pipe input deliberately bypasses stdio.
struct TerminalInput {
    #[cfg(unix)]
    buffered: bool,
}
impl Read for TerminalInput {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        #[cfg(unix)]
        {
            if self.buffered {
                // SAFETY: getchar borrows the process stdin stream and serializes access.
                let value = unsafe { libc::getchar() };
                if value == libc::EOF {
                    return Ok(0);
                }
                bytes[0] = value as u8;
                Ok(1)
            } else {
                crate::input::read_stdin_chunk(bytes)
            }
        }
        #[cfg(not(unix))]
        {
            io::stdin().read(bytes)
        }
    }
}
fn unsupported_terminal() -> bool {
    std::env::var("TERM").is_ok_and(|t| {
        ["dumb", "cons25", "emacs"]
            .iter()
            .any(|v| t.eq_ignore_ascii_case(v))
    })
}

const MAX_LINE: usize = 4096;
type Completion<'a> = dyn FnMut(&[u8]) -> Vec<Vec<u8>> + 'a;
type Hints<'a> = dyn FnMut(&[u8]) -> Option<Vec<u8>> + 'a;

#[derive(Debug, Clone)]
struct Entry {
    line: Vec<u8>,
    sensitive: bool,
}

/// Multiline linenoise editor with byte-preserving in-memory history.
#[derive(Debug)]
pub struct Editor {
    history: Vec<Entry>,
    history_max_len: usize,
    history_file: Option<PathBuf>,
    mask: bool,
    multiline: bool,
    hints_enabled: bool,
    completion_enabled: bool,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

impl Editor {
    pub fn new() -> Self {
        Self {
            history: Vec::new(),
            history_max_len: 100,
            history_file: None,
            mask: false,
            multiline: true,
            hints_enabled: true,
            completion_enabled: true,
        }
    }

    pub fn set_history_file(&mut self, path: Option<PathBuf>) {
        self.history_file = path;
    }

    pub fn set_history_max_len(&mut self, len: usize) -> bool {
        if len == 0 {
            return false;
        }
        if self.history.len() > len {
            self.history.drain(..self.history.len() - len);
        }
        self.history_max_len = len;
        true
    }

    pub fn set_mask_mode(&mut self, mask: bool) {
        self.mask = mask;
    }

    pub fn add_history(&mut self, line: &[u8], sensitive: bool) -> bool {
        let line = cstr(line);
        if self.history.last().is_some_and(|e| e.line == line) {
            return false;
        }
        if self.history.len() == self.history_max_len {
            self.history.remove(0);
        }
        self.history.push(Entry {
            line: line.to_vec(),
            sensitive,
        });
        true
    }

    pub fn load_history(&mut self) -> io::Result<()> {
        let Some(path) = &self.history_file else {
            return Ok(());
        };
        let mut file = File::open(path)?;
        // fgets reads at most 4095 bytes, including newline, per chunk.
        while let Some(mut chunk) = fgets(&mut file, MAX_LINE - 1)? {
            let end = cstr(&chunk)
                .iter()
                .position(|b| *b == b'\r')
                .or_else(|| cstr(&chunk).iter().position(|b| *b == b'\n'))
                .unwrap_or(cstr(&chunk).len());
            chunk.truncate(end);
            self.add_history(&chunk, false);
        }
        Ok(())
    }

    pub fn save_history(&self) -> io::Result<()> {
        let Some(path) = &self.history_file else {
            return Ok(());
        };
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        for entry in &self.history {
            if !entry.sensitive {
                file.write_all(&entry.line)?;
                file.write_all(b"\n")?;
            }
        }
        Ok(())
    }

    /// Password input uses linenoise's initial single-line mode, before the
    /// REPL registers completion and hints. Non-TTY input has no prompt/mask.
    pub fn read_password(&mut self, prompt: &[u8]) -> io::Result<Option<Vec<u8>>> {
        let saved = (
            self.mask,
            self.multiline,
            self.hints_enabled,
            self.completion_enabled,
        );
        self.mask = true;
        self.multiline = false;
        self.hints_enabled = false;
        self.completion_enabled = false;
        let result = self.read_line(prompt, &mut |_| Vec::new(), &mut |_| None);
        (
            self.mask,
            self.multiline,
            self.hints_enabled,
            self.completion_enabled,
        ) = saved;
        result
    }

    /// Read one command line. Ctrl-C and empty-line Ctrl-D return None;
    /// terminal attributes are restored before any return.
    pub fn read_line(
        &mut self,
        prompt: &[u8],
        complete: &mut Completion<'_>,
        hints: &mut Hints<'_>,
    ) -> io::Result<Option<Vec<u8>>> {
        let fake = std::env::var_os("FAKETTY_WITH_PROMPT").is_some();
        let tty = io::stdin().is_terminal();
        let mut input = TerminalInput {
            #[cfg(unix)]
            buffered: !fake && (!tty || unsupported_terminal()),
        };
        let mut output = io::stdout().lock();
        if !fake && !tty {
            return fgets(&mut input, usize::MAX).map(|line| {
                line.map(|mut l| {
                    if l.last() == Some(&b'\n') {
                        l.pop();
                    }
                    cstr(&l).to_vec()
                })
            });
        }
        let unsupported = unsupported_terminal();
        if !fake && unsupported {
            output.write_all(cstr(prompt))?;
            output.flush()?;
            return fgets(&mut input, MAX_LINE - 1).map(|line| {
                line.map(|l| {
                    let mut l = cstr(&l).to_vec();
                    while matches!(l.last(), Some(b'\r' | b'\n')) {
                        l.pop();
                    }
                    l
                })
            });
        }
        let guard = RawGuard::enable(fake)?;
        let cols = columns(&mut input, &mut output, fake)?;
        let result = self.edit(
            &mut input,
            &mut output,
            &mut io::stderr().lock(),
            prompt,
            cols,
            complete,
            hints,
        );
        drop(guard);
        output.write_all(b"\n")?;
        output.flush()?;
        result
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Separate I/O streams make terminal editing testable"
    )]
    fn edit<R: Read, W: Write, E: Write>(
        &mut self,
        input: &mut R,
        output: &mut W,
        errors: &mut E,
        prompt: &[u8],
        cols: usize,
        complete: &mut Completion<'_>,
        hints: &mut Hints<'_>,
    ) -> io::Result<Option<Vec<u8>>> {
        let mut state = State::new(prompt, cols, self.mask);
        state.multiline = self.multiline;
        state.hints_enabled = self.hints_enabled;
        self.add_history(b"", false);
        output.write_all(cstr(prompt))?;
        output.flush()?;
        loop {
            let Some(mut c) = byte(input)? else {
                return Ok(Some(cstr(&state.buf).to_vec()));
            };
            if c == b'\t' && state.search.is_none() && self.completion_enabled {
                let choices = complete(cstr(&state.buf));
                if choices.is_empty() {
                    errors.write_all(b"\x07")?;
                    errors.flush()?;
                    continue;
                }
                let original = state.buf.clone();
                let original_pos = state.pos;
                let mut index = 0;
                loop {
                    if index < choices.len() {
                        state.buf = cstr(&choices[index]).to_vec();
                        state.pos = state.buf.len();
                    } else {
                        state.buf = original.clone();
                        state.pos = original_pos;
                    }
                    state.refresh(output, hints, &self.history)?;
                    state.buf = original.clone();
                    state.pos = original_pos;
                    let Some(next) = byte(input)? else {
                        return Ok(Some(cstr(&state.buf).to_vec()));
                    };
                    c = next;
                    if c == b'\t' {
                        index = (index + 1) % (choices.len() + 1);
                        if index == choices.len() {
                            errors.write_all(b"\x07")?;
                            errors.flush()?;
                        }
                        continue;
                    }
                    if c == 27 {
                        if index < choices.len() {
                            state.refresh(output, hints, &self.history)?;
                        }
                    } else if index < choices.len() {
                        state.buf = cstr(&choices[index])
                            [..cstr(&choices[index]).len().min(MAX_LINE - 2)]
                            .to_vec();
                        state.pos = state.buf.len();
                    }
                    break;
                }
                if c >= 128 {
                    return Ok(Some(cstr(&state.buf).to_vec()));
                }
                if c == 0 {
                    continue;
                }
            }
            match c {
                b'\n' => {}
                b'\t' => {
                    if state.search.is_some() {
                        state.disable_search(false);
                        state.refresh(output, hints, &self.history)?;
                    }
                }
                b'\r' => {
                    self.history.pop();
                    if state.multiline && state.pos != state.buf.len() {
                        state.pos = state.buf.len();
                        state.refresh(output, hints, &self.history)?;
                    }
                    if state.hints_enabled {
                        state.suppress_hint = true;
                        state.refresh(output, hints, &self.history)?;
                    }
                    if state.search.is_some() {
                        state.disable_search(false);
                        state.refresh(output, hints, &self.history)?;
                    }
                    return Ok(Some(cstr(&state.buf).to_vec()));
                }
                3 => {
                    if state.search.is_some() {
                        state.disable_search(true);
                        state.refresh(output, hints, &self.history)?;
                    } else {
                        return Ok(None);
                    }
                }
                4 if state.buf.is_empty() => {
                    self.history.pop();
                    return Ok(None);
                }
                4 => {
                    if state.pos < state.buf.len() {
                        state.buf.remove(state.pos);
                        state.refresh(output, hints, &self.history)?;
                    }
                }
                8 | 127 => {
                    if state.pos > 0 {
                        state.pos -= 1;
                        state.buf.remove(state.pos);
                        state.refresh(output, hints, &self.history)?;
                    }
                }
                20 => {
                    if state.pos > 0 && state.pos < state.buf.len() {
                        state.buf.swap(state.pos - 1, state.pos);
                        if state.pos != state.buf.len() - 1 {
                            state.pos += 1;
                        }
                        state.refresh(output, hints, &self.history)?;
                    }
                }
                2 => {
                    state.move_cursor(state.pos.saturating_sub(1), output, hints, &self.history)?
                }
                6 => state.move_cursor(
                    (state.pos + 1).min(state.buf.len()),
                    output,
                    hints,
                    &self.history,
                )?,
                1 => state.move_cursor(0, output, hints, &self.history)?,
                5 => state.move_cursor(state.buf.len(), output, hints, &self.history)?,
                16 | 14 => self.history_move(&mut state, c == 16, output, hints)?,
                18 | 19 => {
                    let backward = c == 18;
                    if let Some(search) = &mut state.search {
                        search.backward = backward;
                        search.cycle = true;
                    } else {
                        state.buf.clear();
                        state.pos = 0;
                        state.search = Some(Search::new(backward));
                    }
                    state.refresh(output, hints, &self.history)?;
                }
                7 => {
                    if state.search.is_some() {
                        state.disable_search(true);
                        state.refresh(output, hints, &self.history)?;
                    }
                }
                27 => {
                    let Some(first) = byte(input)? else {
                        continue;
                    };
                    if matches!(first, b'b' | b'f') {
                        if state.search.is_some() {
                            state.disable_search(true);
                            state.refresh(output, hints, &self.history)?;
                        } else {
                            if state.word_move(first == b'b') {
                                state.refresh(output, hints, &self.history)?;
                            }
                        }
                        continue;
                    }
                    let Some(second) = byte(input)? else {
                        continue;
                    };
                    if state.search.is_some() {
                        state.disable_search(true);
                        state.refresh(output, hints, &self.history)?;
                        continue;
                    }
                    if first == b'[' {
                        if second.is_ascii_digit() {
                            let mut seq = vec![second];
                            while seq.len() < 7 {
                                let Some(b) = byte(input)? else {
                                    break;
                                };
                                seq.push(b);
                                if (b'@'..=b'~').contains(&b) {
                                    break;
                                }
                            }
                            match seq.as_slice() {
                                b"1;5D" | b"1;3D" => {
                                    if state.word_move(true) {
                                        state.refresh(output, hints, &self.history)?;
                                    }
                                }
                                b"1;5C" | b"1;3C" => {
                                    if state.word_move(false) {
                                        state.refresh(output, hints, &self.history)?;
                                    }
                                }
                                b"3~" if state.pos < state.buf.len() => {
                                    state.buf.remove(state.pos);
                                    state.refresh(output, hints, &self.history)?;
                                }
                                _ => {}
                            }
                        } else {
                            match second {
                                b'A' | b'B' => {
                                    self.history_move(&mut state, second == b'A', output, hints)?
                                }
                                b'C' => state.move_cursor(
                                    (state.pos + 1).min(state.buf.len()),
                                    output,
                                    hints,
                                    &self.history,
                                )?,
                                b'D' => state.move_cursor(
                                    state.pos.saturating_sub(1),
                                    output,
                                    hints,
                                    &self.history,
                                )?,
                                b'H' => state.move_cursor(0, output, hints, &self.history)?,
                                b'F' => state.move_cursor(
                                    state.buf.len(),
                                    output,
                                    hints,
                                    &self.history,
                                )?,
                                _ => {}
                            }
                        }
                    } else if first == b'O' {
                        match second {
                            b'H' => state.move_cursor(0, output, hints, &self.history)?,
                            b'F' => {
                                state.move_cursor(state.buf.len(), output, hints, &self.history)?
                            }
                            _ => {}
                        }
                    }
                }
                21 => {
                    state.buf.clear();
                    state.pos = 0;
                    state.refresh(output, hints, &self.history)?;
                }
                11 => {
                    state.buf.truncate(state.pos);
                    state.refresh(output, hints, &self.history)?;
                }
                12 => {
                    output.write_all(b"\x1b[H\x1b[2J")?;
                    state.refresh(output, hints, &self.history)?;
                }
                23 => {
                    let old = state.pos;
                    while state.pos > 0 && state.buf[state.pos - 1] == b' ' {
                        state.pos -= 1;
                    }
                    while state.pos > 0 && state.buf[state.pos - 1] != b' ' {
                        state.pos -= 1;
                    }
                    state.buf.drain(state.pos..old);
                    state.refresh(output, hints, &self.history)?;
                }
                _ => {
                    if state.buf.len() < MAX_LINE - 1 {
                        let append = state.pos == state.buf.len();
                        state.buf.insert(state.pos, c);
                        state.pos += 1;
                        if append
                            && !state.multiline
                            && !state.hints_enabled
                            && state.prompt.len() + state.buf.len() < state.cols
                        {
                            output.write_all(&[if state.mask { b'*' } else { c }])?;
                            output.flush()?;
                        } else {
                            state.refresh(output, hints, &self.history)?;
                        }
                    }
                }
            }
        }
    }

    fn history_move<W: Write>(
        &mut self,
        state: &mut State,
        previous: bool,
        output: &mut W,
        hints: &mut Hints<'_>,
    ) -> io::Result<()> {
        if self.history.len() <= 1 {
            return Ok(());
        }
        let at = self.history.len() - 1 - state.history_index;
        self.history[at].line = cstr(&state.buf).to_vec();
        if previous {
            if state.history_index + 1 >= self.history.len() {
                return Ok(());
            }
            state.history_index += 1;
        } else {
            if state.history_index == 0 {
                return Ok(());
            }
            state.history_index -= 1;
        }
        state.buf = self.history[self.history.len() - 1 - state.history_index]
            .line
            .clone();
        state.buf.truncate(MAX_LINE - 2);
        state.pos = state.buf.len();
        state.refresh(output, hints, &self.history)
    }
}

#[derive(Debug)]
struct Search {
    backward: bool,
    cycle: bool,
    index: usize,
    offset: usize,
    result: Vec<u8>,
    friendly: Vec<u8>,
}
impl Search {
    fn new(backward: bool) -> Self {
        Self {
            backward,
            cycle: false,
            index: 0,
            offset: 0,
            result: Vec::new(),
            friendly: Vec::new(),
        }
    }
    fn update(&mut self, term: &[u8], history: &[Entry]) {
        let term = cstr(term);
        let mut found = None;
        if !history.is_empty() && !term.is_empty() {
            let mut i = if self.cycle {
                self.index.min(history.len() - 1)
            } else if self.backward {
                history.len() - 1
            } else {
                0
            };
            loop {
                let line = &history[i].line;
                let duplicate = self.cycle
                    && history
                        .get(self.index)
                        .is_some_and(|last| last.line == *line);
                if !duplicate && let Some(offset) = line.windows(term.len()).position(|w| w == term)
                {
                    found = Some((i, offset));
                    break;
                }
                if self.backward {
                    if i == 0 {
                        break;
                    }
                    i -= 1;
                } else {
                    if i + 1 == history.len() {
                        break;
                    }
                    i += 1;
                }
            }
        }
        if !self.cycle || found.is_some() {
            self.result.clear();
            self.friendly.clear();
        }
        self.cycle = false;
        if let Some((index, offset)) = found {
            self.index = index;
            let line = &history[index].line;
            // Upstream size check includes three sizeof(char*) terms.
            if line.len() + 3 * std::mem::size_of::<usize>() > MAX_LINE - 1 {
                return;
            }
            self.result = line.clone();
            self.offset = offset;
            self.friendly.extend_from_slice(b"\x1b[0m");
            self.friendly.extend_from_slice(&line[..offset]);
            self.friendly.extend_from_slice(b"\x1b[1m");
            self.friendly.extend_from_slice(term);
            self.friendly.extend_from_slice(b"\x1b[0m");
            self.friendly
                .extend_from_slice(&line[offset + term.len()..]);
        }
    }
}

#[derive(Debug)]
struct State {
    buf: Vec<u8>,
    pos: usize,
    oldpos: usize,
    cols: usize,
    maxrows: usize,
    prompt: Vec<u8>,
    history_index: usize,
    search: Option<Search>,
    suppress_hint: bool,
    mask: bool,
    multiline: bool,
    hints_enabled: bool,
}
impl State {
    fn new(prompt: &[u8], cols: usize, mask: bool) -> Self {
        Self {
            buf: Vec::new(),
            pos: 0,
            oldpos: 0,
            cols: cols.max(1),
            maxrows: 0,
            prompt: cstr(prompt).to_vec(),
            history_index: 0,
            search: None,
            suppress_hint: false,
            mask,
            multiline: true,
            hints_enabled: true,
        }
    }
    fn disable_search(&mut self, discard: bool) {
        if discard {
            self.buf.clear();
            self.pos = 0;
        } else {
            self.suppress_hint = true;
            if let Some(search) = &self.search
                && !search.result.is_empty()
            {
                self.buf = search.result.clone();
                self.buf.truncate(MAX_LINE - 1);
                self.pos = self.buf.len();
            }
        }
        self.search = None;
    }
    fn word_move(&mut self, left: bool) -> bool {
        if (left && self.pos == 0) || (!left && self.pos == self.buf.len()) {
            return false;
        }
        fn word(b: u8) -> bool {
            b == b'_' || b.is_ascii_alphanumeric()
        }
        if left {
            while self.pos > 0 && !word(self.buf[self.pos - 1]) {
                self.pos -= 1;
            }
            while self.pos > 0 && word(self.buf[self.pos - 1]) {
                self.pos -= 1;
            }
        } else {
            while self.pos < self.buf.len() && word(self.buf[self.pos]) {
                self.pos += 1;
            }
            while self.pos < self.buf.len() && !word(self.buf[self.pos]) {
                self.pos += 1;
            }
        }
        true
    }
    fn move_cursor<W: Write>(
        &mut self,
        pos: usize,
        output: &mut W,
        hints: &mut Hints<'_>,
        history: &[Entry],
    ) -> io::Result<()> {
        if self.pos != pos {
            self.pos = pos;
            self.refresh(output, hints, history)?;
        }
        Ok(())
    }
    fn refresh<W: Write>(
        &mut self,
        output: &mut W,
        hints: &mut Hints<'_>,
        history: &[Entry],
    ) -> io::Result<()> {
        let prompt = if let Some(search) = &self.search {
            if search.backward {
                b"(reverse-i-search): ".as_slice()
            } else {
                b"(i-search): ".as_slice()
            }
        } else {
            &self.prompt
        };
        if !self.multiline {
            let plen = prompt.len();
            let mut start = 0;
            let mut len = self.buf.len();
            let mut pos = self.pos;
            while plen + pos >= self.cols && pos > 0 {
                start += 1;
                len = len.saturating_sub(1);
                pos -= 1;
            }
            len = len.min(self.cols.saturating_sub(plen));
            let mut out = b"\r".to_vec();
            out.extend_from_slice(prompt);
            if self.mask {
                out.resize(out.len() + len, b'*');
            } else {
                out.extend_from_slice(&self.buf[start..start + len]);
            }
            if self.search.is_some() || self.suppress_hint {
                self.suppress_hint = false;
            } else if self.hints_enabled
                && plen + self.buf.len() < self.cols
                && let Some(hint) = hints(cstr(&self.buf))
            {
                let mut hint = cstr(&hint).to_vec();
                if !cstr(&self.buf)
                    .last()
                    .is_some_and(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 11 | 12))
                {
                    hint.insert(0, b' ');
                }
                hint.truncate(self.cols - plen - self.buf.len());
                out.extend_from_slice(b"\x1b[0;90;49m");
                out.extend_from_slice(&hint);
                out.extend_from_slice(b"\x1b[0m");
            }
            out.extend_from_slice(b"\x1b[0K");
            out.extend_from_slice(format!("\r\x1b[{}C", pos + plen).as_bytes());
            output.write_all(&out)?;
            return output.flush();
        }
        let plen = prompt.len();
        let mut rows = (plen + self.buf.len()).div_ceil(self.cols);
        let rpos = (plen + self.oldpos + self.cols) / self.cols;
        let old_rows = self.maxrows;
        self.maxrows = self.maxrows.max(rows);
        let mut out = Vec::new();
        if old_rows > rpos {
            out.extend_from_slice(format!("\x1b[{}B", old_rows - rpos).as_bytes());
        }
        for _ in 1..old_rows {
            out.extend_from_slice(b"\r\x1b[0K\x1b[1A");
        }
        out.extend_from_slice(b"\r\x1b[0K");
        out.extend_from_slice(prompt);
        if self.mask {
            out.resize(out.len() + self.buf.len(), b'*');
        } else {
            if let Some(search) = &mut self.search {
                search.update(&self.buf, history);
            }
            if let Some(search) = &self.search
                && !search.result.is_empty()
            {
                out.extend_from_slice(&search.friendly);
            } else {
                out.extend_from_slice(&self.buf);
            }
        }
        if self.search.is_some() || self.suppress_hint {
            self.suppress_hint = false;
        } else if self.hints_enabled
            && plen + self.buf.len() < self.cols
            && let Some(hint) = hints(cstr(&self.buf))
        {
            let mut hint = cstr(&hint).to_vec();
            if !cstr(&self.buf)
                .last()
                .is_some_and(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 11 | 12))
            {
                hint.insert(0, b' ');
            }
            hint.truncate(self.cols - plen - self.buf.len());
            out.extend_from_slice(b"\x1b[0;90;49m");
            out.extend_from_slice(&hint);
            out.extend_from_slice(b"\x1b[0m");
        }
        if self.pos > 0 && self.pos == self.buf.len() && (self.pos + plen).is_multiple_of(self.cols)
        {
            out.extend_from_slice(b"\n\r");
            rows += 1;
            self.maxrows = self.maxrows.max(rows);
        }
        let rpos2 = (plen + self.pos + self.cols) / self.cols;
        if rows > rpos2 {
            out.extend_from_slice(format!("\x1b[{}A", rows - rpos2).as_bytes());
        }
        let mut col = (plen + self.pos) % self.cols;
        if let Some(search) = &self.search
            && !search.result.is_empty()
        {
            col += search.offset;
        }
        out.push(b'\r');
        if col != 0 {
            out.extend_from_slice(format!("\x1b[{col}C").as_bytes());
        }
        self.oldpos = self.pos;
        output.write_all(&out)?;
        output.flush()
    }
}

fn cstr(s: &[u8]) -> &[u8] {
    &s[..s.iter().position(|b| *b == 0).unwrap_or(s.len())]
}
fn byte<R: Read>(input: &mut R) -> io::Result<Option<u8>> {
    let mut b = [0];
    match input.read(&mut b) {
        Ok(0) => Ok(None),
        Ok(_) => Ok(Some(b[0])),
        Err(e) if e.kind() == io::ErrorKind::Interrupted => byte(input),
        Err(e) => Err(e),
    }
}
fn fgets<R: Read>(input: &mut R, max: usize) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    while line.len() < max {
        match byte(input)? {
            None => break,
            Some(b) => {
                line.push(b);
                if b == b'\n' {
                    break;
                }
            }
        }
    }
    if line.is_empty() {
        Ok(None)
    } else {
        Ok(Some(line))
    }
}

#[cfg(any(windows, test))]
mod windows_console {
    use std::io;

    pub(super) fn input_mode(saved: u32) -> u32 {
        // Quick Edit requires EXTENDED_FLAGS for its disable to take effect.
        (saved & !(0x0001 | 0x0002 | 0x0004 | 0x0040)) | 0x0080 | 0x0200
    }
    pub(super) fn output_mode(saved: u32) -> u32 {
        // Process VT, wrap long editor lines, and defer wrap/newline return so
        // the byte engine's explicit LF/CR and cursor movements remain useful.
        saved | 0x0001 | 0x0002 | 0x0004 | 0x0008
    }
    pub(super) fn window_columns(left: i16, right: i16) -> Option<usize> {
        (right >= left).then(|| (i32::from(right) - i32::from(left) + 1) as usize)
    }
    pub(super) trait ConsoleApi {
        fn get_mode(&mut self, handle: isize) -> io::Result<u32>;
        fn set_mode(&mut self, handle: isize, mode: u32) -> io::Result<()>;
    }
    pub(super) struct Modes {
        input: (isize, u32),
        output: Option<(isize, u32)>,
    }
    impl Modes {
        pub(super) fn enable(
            api: &mut impl ConsoleApi,
            input: isize,
            output: isize,
        ) -> io::Result<Self> {
            // Snapshot both before changing either; stdout may be redirected.
            let saved = Self {
                input: (input, api.get_mode(input)?),
                output: api.get_mode(output).ok().map(|mode| (output, mode)),
            };
            let applied = api
                .set_mode(input, input_mode(saved.input.1))
                .and_then(|()| {
                    if let Some((handle, mode)) = saved.output {
                        api.set_mode(handle, output_mode(mode))?;
                    }
                    Ok(())
                });
            if let Err(error) = applied {
                saved.restore(api);
                return Err(error);
            }
            Ok(saved)
        }
        pub(super) fn restore(&self, api: &mut impl ConsoleApi) {
            let _ = api.set_mode(self.input.0, self.input.1);
            if let Some((handle, mode)) = self.output {
                // An input restore failure must not skip the output restore.
                let _ = api.set_mode(handle, mode);
            }
        }
    }

    #[cfg(windows)]
    mod native {
        use super::{ConsoleApi, Modes, window_columns};
        use std::ffi::c_void;
        use std::io;
        type Handle = *mut c_void;
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Coord {
            x: i16,
            y: i16,
        }
        #[repr(C)]
        struct Rect {
            left: i16,
            top: i16,
            right: i16,
            bottom: i16,
        }
        #[repr(C)]
        struct ScreenInfo {
            size: Coord,
            cursor: Coord,
            attributes: u16,
            window: Rect,
            maximum: Coord,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetStdHandle(which: u32) -> Handle;
            fn GetConsoleMode(handle: Handle, mode: *mut u32) -> i32;
            fn SetConsoleMode(handle: Handle, mode: u32) -> i32;
            fn GetConsoleScreenBufferInfo(handle: Handle, info: *mut ScreenInfo) -> i32;
        }
        pub(super) struct Api;
        impl ConsoleApi for Api {
            fn get_mode(&mut self, handle: isize) -> io::Result<u32> {
                let mut mode = 0;
                // SAFETY: the borrowed standard handle is never closed here;
                // mode is writable and the API validates console membership.
                if unsafe { GetConsoleMode(handle as Handle, &mut mode) } == 0 {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(mode)
                }
            }
            fn set_mode(&mut self, handle: isize, mode: u32) -> io::Result<()> {
                // SAFETY: set only documented mode bits on the saved handle.
                if unsafe { SetConsoleMode(handle as Handle, mode) } == 0 {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(())
                }
            }
        }
        pub(crate) fn enable() -> io::Result<Modes> {
            // SAFETY: these APIs borrow process standard handles; no ownership
            // is transferred and no CloseHandle is performed.
            let input = unsafe { GetStdHandle((-10_i32) as u32) } as isize;
            let output = unsafe { GetStdHandle((-11_i32) as u32) } as isize;
            Modes::enable(&mut Api, input, output)
        }
        pub(crate) fn restore(modes: &Modes) {
            modes.restore(&mut Api);
        }
        pub(crate) fn columns() -> Option<usize> {
            let mut info = std::mem::MaybeUninit::<ScreenInfo>::uninit();
            // SAFETY: the API initializes the complete structure on success.
            let handle = unsafe { GetStdHandle((-11_i32) as u32) };
            if unsafe { GetConsoleScreenBufferInfo(handle, info.as_mut_ptr()) } == 0 {
                return None;
            }
            // SAFETY: the successful call above initialized info.
            let info = unsafe { info.assume_init() };
            window_columns(info.window.left, info.window.right)
        }
    }
    #[cfg(windows)]
    pub(super) use native::{columns, enable, restore};
}

struct RawGuard {
    #[cfg(unix)]
    original: Option<libc::termios>,
    #[cfg(windows)]
    windows: Option<windows_console::Modes>,
}
impl RawGuard {
    fn enable(fake: bool) -> io::Result<Self> {
        #[cfg(unix)]
        {
            if fake {
                return Ok(Self { original: None });
            }
            // SAFETY: tcgetattr initializes this valid termios allocation on success.
            let mut original = unsafe { std::mem::zeroed::<libc::termios>() };
            // SAFETY: stdin is an owned process descriptor; original is writable.
            if unsafe { libc::tcgetattr(0, &mut original) } < 0 {
                return Err(io::Error::last_os_error());
            }
            let mut raw = original;
            raw.c_iflag &= !(libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON);
            raw.c_oflag &= !libc::OPOST;
            raw.c_cflag |= libc::CS8;
            raw.c_lflag &= !(libc::ECHO | libc::ICANON | libc::IEXTEN | libc::ISIG);
            raw.c_cc[libc::VMIN] = 1;
            raw.c_cc[libc::VTIME] = 0;
            // SAFETY: raw is initialized and descriptor 0 is valid at entry.
            if unsafe { libc::tcsetattr(0, libc::TCSANOW, &raw) } < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                original: Some(original),
            })
        }
        #[cfg(windows)]
        {
            if fake {
                return Ok(Self { windows: None });
            }
            Ok(Self {
                windows: Some(windows_console::enable()?),
            })
        }
        #[cfg(not(any(unix, windows)))]
        {
            if fake {
                Ok(Self {})
            } else {
                Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "Terminal raw mode requires Unix",
                ))
            }
        }
    }
}
impl Drop for RawGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Some(modes) = &self.windows {
            windows_console::restore(modes);
        }
        #[cfg(unix)]
        if let Some(original) = &self.original {
            // SAFETY: original was saved by successful tcgetattr on this fd.
            unsafe {
                libc::tcsetattr(0, libc::TCSANOW, original);
            }
        }
    }
}
fn cursor<R: Read, W: Write>(input: &mut R, output: &mut W) -> io::Result<Option<usize>> {
    output.write_all(b"\x1b[6n")?;
    output.flush()?;
    let mut reply = Vec::new();
    while reply.len() < 31 {
        let Some(b) = byte(input)? else {
            return Ok(None);
        };
        if b == b'R' {
            break;
        }
        reply.push(b);
    }
    Ok(reply
        .strip_prefix(b"\x1b[")
        .and_then(|s| s.split(|b| *b == b';').nth(1))
        .and_then(|s| std::str::from_utf8(s).ok())
        .and_then(|s| s.parse().ok()))
}
fn columns<R: Read, W: Write>(input: &mut R, output: &mut W, fake: bool) -> io::Result<usize> {
    if fake {
        return Ok(80);
    }
    #[cfg(unix)]
    {
        // SAFETY: ioctl writes to a valid winsize allocation.
        let mut size = unsafe { std::mem::zeroed::<libc::winsize>() };
        // SAFETY: TIOCGWINSZ expects a pointer to winsize; stdout is fd 1.
        if unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut size) } == 0 && size.ws_col != 0 {
            return Ok(usize::from(size.ws_col));
        }
    }
    #[cfg(windows)]
    if let Some(width) = windows_console::columns() {
        return Ok(width);
    }
    let Some(start) = cursor(input, output)? else {
        return Ok(80);
    };
    output.write_all(b"\x1b[999C")?;
    let Some(end) = cursor(input, output)? else {
        return Ok(80);
    };
    if end > start {
        output.write_all(format!("\x1b[{}D", end - start).as_bytes())?;
    }
    Ok(end.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn edit(editor: &mut Editor, keys: &[u8]) -> (Option<Vec<u8>>, Vec<u8>) {
        let mut out = Vec::new();
        let mut reader = keys;
        let result = editor
            .edit(
                &mut reader,
                &mut out,
                &mut Vec::new(),
                b"> ",
                80,
                &mut |_| vec![],
                &mut |_| None,
            )
            .unwrap();
        (result, out)
    }
    // Provenance: pinned redis-cli.tcl Interactive CLI "should find first
    // search result", "should find and use the first search result", and
    // "should find second search result if user presses ctrl+r again".
    #[test]
    fn reverse_search_highlighting_and_cycle() {
        let mut editor = Editor::new();
        editor.add_history(b"keys one", false);
        editor.add_history(b"keys two", false);
        let (line, out) = edit(&mut editor, b"\x12ey\x12\r");
        // Enter refreshes search once more before accepting it; upstream restarts
        // from the newest result on that refresh, even after cycling.
        assert_eq!(line, Some(b"keys two".to_vec()));
        assert!(
            out.windows(b"(reverse-i-search): \x1b[0mk\x1b[1mey\x1b[0ms two".len())
                .any(|w| w == b"(reverse-i-search): \x1b[0mk\x1b[1mey\x1b[0ms two")
        );
        assert!(
            out.windows(b"(reverse-i-search): \x1b[0mk\x1b[1mey\x1b[0ms one".len())
                .any(|w| w == b"(reverse-i-search): \x1b[0mk\x1b[1mey\x1b[0ms one")
        );
        assert!(out.ends_with(b"> keys two\r\x1b[10C"));
    }
    // redis-cli.tcl "should find second search result if user presses ctrl+s".
    #[test]
    fn forward_search_cycles_oldest_first() {
        let mut editor = Editor::new();
        editor.add_history(b"keys id-one", false);
        editor.add_history(b"keys id-two", false);
        let (line, out) = edit(&mut editor, b"\x13id\x13\r");
        assert_eq!(line, Some(b"keys id-one".to_vec()));
        assert!(
            out.windows(b"(i-search): \x1b[0mkeys \x1b[1mid\x1b[0m-one".len())
                .any(|w| w == b"(i-search): \x1b[0mkeys \x1b[1mid\x1b[0m-one")
        );
    }
    // redis-cli.tcl ctrl+g/arrow exits and tab persistence cases, with
    // explicit exact returned bytes in addition to the upstream prompt check.
    #[test]
    fn search_cancel_arrows_and_tab() {
        for cancel in [
            b"\x07".as_slice(),
            b"\x03",
            b"\x1b[A",
            b"\x1b[B",
            b"\x1b[C",
            b"\x1b[D",
            b"\x1bb",
            b"\x1bf",
        ] {
            let mut editor = Editor::new();
            editor.add_history(b"GET one", false);
            let mut keys = b"\x12one".to_vec();
            keys.extend_from_slice(cancel);
            keys.extend_from_slice(b"PING\r");
            assert_eq!(edit(&mut editor, &keys).0, Some(b"PING".to_vec()));
        }
        let mut editor = Editor::new();
        editor.add_history(b"GET one", false);
        assert_eq!(
            edit(&mut editor, b"\x12one\t suffix\r").0,
            Some(b"GET one suffix".to_vec())
        );
        assert_eq!(
            edit(&mut Editor::new(), b"\x12GET blah\t\r").0,
            Some(b"GET blah".to_vec())
        );
    }
    #[test]
    fn search_without_match_submits_query_and_cycle_keeps_last_match() {
        assert_eq!(
            edit(&mut Editor::new(), b"\x12PING\r").0,
            Some(b"PING".to_vec())
        );
        let mut editor = Editor::new();
        editor.add_history(b"GET one", false);
        assert_eq!(
            edit(&mut editor, b"\x12one\x12\x12\r").0,
            Some(b"GET one".to_vec())
        );
    }
    #[test]
    fn exact_multiline_refresh_escape_bytes() {
        let mut state = State::new(b"> ", 5, false);
        state.buf = b"abc".to_vec();
        state.pos = 3;
        let mut out = Vec::new();
        state.refresh(&mut out, &mut |_| None, &[]).unwrap();
        assert_eq!(out, b"\r\x1b[0K> abc\n\r\r");
        assert_eq!(state.maxrows, 2);
        state.pos = 1;
        out.clear();
        state.refresh(&mut out, &mut |_| None, &[]).unwrap();
        assert_eq!(out, b"\r\x1b[0K\x1b[1A\r\x1b[0K> abc\r\x1b[3C");
    }
    #[test]
    fn exact_single_row_insert_and_enter_refresh() {
        let (line, out) = edit(&mut Editor::new(), b"a\r");
        assert_eq!(line, Some(b"a".to_vec()));
        assert_eq!(out, b"> \r\x1b[0K> a\r\x1b[3C\r\x1b[0K> a\r\x1b[3C");
    }
    #[test]
    fn hints_have_cli_color_spacing_and_are_removed_on_enter() {
        let mut editor = Editor::new();
        let mut out = Vec::new();
        let line = editor
            .edit(
                &mut b"GET \r".as_slice(),
                &mut out,
                &mut Vec::new(),
                b"> ",
                80,
                &mut |_| vec![],
                &mut |_| Some(b"key".to_vec()),
            )
            .unwrap();
        assert_eq!(line, Some(b"GET ".to_vec()));
        assert!(
            out.windows(b"GET\x1b[0;90;49m key\x1b[0m".len())
                .any(|w| w == b"GET\x1b[0;90;49m key\x1b[0m")
        );
        assert!(
            out.windows(b"GET \x1b[0;90;49mkey\x1b[0m".len())
                .any(|w| w == b"GET \x1b[0;90;49mkey\x1b[0m")
        );
        assert!(out.ends_with(b"\r\x1b[0K> GET \r\x1b[6C"));
    }
    #[test]
    fn hints_truncated_to_available_columns_and_suppressed_during_search() {
        let mut state = State::new(b"> ", 6, false);
        state.buf = b"a".to_vec();
        state.pos = 1;
        let mut out = Vec::new();
        state
            .refresh(&mut out, &mut |_| Some(b"long hint".to_vec()), &[])
            .unwrap();
        assert_eq!(out, b"\r\x1b[0K> a\x1b[0;90;49m lo\x1b[0m\r\x1b[3C");
        state.search = Some(Search::new(true));
        out.clear();
        state
            .refresh(
                &mut out,
                &mut |_| panic!("search must not request hint"),
                &[],
            )
            .unwrap();
    }
    #[test]
    fn editing_controls_and_escape_sequences() {
        for (keys, expected) in [
            (b"abc\x01X\x05Y\r".as_slice(), b"XabcY".as_slice()),
            (b"abc\x02\x02\x04\r", b"ac"),
            (b"abc\x02\x14\r", b"acb"),
            (b"abc\x02\x0b\r", b"ab"),
            (b"abc\x15X\r", b"X"),
            (b"abc def  \x17\r", b"abc "),
            (b"abc\x7f\x08\r", b"a"),
            (b"abc\x1b[H\x1b[3~\x1b[FZ\r", b"bcZ"),
            (b"abc\x1bOHx\x1bOFy\r", b"xabcy"),
            (b"abc\x1b[D\x1b[DZ\x1b[CQ\r", b"aZbQc"),
            (b"ab cd\x1bbX\x1bfY\r", b"ab XcdY"),
            (b"ab cd\x1b[1;5DX\x1b[1;3CY\r", b"ab XcdY"),
            (b"abc\x01\x06Z\r", b"aZbc"),
        ] {
            assert_eq!(
                edit(&mut Editor::new(), keys).0,
                Some(expected.to_vec()),
                "{keys:?}"
            );
        }
    }
    #[test]
    fn ctrl_l_and_exit_controls() {
        let (line, out) = edit(&mut Editor::new(), b"abc\x0c\r");
        assert_eq!(line, Some(b"abc".to_vec()));
        assert!(out.windows(7).any(|w| w == b"\x1b[H\x1b[2J"));
        assert_eq!(edit(&mut Editor::new(), b"\x04").0, None);
        assert_eq!(edit(&mut Editor::new(), b"abc\x03").0, None);
    }
    #[test]
    fn history_navigation_retains_draft_and_modified_entries() {
        let mut editor = Editor::new();
        editor.add_history(b"one", false);
        editor.add_history(b"two", true);
        assert_eq!(
            edit(&mut editor, b"draft\x10X\x10\x0e\x0e\r").0,
            Some(b"draft".to_vec())
        );
        assert_eq!(editor.history[1].line, b"twoX");
        assert!(editor.history[1].sensitive);
        assert_eq!(edit(&mut editor, b"\x1b[A\r").0, Some(b"twoX".to_vec()));
    }
    #[test]
    fn history_maxlen_duplicates_and_sensitive_flags() {
        let mut editor = Editor::new();
        assert!(!editor.set_history_max_len(0));
        assert!(editor.set_history_max_len(2));
        assert!(editor.add_history(b"one", false));
        assert!(!editor.add_history(b"one", true));
        assert!(!editor.history[0].sensitive);
        editor.add_history(b"two", true);
        editor.add_history(b"three", false);
        assert_eq!(
            editor
                .history
                .iter()
                .map(|e| e.line.as_slice())
                .collect::<Vec<_>>(),
            vec![b"two".as_slice(), b"three"]
        );
        assert!(editor.set_history_max_len(1));
        assert_eq!(editor.history[0].line, b"three");
    }
    #[test]
    fn history_persistence_bytes_permissions_and_sensitive_filter() {
        let dir = std::env::temp_dir().join(format!(
            "rcli-terminal-history-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("history");
        let mut editor = Editor::new();
        editor.set_history_file(Some(path.clone()));
        assert_eq!(
            editor.load_history().unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        editor.add_history(b"AUTH secret", true);
        editor.add_history(b"GET \xff\0hidden", false);
        editor.save_history().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"GET \xff\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::write(&path, b"first\rignored\nsecond\n").unwrap();
        editor.load_history().unwrap();
        assert_eq!(editor.history[2].line, b"first");
        assert_eq!(editor.history[3].line, b"second");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn completion_cycles_choices_and_original_and_beeps() {
        let mut editor = Editor::new();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let result = editor
            .edit(
                &mut b"G\t\t\t\t!\r".as_slice(),
                &mut out,
                &mut err,
                b"> ",
                80,
                &mut |_| vec![b"GET".to_vec(), b"GEO".to_vec()],
                &mut |_| None,
            )
            .unwrap();
        assert_eq!(result, Some(b"GET!".to_vec()));
        assert_eq!(err, b"\x07");
        let result = editor
            .edit(
                &mut b"G\t\x1b[D!\r".as_slice(),
                &mut out,
                &mut err,
                b"> ",
                80,
                &mut |_| vec![b"GET".to_vec()],
                &mut |_| None,
            )
            .unwrap();
        assert_eq!(result, Some(b"!G".to_vec()));
    }
    #[test]
    fn raw_limit_and_pipe_fgets_have_upstream_boundaries() {
        let mut keys = b"x".repeat(MAX_LINE + 100);
        keys.push(b'\r');
        assert_eq!(
            edit(&mut Editor::new(), &keys).0.unwrap().len(),
            MAX_LINE - 1
        );
        assert_eq!(
            fgets(&mut b"a\r\nb\n".as_slice(), usize::MAX).unwrap(),
            Some(b"a\r\n".to_vec())
        );
        let mut input = b"abcdef\n".as_slice();
        assert_eq!(fgets(&mut input, 3).unwrap(), Some(b"abc".to_vec()));
        assert_eq!(fgets(&mut input, 3).unwrap(), Some(b"def".to_vec()));
    }
    #[test]
    fn completion_nul_is_not_inserted() {
        let mut editor = Editor::new();
        let mut out = Vec::new();
        let result = editor
            .edit(
                &mut b"G\t\0\r".as_slice(),
                &mut out,
                &mut Vec::new(),
                b"> ",
                80,
                &mut |_| vec![b"GET".to_vec()],
                &mut |_| None,
            )
            .unwrap();
        assert_eq!(result, Some(b"GET".to_vec()));
        assert_eq!(
            out,
            b"> \r\x1b[0K> G\r\x1b[3C\r\x1b[0K> GET\r\x1b[5C\r\x1b[0K> GET\r\x1b[5C"
        );
    }
    #[test]
    fn completion_signed_byte_ends_line_like_upstream() {
        // completeLine returns int but linenoiseEdit stores it in signed char;
        // byte 0xff after Tab therefore follows the read-error return path.
        let mut editor = Editor::new();
        let mut out = Vec::new();
        let result = editor
            .edit(
                &mut b"G\t\xffignored\r".as_slice(),
                &mut out,
                &mut Vec::new(),
                b"> ",
                80,
                &mut |_| vec![b"GET".to_vec()],
                &mut |_| None,
            )
            .unwrap();
        assert_eq!(result, Some(b"GET".to_vec()));
        assert_eq!(out, b"> \r\x1b[0K> G\r\x1b[3C\r\x1b[0K> GET\r\x1b[5C");
    }
    #[test]
    fn word_motion_at_boundary_does_not_refresh() {
        // Minimal regression from differential mixed-key sequence: pinned
        // linenoiseEditMoveWordLeft/Right return before refresh at boundaries.
        let (line, out) = edit(&mut Editor::new(), b"\x1bb\x1bf\r");
        assert_eq!(line, Some(Vec::new()));
        assert_eq!(out, b"> \r\x1b[0K> \r\x1b[2C");
    }
    #[test]
    fn password_single_line_masking_and_no_callback_refresh() {
        let mut editor = Editor::new();
        editor.set_mask_mode(true);
        editor.multiline = false;
        editor.hints_enabled = false;
        editor.completion_enabled = false;
        let (line, out) = edit(&mut editor, b"secret\r");
        assert_eq!(line, Some(b"secret".to_vec()));
        assert_eq!(out, b"> ******");
        let (line, out) = edit(&mut editor, b"ab\x7fX\r");
        assert_eq!(line, Some(b"aX".to_vec()));
        assert_eq!(out, b"> **\r> *\x1b[0K\r\x1b[3C*");
        let _password_reader = Editor::read_password;
    }
    #[test]
    fn initial_history_placeholder_matches_eviction_and_enter_removal() {
        let mut editor = Editor::new();
        editor.set_history_max_len(2);
        editor.add_history(b"one", false);
        editor.add_history(b"two", true);
        assert_eq!(edit(&mut editor, b"\r").0, Some(Vec::new()));
        assert_eq!(editor.history.len(), 1);
        assert_eq!(editor.history[0].line, b"two");
        assert!(editor.history[0].sensitive);
        // Ctrl-C does not remove the placeholder in pinned linenoise.
        assert_eq!(edit(&mut editor, b"\x03").0, None);
        assert_eq!(editor.history.last().unwrap().line, b"");
    }
    #[test]
    fn cycling_skips_identical_historical_strings() {
        let mut editor = Editor::new();
        editor.add_history(b"GET first", false);
        editor.add_history(b"GET same", false);
        editor.add_history(b"PING", false);
        editor.add_history(b"GET same", false);
        assert_eq!(
            edit(&mut editor, b"\x12GET\x12\t\r").0,
            Some(b"GET first".to_vec())
        );
    }
    #[test]
    fn mask_cursor_query_and_fake_columns() {
        let mut editor = Editor::new();
        editor.set_mask_mode(true);
        let (_, out) = edit(&mut editor, b"x\r");
        assert!(out.windows(3).any(|w| w == b"> *"));
        let mut out = Vec::new();
        assert_eq!(
            cursor(&mut b"\x1b[7;25R".as_slice(), &mut out).unwrap(),
            Some(25)
        );
        assert_eq!(out, b"\x1b[6n");
        assert_eq!(
            columns(&mut b"".as_slice(), &mut Vec::new(), true).unwrap(),
            80
        );
        let _guard = RawGuard::enable(true).unwrap();
        // Ensure public read API remains reachable in the standalone test crate.
        let _reader = Editor::read_line;
    }
}

#[cfg(test)]
mod windows_mode_regressions {
    use super::windows_console::{ConsoleApi, Modes, input_mode, output_mode, window_columns};
    use std::collections::BTreeMap;
    use std::io;

    #[derive(Default)]
    struct FakeConsole {
        modes: BTreeMap<isize, u32>,
        changes: Vec<(isize, u32)>,
        fail_output_apply: bool,
        fail_input_restore: bool,
    }
    impl FakeConsole {
        fn new() -> Self {
            Self {
                modes: [(11, 503), (12, 0)].into(),
                ..Self::default()
            }
        }
    }
    impl ConsoleApi for FakeConsole {
        fn get_mode(&mut self, handle: isize) -> io::Result<u32> {
            self.modes
                .get(&handle)
                .copied()
                .ok_or_else(|| io::ErrorKind::NotFound.into())
        }
        fn set_mode(&mut self, handle: isize, mode: u32) -> io::Result<()> {
            self.changes.push((handle, mode));
            if (self.fail_output_apply && handle == 12 && mode == output_mode(0))
                || (self.fail_input_restore && handle == 11 && mode == 503)
            {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            self.modes.insert(handle, mode);
            Ok(())
        }
    }
    #[test]
    fn windows_raw_keys_remove_console_consumption_preserving_other_bits() {
        // LINE/ECHO/PROCESSED/QUICK_EDIT must not consume editor keys.
        // EXTENDED_FLAGS is required to apply the Quick Edit change.
        assert_eq!(input_mode(0x47), 0x280);
        assert_eq!(input_mode(0x1000 | 0x18 | 0x47), 0x1000 | 0x18 | 0x280);
        assert_eq!(output_mode(0), 0x0f);
        assert_eq!(output_mode(0x1000), 0x100f);
    }
    #[test]
    fn windows_output_failure_rolls_back_original_input_and_output() {
        let mut api = FakeConsole::new();
        api.fail_output_apply = true;
        assert!(Modes::enable(&mut api, 11, 12).is_err());
        assert_eq!(api.modes, [(11, 503), (12, 0)].into());
        assert_eq!(&api.changes[api.changes.len() - 2..], &[(11, 503), (12, 0)]);
    }
    #[test]
    fn windows_restore_output_even_if_input_restore_fails() {
        let mut api = FakeConsole::new();
        let saved = Modes::enable(&mut api, 11, 12).unwrap();
        api.fail_input_restore = true;
        saved.restore(&mut api);
        assert_eq!(api.modes[&12], 0);
        assert_eq!(&api.changes[api.changes.len() - 2..], &[(11, 503), (12, 0)]);
    }
    #[test]
    fn windows_redirected_output_only_changes_input_and_width_is_visible_window() {
        let mut api = FakeConsole::new();
        api.modes.remove(&12);
        let saved = Modes::enable(&mut api, 11, 12).unwrap();
        saved.restore(&mut api);
        assert_eq!(api.changes, vec![(11, input_mode(503)), (11, 503)]);
        assert_eq!(window_columns(20, 49), Some(30));
        assert_eq!(window_columns(49, 49), Some(1));
        assert_eq!(window_columns(50, 49), None);
    }
}
