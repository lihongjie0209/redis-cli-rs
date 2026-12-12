//! Additional diagnostic modes, following pinned redis-cli.c at
//! 666220065b7cd5073fde6d176dbd278b510c263c. Runtime timing is measured;
//! deterministic formatters and random-stream helpers are tested separately.
use crate::{
    args::Config,
    resp::Reply,
    session::{Session, error_text},
};
use hdrhistogram::Histogram;
use std::collections::HashSet;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct ExtraOptions {
    pub stat: bool,
    pub latency_dist: bool,
    pub mono: bool,
    pub intrinsic_latency: Option<i32>,
    pub lru_test: Option<i64>,
    pub vset_recall: Option<Vec<u8>>,
    pub vset_recall_ele: i32,
    pub vset_recall_count: i32,
    pub vset_recall_ef: i32,
}
impl Default for ExtraOptions {
    fn default() -> Self {
        Self {
            stat: false,
            latency_dist: false,
            mono: false,
            intrinsic_latency: None,
            lru_test: None,
            vset_recall: None,
            vset_recall_ele: 1,
            vset_recall_count: 100,
            vset_recall_ef: 500,
        }
    }
}
impl ExtraOptions {
    pub fn enabled(&self) -> bool {
        self.stat
            || self.latency_dist
            || self.intrinsic_latency.is_some()
            || self.lru_test.is_some()
            || self.vset_recall.is_some()
    }
    pub fn requires_connection(&self) -> bool {
        self.stat || self.latency_dist || self.lru_test.is_some() || self.vset_recall.is_some()
    }
}
/// Return the first index after a recognized option; None leaves it to parent.
pub fn parse_option(
    options: &mut ExtraOptions,
    args: &[Vec<u8>],
    index: usize,
) -> std::result::Result<Option<usize>, Vec<u8>> {
    let Some(flag) = args.get(index).map(|b| cstr(b)) else {
        return Ok(None);
    };
    match flag {
        b"--stat" => options.stat = true,
        b"--latency-dist" => options.latency_dist = true,
        b"--mono" => options.mono = true,
        b"--intrinsic-latency"
        | b"--lru-test"
        | b"--vset-recall"
        | b"--vset-recall-ele"
        | b"--vset-recall-count"
        | b"--vset-recall-ef" => {
            let Some(value) = args.get(index + 1) else {
                return Ok(None);
            };
            match flag {
                b"--intrinsic-latency" => options.intrinsic_latency = Some(integer(value) as i32),
                b"--lru-test" => options.lru_test = Some(integer(value)),
                b"--vset-recall" => options.vset_recall = Some(cstr(value).to_vec()),
                b"--vset-recall-ele" => options.vset_recall_ele = (integer(value) as i32).max(1),
                b"--vset-recall-count" => {
                    options.vset_recall_count = (integer(value) as i32).max(1)
                }
                _ => options.vset_recall_ef = (integer(value) as i32).max(1),
            }
            return Ok(Some(index + 2));
        }
        _ => return Ok(None),
    }
    Ok(Some(index + 1))
}
fn cstr(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len())]
}
fn integer(bytes: &[u8]) -> i64 {
    let bytes = cstr(bytes);
    let mut i = 0;
    while bytes
        .get(i)
        .is_some_and(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 11 | 12))
    {
        i += 1;
    }
    let negative = bytes.get(i) == Some(&b'-');
    if matches!(bytes.get(i), Some(b'-' | b'+')) {
        i += 1;
    }
    let mut n = 0u64;
    let cap = if negative {
        1u64 << 63
    } else {
        i64::MAX as u64
    };
    while let Some(b) = bytes.get(i).filter(|b| b.is_ascii_digit()) {
        n = n
            .saturating_mul(10)
            .saturating_add(u64::from(*b - b'0'))
            .min(cap);
        i += 1;
    }
    if negative {
        n.wrapping_neg() as i64
    } else {
        n as i64
    }
}
fn args(parts: &[&[u8]]) -> Vec<Vec<u8>> {
    parts.iter().map(|b| b.to_vec()).collect()
}
#[derive(Debug)]
pub(crate) struct Failure(pub(crate) Vec<u8>);
type Result<T> = std::result::Result<T, Failure>;
impl From<io::Error> for Failure {
    fn from(_: io::Error) -> Self {
        Self(b"\nI/O error\n".to_vec())
    }
}
fn failure(parts: &[&[u8]]) -> Failure {
    Failure(parts.concat())
}
pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|v| v.as_micros() as i64)
        .unwrap_or(0)
}
/// Sleep using the source's wrapping useconds_t conversion.
pub(crate) fn pause(micros: i64) {
    let micros = micros as u32;
    #[cfg(unix)]
    // SAFETY: usleep's duration is an integer, and its interrupted return is
    // intentionally not retried, matching the source loops.
    unsafe {
        libc::usleep(micros);
    }
    #[cfg(not(unix))]
    std::thread::sleep(std::time::Duration::from_micros(u64::from(micros)));
}
fn configured_interval(config: &Config) -> i64 {
    crate::input::interval_micros(config.interval)
}
fn text_float(value: f64, precision: usize) -> String {
    if value.is_nan() {
        "-nan".to_owned()
    } else if value == f64::INFINITY {
        "inf".to_owned()
    } else if value == f64::NEG_INFINITY {
        "-inf".to_owned()
    } else {
        format!("{value:.precision$}")
    }
}
fn reply_string(reply: &Reply) -> Option<&[u8]> {
    match reply {
        Reply::Bulk(s)
        | Reply::Simple(s)
        | Reply::Error(s)
        | Reply::Double(s)
        | Reply::BigNumber(s)
        | Reply::Verbatim(_, s) => Some(cstr(s)),
        _ => None,
    }
}

// cliSecureConnection only supplies an error string for TLS configuration or
// identity failures. Generic SSL_connect failures leave it NULL and retry.
fn tls_reconnect_error(error: &io::Error) -> Option<String> {
    error.to_string().strip_prefix("TLS: ").map(str::to_owned)
}

/// Reconnect only transport failures, without replaying AUTH/SELECT/HELLO,
/// as reconnectingRedisCommand does. The source reconnect uses TCP even if
/// the first connection was a Unix socket.
pub(crate) fn reconnecting(
    session: &mut Session,
    config: &Config,
    command: &[Vec<u8>],
    out: &mut impl Write,
) -> Result<Reply> {
    let mut tries = 0u64;
    loop {
        match session.command(command) {
            Ok(reply) => {
                if tries > 0 {
                    out.write_all(b"\r\x1b[0K")?;
                }
                return Ok(reply);
            }
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                return Err(failure(&[b"Error: ", error_text(&error).as_bytes(), b"\n"]));
            }
            Err(_) => {
                if tries > 0 {
                    out.write_all(b"\r\x1b[0K")?;
                }
                let mut reconnect_config = config.clone();
                reconnect_config.socket = None;
                reconnect_config.socket_bytes = None;
                loop {
                    tries += 1;
                    write!(out, "\r\x1b[0KReconnecting... {tries}\r")?;
                    out.flush()?;
                    session.disconnect();
                    let attempt = Session::connect(&reconnect_config);
                    if let Err(error) = &attempt
                        && let Some(message) = tls_reconnect_error(error)
                    {
                        return Err(failure(&[b"TLS Error: ", message.as_bytes(), b"\n"]));
                    }
                    pause(1_000_000);
                    if let Ok(replacement) = attempt {
                        *session = replacement;
                        break;
                    }
                }
            }
        }
    }
}

pub(crate) struct RawOutput;
impl Write for RawOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        crate::stdio::stdout().write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        crate::stdio::stdout().flush()
    }
}
// These source modes ignore printf/fprintf/fflush return values. Inherited
// SIGPIPE policy is restored by main; a default signal still terminates in
// the underlying write, while SIG_IGN must not become a new exit1 diagnostic.
pub(crate) struct IgnoredWrites<W: Write>(pub(crate) W);
impl<W: Write> Write for IgnoredWrites<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let _ = self.0.write_all(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        let _ = self.0.flush();
        Ok(())
    }
}
pub(crate) struct COutput<'a, W: Write> {
    writer: &'a mut W,
    line_buffered: bool,
    capacity: usize,
    pending: Vec<u8>,
    native: bool,
}
impl<'a, W: Write> COutput<'a, W> {
    pub(crate) fn new(writer: &'a mut W, line_buffered: bool, capacity: usize) -> Self {
        Self {
            writer,
            line_buffered,
            capacity: capacity.max(1),
            pending: Vec::new(),
            native: false,
        }
    }
}
impl<'a, W: Write> COutput<'a, W> {
    /// Production backs this direct path with RawOutput and the shared libc FILE.
    /// The generic constructor remains available to deterministic writer oracles.
    pub(crate) fn native(writer: &'a mut W) -> Self {
        let mut output = Self::new(writer, false, stdout_buffer_size());
        output.native = true;
        output
    }
}
impl<W: Write> Write for COutput<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.native {
            return self.writer.write(bytes);
        }
        let mut rest = bytes;
        while !rest.is_empty() {
            if self.pending.len() == self.capacity {
                self.flush()?;
            }
            let mut take = rest.len().min(self.capacity - self.pending.len());
            if self.line_buffered
                && let Some(index) = rest[..take].iter().position(|b| *b == b'\n')
            {
                take = index + 1;
            }
            self.pending.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
            if self.line_buffered && self.pending.last() == Some(&b'\n') {
                self.flush()?;
            }
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.native {
            return self.writer.flush();
        }
        let _ = self.writer.write_all(&self.pending);
        self.pending.clear();
        let _ = self.writer.flush();
        Ok(())
    }
}
pub(crate) fn stdout_buffer_size() -> usize {
    #[cfg(unix)]
    {
        // SAFETY: fstat initializes this valid stat allocation on success.
        let mut status = unsafe { std::mem::zeroed::<libc::stat>() };
        // SAFETY: fd1 is stdout; the stat pointer is writable and initialized.
        if unsafe { libc::fstat(1, &mut status) } == 0
            && status.st_blksize > 0
            && status.st_blksize < 8192
        {
            return status.st_blksize as usize;
        }
    }
    8192
}

pub fn run(
    session: Option<&mut Session>,
    config: &Config,
    options: &ExtraOptions,
) -> io::Result<u8> {
    let mut raw_output = RawOutput;
    let mut out = COutput::native(&mut raw_output);
    let mut err = IgnoredWrites(crate::stdio::stderr().lock());
    let result = if options.latency_dist {
        match session {
            Some(s) => latency_dist(s, config, options, &mut out),
            None => return Ok(1),
        }
    } else if options.vset_recall.is_some() {
        match session {
            Some(s) => vset_recall(s, config, options, &mut out, &mut err),
            None => return Ok(1),
        }
    } else if options.stat {
        match session {
            Some(s) => stat(s, config, &mut out, &mut err),
            None => return Ok(1),
        }
    } else if let Some(size) = options.lru_test {
        match session {
            Some(s) => lru(s, size, &mut out, &mut err),
            None => return Ok(1),
        }
    } else if let Some(duration) = options.intrinsic_latency {
        intrinsic(duration, &mut out)
    } else {
        Ok(())
    };
    match result {
        Ok(()) => {
            out.flush()?;
            Ok(0)
        }
        Err(Failure(message)) => {
            err.write_all(&message)?;
            // C exit flushes pending stdout only after the stderr diagnostic.
            out.flush()?;
            Ok(1)
        }
    }
}

const COLOR_PALETTE: &[u8] = &[
    0, 233, 234, 235, 237, 239, 241, 243, 245, 247, 144, 143, 142, 184, 226, 214, 208, 202, 196,
];
const MONO_PALETTE: &[u8] = &[
    0, 233, 234, 235, 237, 239, 241, 243, 245, 247, 249, 251, 253,
];
const DIST_LIMITS: [i64; 31] = [
    10, 125, 250, 500, 1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000, 20000, 30000,
    40000, 50000, 100000, 200000, 300000, 400000, 500000, 1000000, 2000000, 4000000, 8000000,
    16000000, 30000000, 60000000, 0,
];
const DIST_LABELS: &[u8; 31] = b".-*#123456789ABCDEFGHIJKLMNOPQ?";
fn dist_legend(mono: bool) -> Vec<u8> {
    let mut out=b"---------------------------------------------\n. - * #          .01 .125 .25 .5 milliseconds\n1,2,3,...,9      from 1 to 9     milliseconds\nA,B,C,D,E        10,20,30,40,50  milliseconds\nF,G,H,I,J        .1,.2,.3,.4,.5       seconds\nK,L,M,N,O,P,Q,?  1,2,4,8,16,30,60,>60 seconds\nFrom 0 to 100%: ".to_vec();
    for color in if mono { MONO_PALETTE } else { COLOR_PALETTE } {
        out.extend_from_slice(format!("\x1b[48;5;{color}m ").as_bytes());
    }
    out.extend_from_slice(b"\x1b[0m\n---------------------------------------------\n");
    out
}
#[derive(Default)]
struct Dist {
    counts: [u64; 31],
    total: u64,
}
impl Dist {
    fn add(&mut self, micros: i64) {
        let i = DIST_LIMITS
            .iter()
            .position(|max| *max == 0 || micros <= *max)
            .unwrap_or(30);
        self.counts[i] += 1;
        self.total += 1;
    }
    fn render(&mut self, mono: bool) -> Vec<u8> {
        let palette = if mono { MONO_PALETTE } else { COLOR_PALETTE };
        let mut out = b"\x1b[38;5;0m".to_vec();
        for (i, count) in self.counts.iter_mut().enumerate() {
            let index =
                (*count as f64 / self.total as f64 * (palette.len() - 1) as f64).ceil() as usize;
            let color = palette[index.min(palette.len() - 1)];
            out.extend_from_slice(format!("\x1b[48;5;{color}m").as_bytes());
            out.push(DIST_LABELS[i]);
            *count = 0;
        }
        self.total = 0;
        out.extend_from_slice(b"\x1b[0m\n");
        out
    }
}
fn latency_dist(
    session: &mut Session,
    config: &Config,
    options: &ExtraOptions,
    out: &mut impl Write,
) -> Result<()> {
    let mut history_start = now();
    let interval = configured_interval(config);
    let interval = if interval == 0 { 1000 } else { interval / 1000 };
    let mut outputs = 0u64;
    let mut samples = Dist::default();
    loop {
        let start = now();
        let _reply = reconnecting(session, config, &args(&[b"PING"]), out)?;
        samples.add(now().wrapping_sub(start));
        if samples.total > 0 && now().wrapping_sub(history_start) / 1000 > interval {
            if outputs.is_multiple_of(20) {
                out.write_all(&dist_legend(options.mono))?;
            }
            outputs += 1;
            out.write_all(&samples.render(options.mono))?;
            out.flush()?;
            history_start = now();
        }
        pause(10_000);
    }
}

const STAT_HEADER:&[u8]=b"------- data ------ --------------------- load -------------------- - child -\nkeys       mem      clients blocked requests            connections          \n";
fn info_field<'a>(info: &'a [u8], field: &[u8]) -> Option<&'a [u8]> {
    let info = cstr(info);
    let at = info
        .windows(field.len())
        .position(|w| w == field)?
        .checked_add(field.len() + 1)?;
    let remainder = info.get(at..)?;
    let end = remainder
        .iter()
        .position(|b| matches!(b, b'\r' | b','))
        .unwrap_or(remainder.len());
    Some(&remainder[..end])
}
fn long_info(info: &[u8], field: &[u8]) -> i64 {
    info_field(info, field).map(integer).unwrap_or(i64::MIN)
}
fn human(n: i64, previous: &str) -> String {
    // Preserve the pinned bytesToHuman buffer behavior at its boundaries.
    if n == i64::MIN {
        return "--9223372036854775808B".to_owned();
    }
    if n.unsigned_abs() >= 1u64 << 50 {
        return if n < 0 {
            format!("-{}", previous.get(1..).unwrap_or(""))
        } else {
            previous.to_owned()
        };
    }
    let negative = n < 0;
    let magnitude = n.unsigned_abs();
    let mut s = if magnitude < 1024 {
        format!("{magnitude}B")
    } else if magnitude < 1 << 20 {
        format!("{:.2}K", magnitude as f64 / 1024.0)
    } else if magnitude < 1 << 30 {
        format!("{:.2}M", magnitude as f64 / (1u64 << 20) as f64)
    } else if magnitude < 1 << 40 {
        format!("{:.2}G", magnitude as f64 / (1u64 << 30) as f64)
    } else {
        format!("{:.2}T", magnitude as f64 / (1u64 << 40) as f64)
    };
    if negative {
        s.insert(0, '-');
    }
    s
}
fn stat_row(info: &[u8], databases: i32, requests: &mut i64) -> Vec<u8> {
    let mut keys = 0i64;
    for db in 0..databases {
        let n = long_info(info, format!("db{db}:keys").as_bytes());
        if n != i64::MIN {
            keys = keys.wrapping_add(n);
        }
    }
    let memory = human(long_info(info, b"used_memory"), &keys.to_string());
    let clients = long_info(info, b"connected_clients");
    let blocked = long_info(info, b"blocked_clients");
    let current = long_info(info, b"total_commands_processed");
    let delta = if *requests == 0 {
        0
    } else {
        current.wrapping_sub(*requests)
    };
    *requests = current;
    let requests = format!("{current} (+{delta})");
    let connections = long_info(info, b"total_connections_received");
    let children = long_info(info, b"bgsave_in_progress")
        | (long_info(info, b"aof_rewrite_in_progress") << 1)
        | (long_info(info, b"loading") << 2);
    let child = match children {
        1 => "SAVE",
        2 => "AOF",
        3 => "SAVE+AOF",
        4 => "LOAD",
        _ => "",
    };
    format!(
        "{keys:<11}{memory:<8} {clients:<8}{blocked:<8}{requests:<19} {connections:<12}{child}\n"
    )
    .into_bytes()
}
// redis-cli.c getDatabases intentional assertions, in source evaluation order.
fn databases_assertion(
    reply: &Reply,
    current_resp3: bool,
) -> Option<crate::upstream_assert::Assertion> {
    use crate::upstream_assert::Assertion;
    if matches!(reply, Reply::Error(_)) {
        return None;
    }
    let count_valid =
        match (current_resp3, reply) {
            (false, Reply::Array(values)) => values.len() == 2,
            (true, Reply::Map(pairs)) => pairs.len() == 1,
            _ => return Some(Assertion {
                expression:
                    c"reply->type == (config.current_resp3 ? REDIS_REPLY_MAP : REDIS_REPLY_ARRAY)",
                file: c"redis-cli.c",
                line: 9862,
                function: c"getDatabases",
            }),
        };
    if count_valid {
        None
    } else {
        Some(Assertion {
            expression: c"reply->elements == 2",
            file: c"redis-cli.c",
            line: 9863,
            function: c"getDatabases",
        })
    }
}

fn databases(session: &mut Session, err: &mut impl Write) -> Result<i32> {
    let reply = session.command(&args(&[b"CONFIG", b"GET", b"databases"]))?;
    if let Some(assertion) = databases_assertion(&reply, session.current_resp3) {
        crate::upstream_assert::fail(assertion);
    }
    match reply {
        Reply::Error(e) => {
            err.write_all(
                &[
                    b"CONFIG GET databases fails: ",
                    cstr(&e),
                    b", use default value 16 instead\n",
                ]
                .concat(),
            )?;
            Ok(16)
        }
        Reply::Array(values) => values
            .get(1)
            .and_then(reply_string)
            .map(|n| integer(n) as i32)
            .ok_or_else(|| failure(&[b"Invalid CONFIG GET databases response\n"])),
        Reply::Map(pairs) => pairs
            .first()
            .and_then(|(_, v)| reply_string(v))
            .map(|n| integer(n) as i32)
            .ok_or_else(|| failure(&[b"Invalid CONFIG GET databases response\n"])),
        _ => Err(failure(&[b"Invalid CONFIG GET databases response\n"])),
    }
}
fn stat(
    session: &mut Session,
    config: &Config,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<()> {
    let count = databases(session, err)?;
    let mut requests = 0;
    let mut i = 0u64;
    let interval = configured_interval(config);
    let interval = if interval == 0 { 1_000_000 } else { interval };
    loop {
        let reply = reconnecting(session, config, &args(&[b"INFO"]), out)?;
        if let Reply::Error(e) = reply {
            return Err(failure(&[b"ERROR: ", cstr(&e), b"\n"]));
        }
        let Some(info) = reply_string(&reply) else {
            return Err(failure(&[b"Invalid INFO response\n"]));
        };
        if i.is_multiple_of(20) {
            out.write_all(STAT_HEADER)?;
        }
        i = i.wrapping_add(1);
        out.write_all(&stat_row(info, count, &mut requests))?;
        pause(interval);
    }
}

/// glibc's default TYPE_3 additive generator, degree31/separation3. This is
/// the stream underlying pinned Linux rand(), not a different Rust RNG.
#[derive(Clone, Debug)]
struct Random {
    state: [u32; 31],
    front: usize,
    rear: usize,
}
impl Random {
    fn seeded(seed: u32) -> Self {
        let seed = if seed == 0 { 1 } else { seed };
        let mut state = [0; 31];
        state[0] = seed;
        let mut word = i64::from(seed as i32);
        for slot in state.iter_mut().skip(1) {
            let hi = word / 127773;
            let lo = word % 127773;
            word = 16807 * lo - 2836 * hi;
            if word < 0 {
                word += 2147483647;
            }
            *slot = word as u32;
        }
        let mut r = Self {
            state,
            front: 3,
            rear: 0,
        };
        for _ in 0..310 {
            r.next();
        }
        r
    }
    fn next(&mut self) -> u32 {
        let value = self.state[self.front].wrapping_add(self.state[self.rear]);
        self.state[self.front] = value;
        self.front = (self.front + 1) % 31;
        self.rear = (self.rear + 1) % 31;
        (value >> 1) & 0x7fff_ffff
    }
}
fn c_float_integer(value: f64) -> i64 {
    if !value.is_finite() || !(-((1u64 << 63) as f64)..(1u64 << 63) as f64).contains(&value) {
        i64::MIN
    } else {
        value as i64
    }
}
fn power_law(min: i64, max: i64, alpha: f64, random: u32) -> i64 {
    let max = max.wrapping_add(1);
    let r = f64::from(random) / 2147483647.0;
    let low = (min as f64).powf(alpha + 1.0);
    let p = (((max as f64).powf(alpha + 1.0) - low) * r + low).powf(1.0 / (alpha + 1.0));
    max.wrapping_sub(1)
        .wrapping_sub(c_float_integer(p))
        .wrapping_add(min)
}
fn lru_key(size: i64, rng: &mut Random) -> Vec<u8> {
    format!("lru:{}", power_law(1, size, 6.2, rng.next())).into_bytes()
}
fn lru_row(hits: i64, misses: i64) -> Vec<u8> {
    let total = hits.wrapping_add(misses);
    format!(
        "{total} Gets/sec | Hits: {hits} ({:.2}%) | Misses: {misses} ({:.2}%)\n",
        if total > 0 {
            hits as f64 / total as f64 * 100.0
        } else {
            0.0
        },
        if total > 0 {
            misses as f64 / total as f64 * 100.0
        } else {
            0.0
        }
    )
    .into_bytes()
}
fn lru(session: &mut Session, size: i64, out: &mut impl Write, err: &mut impl Write) -> Result<()> {
    let seed = (now() / 1_000_000) as u32 ^ std::process::id();
    let mut rng = Random::seeded(seed);
    loop {
        let start = now() / 1000;
        let (mut hits, mut misses) = (0i64, 0i64);
        while now() / 1000 - start < 1000 {
            let mut batch = Vec::new();
            for _ in 0..250 {
                let mut value = [0; 5];
                for c in &mut value {
                    *c = b'A' + (rng.next() % u32::from(b'z' - b'A')) as u8;
                }
                let key = lru_key(size, &mut rng);
                crate::resp::write_command(&mut batch, &args(&[b"SET", &key, &value]))?;
            }
            session
                .write_raw(&batch)
                .map_err(|_| failure(&[b"I/O error during LRU test\n"]))?;
            for _ in 0..250 {
                let _reply = session
                    .read()
                    .map_err(|_| failure(&[b"I/O error during LRU test\n"]))?;
            }
            batch.clear();
            for _ in 0..250 {
                let key = lru_key(size, &mut rng);
                crate::resp::write_command(&mut batch, &args(&[b"GET", &key]))?;
            }
            session
                .write_raw(&batch)
                .map_err(|_| failure(&[b"I/O error during LRU test\n"]))?;
            for _ in 0..250 {
                match session
                    .read()
                    .map_err(|_| failure(&[b"I/O error during LRU test\n"]))?
                {
                    Reply::Error(e) => err.write_all(&[cstr(&e), b"\n"].concat())?,
                    Reply::Nil => misses = misses.wrapping_add(1),
                    _ => hits = hits.wrapping_add(1),
                }
            }
        }
        out.write_all(&lru_row(hits, misses))?;
    }
}

static CANCELLED: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_: libc::c_int) {
    CANCELLED.store(true, Ordering::Relaxed);
}
struct StopGuard {
    previous: libc::sighandler_t,
}
impl StopGuard {
    fn new() -> Self {
        CANCELLED.store(false, Ordering::Relaxed);
        // SAFETY: signal handler performs only a lock-free atomic store.
        Self {
            previous: unsafe {
                libc::signal(libc::SIGINT, stop as *const () as libc::sighandler_t)
            },
        }
    }
}
impl Drop for StopGuard {
    fn drop(&mut self) {
        // SAFETY: previous is the SIGINT handler obtained at guard construction.
        unsafe {
            libc::signal(libc::SIGINT, self.previous);
        }
    }
}
fn compute_fast() -> u64 {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let (mut i, mut j) = (0u8, 0u8);
    let mut output = 0u64;
    for _ in 0..1000 {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[usize::from(i)]);
        s.swap(usize::from(i), usize::from(j));
        output += u64::from(s[usize::from(s[usize::from(i)].wrapping_add(s[usize::from(j)]))]);
    }
    output
}
fn intrinsic_final(run_time: i64, runs: i64, max_latency: i64) -> Vec<u8> {
    let avg = run_time as f64 / runs as f64;
    format!("\n{runs} total runs (avg latency: {} microseconds / {} nanoseconds per run).\nWorst run took {}x longer than the average latency.\n",text_float(avg,4),text_float(avg*1000.0,2),text_float(max_latency as f64/avg,0)).into_bytes()
}
fn intrinsic(duration: i32, out: &mut impl Write) -> Result<()> {
    let run_time = i64::from(duration) * 1_000_000;
    let end = now().wrapping_add(run_time);
    let _guard = StopGuard::new();
    let (mut max_latency, mut runs) = (0i64, 0i64);
    loop {
        let start = now();
        std::hint::black_box(compute_fast());
        let current = now();
        let latency = current.wrapping_sub(start);
        runs = runs.wrapping_add(1);
        if latency <= 0 {
            continue;
        }
        if latency > max_latency {
            max_latency = latency;
            writeln!(out, "Max latency so far: {max_latency} microseconds.")?;
        }
        if CANCELLED.load(Ordering::Relaxed) || current > end {
            out.write_all(&intrinsic_final(run_time, runs, max_latency))?;
            out.flush()?;
            return Ok(());
        }
    }
}

fn source_percentile(histogram: &Histogram<u64>, percentile: f64) -> u64 {
    if histogram.is_empty() {
        return 0;
    }
    let requested = if percentile < 100.0 {
        percentile
    } else {
        100.0
    };
    let count = (requested / 100.0 * histogram.len() as f64) + 0.5;
    let target = if count.is_nan() || count < 1.0 {
        1
    } else if count >= histogram.len() as f64 {
        histogram.len()
    } else {
        count as u64
    };
    let mut cumulative = 0;
    for entry in histogram.iter_recorded() {
        cumulative += entry.count_at_value();
        if cumulative >= target {
            let value = entry.value_iterated_to();
            return if percentile == 0.0 {
                histogram.lowest_equivalent(value)
            } else {
                histogram.highest_equivalent(value)
            };
        }
    }
    0
}
struct Recall {
    queries: u64,
    overlap: u64,
    histogram: Histogram<u64>,
}
impl Recall {
    fn new() -> Result<Self> {
        Ok(Self {
            queries: 0,
            overlap: 0,
            histogram: Histogram::new_with_bounds(1, 10001, 2)
                .map_err(|_| failure(&[b"Failed to initialize recall histogram\n"]))?,
        })
    }
    fn add(&mut self, overlap: u64, count: i32) {
        let recall = (overlap as f64 / f64::from(count) * 100.0).min(100.0);
        self.queries += 1;
        self.overlap = self.overlap.wrapping_add(overlap);
        let _ = self.histogram.record((recall * 100.0) as u64 + 1);
    }
    fn average(&self, count: i32) -> f64 {
        self.overlap as f64 / self.queries.wrapping_mul(count as u64) as f64 * 100.0
    }
    fn progress(&self, count: i32, tty: bool) -> Vec<u8> {
        format!(
            "{}Queries: {} | Avg recall: {}%{}",
            if tty { "\x1b[0G\x1b[2K" } else { "" },
            self.queries,
            text_float(self.average(count), 2),
            if tty { "" } else { "\n" }
        )
        .into_bytes()
    }
    fn final_report(&self, count: i32) -> Vec<u8> {
        let mut out=format!("\n\n====================================\n       Recall Test Results\n====================================\n\nTotal queries:   {}\nAverage recall:  {}%\nMean recall:     {}%\nMedian recall:   {}%\nStdDev:          {}%\nMin recall:      {}%\nMax recall:      {}%\n",self.queries,text_float(self.average(count),2),text_float((self.histogram.mean()-1.0)/100.0,2),text_float((source_percentile(&self.histogram,50.0)as f64-1.0)/100.0,2),text_float(self.histogram.stdev()/100.0,2),text_float((self.histogram.min()as f64-1.0)/100.0,2),text_float((self.histogram.max()as f64-1.0)/100.0,2)).into_bytes();
        out.extend_from_slice(
            b"\n--- Recall Thresholds ---\nAt least    % of queries\n--------    ------------\n",
        );
        for target in [0, 50, 60, 70, 80, 85, 90, 95, 99, 100] {
            let target_value = target * 100 + 1;
            let mut percentile = 0.0;
            let mut p = 0.0;
            while p <= 100.0 {
                if source_percentile(&self.histogram, p) >= target_value {
                    percentile = p;
                    break;
                }
                p += 0.1;
            }
            out.extend_from_slice(
                format!("{:6.1}%     {:10.2}%\n", target as f64, 100.0 - percentile).as_bytes(),
            );
        }
        out
    }
}
fn hexadecimal_float(bytes: &[u8]) -> Option<f64> {
    let mut i = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let negative = bytes.first() == Some(&b'-');
    if bytes.get(i) != Some(&b'0') || !matches!(bytes.get(i + 1), Some(b'x' | b'X')) {
        return None;
    }
    i += 2;
    let mut point = false;
    let mut fraction = 0i64;
    let mut digits = 0usize;
    let mut significant = 0i64;
    let mut retained = 0u32;
    let mut mantissa = 0u128;
    let mut sticky = false;
    while let Some(&b) = bytes.get(i) {
        let digit = match b {
            b'0'..=b'9' => u128::from(b - b'0'),
            b'a'..=b'f' => u128::from(b - b'a' + 10),
            b'A'..=b'F' => u128::from(b - b'A' + 10),
            b'.' if !point => {
                point = true;
                i += 1;
                continue;
            }
            _ => break,
        };
        digits += 1;
        if point {
            fraction = fraction.saturating_add(1);
        }
        if significant > 0 || digit != 0 {
            significant = significant.saturating_add(1);
            if retained < 32 {
                mantissa = (mantissa << 4) | digit;
                retained += 1;
            } else if digit != 0 {
                sticky = true;
            }
        }
        i += 1;
    }
    if digits == 0 {
        return None;
    }
    if mantissa == 0 {
        return Some(if negative { -0.0 } else { 0.0 });
    }
    let exponent = if matches!(bytes.get(i), Some(b'p' | b'P')) {
        let text = &bytes[i + 1..];
        let offset = usize::from(matches!(text.first(), Some(b'+' | b'-')));
        if text.get(offset).is_some_and(u8::is_ascii_digit) {
            integer(text)
        } else {
            0
        }
    } else {
        0
    };
    let scale = exponent
        .saturating_sub(fraction.saturating_mul(4))
        .saturating_add(
            significant
                .saturating_sub(i64::from(retained))
                .saturating_mul(4),
        );
    let bits = 128 - mantissa.leading_zeros();
    if sticky && bits > 53 {
        let shift = bits - 53;
        let mask = (1u128 << shift) - 1;
        if mantissa & mask == 1u128 << (shift - 1) {
            mantissa = mantissa.saturating_add(1);
        }
    }
    let value = if scale > 1023 {
        f64::INFINITY
    } else if scale < -1280 {
        0.0
    } else if scale < -1022 {
        (mantissa as f64 * 2f64.powi(-1022)) * 2f64.powi((scale + 1022) as i32)
    } else {
        mantissa as f64 * 2f64.powi(scale as i32)
    };
    Some(if negative { -value } else { value })
}
fn float_value(bytes: &[u8]) -> f64 {
    let bytes = cstr(bytes);
    let start = bytes
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 11 | 12))
        .unwrap_or(bytes.len());
    let bytes = &bytes[start..];
    if let Some(value) = hexadecimal_float(bytes) {
        return value;
    }
    let negative = bytes.first() == Some(&b'-');
    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let special = &bytes[end..];
    if special
        .get(..3)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"inf"))
    {
        return if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    if special
        .get(..3)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"nan"))
    {
        let mut payload = 0u64;
        if special.get(3) == Some(&b'(')
            && let Some(close) = special[4..].iter().position(|b| *b == b')')
        {
            let text = &special[4..4 + close];
            let (base, digits) = if text.starts_with(b"0x") || text.starts_with(b"0X") {
                (16, &text[2..])
            } else if text.starts_with(b"0") {
                (8, text)
            } else {
                (10, text)
            };
            let mut n = 0u64;
            let mut valid = !digits.is_empty();
            for b in digits {
                let digit = match b {
                    b'0'..=b'9' => u64::from(b - b'0'),
                    b'a'..=b'f' => u64::from(b - b'a' + 10),
                    b'A'..=b'F' => u64::from(b - b'A' + 10),
                    _ => {
                        valid = false;
                        break;
                    }
                };
                if digit >= base {
                    valid = false;
                    break;
                }
                n = n.saturating_mul(base).saturating_add(digit);
            }
            if valid {
                payload = n & 0x000f_ffff_ffff_ffff;
            }
        }
        return f64::from_bits(
            0x7ff8_0000_0000_0000 | payload | if negative { 1 << 63 } else { 0 },
        );
    }
    let mut digits = 0;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        digits += 1;
        end += 1;
    }
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            digits += 1;
            end += 1;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let exponent_start = end;
        end += 1;
        if matches!(bytes.get(end), Some(b'+' | b'-')) {
            end += 1;
        }
        let before = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        if before == end {
            end = exponent_start;
        }
    }
    std::str::from_utf8(&bytes[..end])
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0)
}

fn mixed_query(vectors: &[Vec<f64>], dim: usize, rng: &mut Random) -> Vec<u8> {
    let mut query = Vec::with_capacity(dim.saturating_mul(4));
    for component in 0..dim {
        let source = rng.next() as usize % vectors.len();
        query.extend_from_slice(&(vectors[source][component] as f32).to_ne_bytes());
    }
    query
}
fn overlap(approximate: &[Reply], truth: &[Reply]) -> u64 {
    let set: HashSet<&[u8]> = truth
        .iter()
        .map(|reply| reply_string(reply).unwrap_or(b""))
        .collect();
    approximate
        .iter()
        .map(|reply| reply_string(reply).unwrap_or(b""))
        .filter(|item| set.contains(item))
        .count() as u64
}
fn vset_recall(
    session: &mut Session,
    config: &Config,
    options: &ExtraOptions,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<()> {
    let key = cstr(options.vset_recall.as_deref().unwrap_or(b""));
    let mut refresh = now() / 1000;
    let mut stats = Recall::new()?;
    let reply = reconnecting(session, config, &args(&[b"VDIM", key]), out)?;
    let Reply::Integer(dim) = reply else {
        return Err(failure(&[
            b"Error: Cannot get dimension for key ",
            key,
            b"\n",
        ]));
    };
    let dim = dim as u32;
    out.write_all(
        &[
            b"\n# Testing recall for vector set: ",
            key,
            format!(
                " (dimension: {})\n# Mixing {} random element vectors, top {} results, EF={}\n\n",
                dim as i32,
                options.vset_recall_ele,
                options.vset_recall_count,
                options.vset_recall_ef
            )
            .as_bytes(),
        ]
        .concat(),
    )?;
    let _guard = StopGuard::new();
    let mut rng = Random::seeded(1);
    while !CANCELLED.load(Ordering::Relaxed) {
        let reply = reconnecting(
            session,
            config,
            &args(&[
                b"VRANDMEMBER",
                key,
                options.vset_recall_ele.to_string().as_bytes(),
            ]),
            out,
        )?;
        let Reply::Array(members) = reply else {
            return Err(failure(&[b"Error fetching random members\n"]));
        };
        if members.is_empty() {
            return Err(failure(&[b"Error fetching random members\n"]));
        }
        let mut vectors = Vec::new();
        for member in members {
            let Some(member) = reply_string(&member) else {
                continue;
            };
            let reply = reconnecting(session, config, &args(&[b"VEMB", key, member]), out)?;
            if let Reply::Array(components) = reply
                && components.len() == dim as usize
                && components.iter().all(|v| reply_string(v).is_some())
            {
                vectors.push(
                    components
                        .iter()
                        .map(|v| float_value(reply_string(v).unwrap_or(b"")))
                        .collect::<Vec<_>>(),
                );
            }
        }
        if vectors.is_empty() {
            err.write_all(b"No valid vectors retrieved\n")?;
            continue;
        }
        let query = mixed_query(&vectors, dim as usize, &mut rng);
        let reply = reconnecting(
            session,
            config,
            &args(&[
                b"VSIM",
                key,
                b"FP32",
                &query,
                b"COUNT",
                options.vset_recall_count.to_string().as_bytes(),
                b"EF",
                options.vset_recall_ef.to_string().as_bytes(),
            ]),
            out,
        )?;
        let Reply::Array(approximate) = reply else {
            continue;
        };
        let reply = reconnecting(
            session,
            config,
            &args(&[
                b"VSIM",
                key,
                b"FP32",
                &query,
                b"COUNT",
                options.vset_recall_count.to_string().as_bytes(),
                b"TRUTH",
            ]),
            out,
        )?;
        let Reply::Array(truth) = reply else { continue };
        stats.add(overlap(&approximate, &truth), options.vset_recall_count);
        let tty = crate::stdio::stdout().is_terminal() || std::env::var_os("FAKETTY").is_some();
        let current = now() / 1000;
        if current > refresh + 300 || !tty {
            refresh = current;
            out.write_all(&stats.progress(options.vset_recall_count, tty))?;
            out.flush()?;
        }
        let interval = configured_interval(config);
        if interval != 0 {
            pause(interval);
        }
    }
    out.write_all(&stats.final_report(options.vset_recall_count))?;
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn source_get_databases_assertion_shapes_and_precedence() {
        use crate::upstream_assert::Assertion;
        let expected_type = Assertion {
            expression:
                c"reply->type == (config.current_resp3 ? REDIS_REPLY_MAP : REDIS_REPLY_ARRAY)",
            file: c"redis-cli.c",
            line: 9862,
            function: c"getDatabases",
        };
        let expected_count = Assertion {
            expression: c"reply->elements == 2",
            file: c"redis-cli.c",
            line: 9863,
            function: c"getDatabases",
        };
        assert_eq!(
            databases_assertion(&Reply::Integer(1), false),
            Some(expected_type)
        );
        assert_eq!(
            databases_assertion(&Reply::Map(vec![]), false),
            Some(expected_type)
        );
        assert_eq!(
            databases_assertion(&Reply::Array(vec![]), true),
            Some(expected_type)
        );
        for count in [0, 1, 3] {
            assert_eq!(
                databases_assertion(&Reply::Array(vec![Reply::Nil; count]), false),
                Some(expected_count)
            );
        }
        for count in [0, 2] {
            assert_eq!(
                databases_assertion(&Reply::Map(vec![(Reply::Nil, Reply::Nil); count]), true),
                Some(expected_count)
            );
        }
        assert_eq!(
            databases_assertion(&Reply::Array(vec![Reply::Nil; 2]), false),
            None
        );
        assert_eq!(
            databases_assertion(&Reply::Map(vec![(Reply::Nil, Reply::Nil)]), true),
            None
        );
        for resp3 in [false, true] {
            assert_eq!(
                databases_assertion(&Reply::Error(b"ERR".to_vec()), resp3),
                None
            );
        }
    }
    #[test]
    fn upstream_reconnect_tls_error_string_is_fatal_only_when_supplied() {
        let configured = std::io::Error::other("TLS: Server identity does not match");
        assert_eq!(
            super::tls_reconnect_error(&configured).as_deref(),
            Some("Server identity does not match")
        );
        assert_eq!(
            super::tls_reconnect_error(&std::io::Error::other(
                "SSL_connect failed: handshake failure"
            )),
            None
        );
        assert_eq!(
            super::tls_reconnect_error(&std::io::Error::from(
                std::io::ErrorKind::ConnectionRefused
            )),
            None
        );
    }

    use super::*;
    #[test]
    fn native_output_passes_through_without_pending_buffer_or_drop_flush() {
        #[derive(Default)]
        struct Sink {
            bytes: Vec<u8>,
            flushes: usize,
        }
        impl Write for Sink {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.bytes.extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                self.flushes += 1;
                Ok(())
            }
        }
        let mut sink = Sink::default();
        {
            let mut out = COutput::native(&mut sink);
            out.write_all(b"before newline").unwrap();
            assert!(out.pending.is_empty());
            assert_eq!(out.writer.bytes, b"before newline");
            assert_eq!(out.writer.flushes, 0);
            out.flush().unwrap();
            assert_eq!(out.writer.flushes, 1);
        }
        assert_eq!(sink.flushes, 1);
        assert_eq!(sink.bytes, b"before newline");
    }

    #[test]
    fn redirected_output_waits_for_full_buffer_or_explicit_flush() {
        // Minimal --stat + SIGINT regression: source pipe stdio retains rows;
        // a default signal never flushes those bytes. Newline alone is not a
        // flush boundary when stdout is redirected, including FAKETTY.
        let mut writer = Vec::new();
        let mut out = COutput::new(&mut writer, false, 4);
        out.write_all(b"a\n").unwrap();
        assert!(out.writer.is_empty());
        out.write_all(b"bc").unwrap();
        assert!(out.writer.is_empty());
        out.write_all(b"z").unwrap();
        assert_eq!(out.writer, b"a\nbc");
        out.flush().unwrap();
        assert_eq!(out.writer, b"a\nbcz");
    }
    #[test]
    fn ignored_stdio_write_failure_does_not_change_mode_exit() {
        // With inherited SIGPIPE ignored, C printf/fflush failures are ignored
        // by these modes. They must not become an I/O diagnostic or exit1.
        struct Reject;
        impl Write for Reject {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }
        let mut writer = Reject;
        let mut out = COutput::new(&mut writer, false, 4);
        out.write_all(b"x").unwrap();
        assert!(out.flush().is_ok());
    }
    #[test]
    fn flags_defaults_and_independent_tunings() {
        let mut o = ExtraOptions::default();
        assert!(!o.enabled());
        assert!(!o.requires_connection());
        assert_eq!(
            (o.vset_recall_ele, o.vset_recall_count, o.vset_recall_ef),
            (1, 100, 500)
        );
        let a = args(&[
            b"--mono",
            b"--vset-recall-ele",
            b"0",
            b"--intrinsic-latency",
            b"2x",
        ]);
        assert_eq!(parse_option(&mut o, &a, 0), Ok(Some(1)));
        assert!(!o.enabled());
        assert_eq!(parse_option(&mut o, &a, 1), Ok(Some(3)));
        assert_eq!(o.vset_recall_ele, 1);
        assert_eq!(parse_option(&mut o, &a, 3), Ok(Some(5)));
        assert_eq!(o.intrinsic_latency, Some(2));
        assert!(o.enabled());
        assert!(!o.requires_connection());
    }
    #[test]
    fn glibc_default_random_vector() {
        let mut r = Random::seeded(1);
        assert_eq!(
            (0..10).map(|_| r.next()).collect::<Vec<_>>(),
            [
                1804289383, 846930886, 1681692777, 1714636915, 1957747793, 424238335, 719885386,
                1649760492, 596516649, 1189641421
            ]
        );
    }
    #[test]
    fn lru_endpoints_and_counts() {
        assert_eq!(power_law(1, 100, 6.2, 0), 100);
        assert_eq!(power_law(1, 100, 6.2, 2147483647), 0);
        assert_eq!(
            lru_row(3, 1),
            b"4 Gets/sec | Hits: 3 (75.00%) | Misses: 1 (25.00%)\n"
        );
        assert_eq!(
            lru_row(0, 0),
            b"0 Gets/sec | Hits: 0 (0.00%) | Misses: 0 (0.00%)\n"
        );
    }
    #[test]
    fn distribution_thresholds_palettes_and_reset() {
        let mut d = Dist::default();
        d.add(10);
        d.add(11);
        d.add(60_000_001);
        assert_eq!(d.counts[0], 1);
        assert_eq!(d.counts[1], 1);
        assert_eq!(d.counts[30], 1);
        let bytes = d.render(true);
        assert!(bytes.starts_with(b"\x1b[38;5;0m\x1b[48;5;237m."));
        assert!(bytes.ends_with(b"\x1b[48;5;237m?\x1b[0m\n"));
        assert_eq!(d.total, 0);
        assert!(d.counts.iter().all(|n| *n == 0));
        assert!(
            dist_legend(false)
                .windows(b"\x1b[48;5;196m ".len())
                .any(|w| w == b"\x1b[48;5;196m ")
        );
    }
    #[test]
    fn stat_fields_and_counter_delta() {
        let info=b"used_memory:1024\r\nconnected_clients:2\r\nblocked_clients:0\r\ntotal_commands_processed:20\r\ntotal_connections_received:3\r\nbgsave_in_progress:1\r\naof_rewrite_in_progress:0\r\nloading:0\r\ndb0:keys=4,expires=0\r\ndb1:keys=2,expires=0\r\n";
        let mut r = 0;
        let row = stat_row(info, 2, &mut r);
        assert_eq!(
            row,
            b"6          1.00K    2       0       20 (+0)             3           SAVE\n"
        );
        assert_eq!(r, 20);
        let row = stat_row(info, 2, &mut r);
        assert!(row.windows(7).any(|w| w == b"20 (+0)"));
        assert_eq!(long_info(info, b"missing"), i64::MIN);
    }
    #[test]
    fn stat_extreme_memory_retains_previous_buffer_contents() {
        for (memory, prefix) in [
            (
                b"1125899906842624".as_slice(),
                b"123        123      ".as_slice(),
            ),
            (b"-1125899906842624", b"123        -23      "),
        ] {
            let info = [b"used_memory:".as_slice(), memory, b"\r\ndb0:keys=123\r\n"].concat();
            assert!(stat_row(&info, 1, &mut 0).starts_with(prefix));
        }
    }
    #[test]
    fn empty_info_retains_pinned_missing_memory_rendering() {
        // Minimal controlled INFO-empty differential. LONG_MIN negation in
        // pinned x86 C leaves it negative, producing the observed double '-'.
        assert_eq!(stat_row(b"",2,&mut 0),b"0          --9223372036854775808B -9223372036854775808-9223372036854775808-9223372036854775808 (+0) -9223372036854775808\n");
    }
    #[test]
    fn vector_components_accept_c_hexadecimal_float_prefix() {
        assert_eq!(float_value(b"0x1.8p1tail"), 3.0);
        assert_eq!(float_value(b" -0X1.8p-1tail"), -0.75);
        assert_eq!(float_value(b"0x10suffix"), 16.0);
        assert_eq!(float_value(b"0x1p 2"), 1.0);
        assert_eq!(
            (float_value(b"nan(0x123456789abc)") as f32).to_bits(),
            0x7fc091a2
        );
        assert_eq!((float_value(b"0x1p-149") as f32).to_bits(), 1);
        assert_eq!(float_value(b"-0x0p99999").to_bits(), (-0.0f64).to_bits());
    }
    #[test]
    fn recall_non_string_results_use_sds_null_empty_string_behavior() {
        // sdsnew(NULL) is an empty string, not a skipped result. Both truth
        // and approximate lists use this conversion in pinned vsetRecallMode.
        assert_eq!(
            overlap(&[Reply::Integer(1), Reply::Bulk(Vec::new())], &[Reply::Nil]),
            2
        );
    }
    #[test]
    fn mixed_fp32_query_and_c_string_overlap() {
        let v = vec![vec![1.0, 2.0, 3.0], vec![10.0, 20.0, 30.0]];
        let q = mixed_query(&v, 3, &mut Random::seeded(1));
        assert_eq!(
            q,
            [10f32.to_ne_bytes(), 2f32.to_ne_bytes(), 30f32.to_ne_bytes()].concat()
        );
        assert_eq!(
            overlap(
                &[Reply::Bulk(b"a\0tail".to_vec()), Reply::Bulk(b"a".to_vec())],
                &[Reply::Bulk(b"a".to_vec())]
            ),
            2
        );
    }
    #[test]
    fn source_compute_and_power_law_seeded_vectors() {
        // Exact vectors obtained from pinned compute_something_fast and
        // powerLawRand in an isolated source oracle, with srand(1).
        assert_eq!(compute_fast(), 125875);
        let mut r = Random::seeded(1);
        assert_eq!(
            (0..20)
                .map(|_| power_law(1, 100, 6.2, r.next()))
                .collect::<Vec<_>>(),
            [
                3, 13, 4, 4, 2, 21, 15, 4, 17, 8, 10, 7, 14, 9, 1, 2, 7, 5, 25, 7
            ]
        );
    }
    #[test]
    fn intrinsic_formatter_uses_configured_duration() {
        assert_eq!(intrinsic_final(1000000,1000,10000),b"\n1000 total runs (avg latency: 1000.0000 microseconds / 1000000.00 nanoseconds per run).\nWorst run took 10x longer than the average latency.\n");
        assert!(
            intrinsic_final(0, 1, 1)
                .ends_with(b"Worst run took infx longer than the average latency.\n")
        );
    }
    #[test]
    fn complete_recall_report_matches_source_oracle() {
        let mut r = Recall::new().unwrap();
        r.add(3, 4);
        r.add(4, 4);
        assert_eq!(r.final_report(4),b"\n\n====================================\n       Recall Test Results\n====================================\n\nTotal queries:   2\nAverage recall:  87.50%\nMean recall:     87.59%\nMedian recall:   75.18%\nStdDev:          12.56%\nMin recall:      74.87%\nMax recall:      100.46%\n\n--- Recall Thresholds ---\nAt least    % of queries\n--------    ------------\n   0.0%         100.00%\n  50.0%         100.00%\n  60.0%         100.00%\n  70.0%         100.00%\n  80.0%          25.00%\n  85.0%          25.00%\n  90.0%          25.00%\n  95.0%          25.00%\n  99.0%          25.00%\n 100.0%          25.00%\n");
    }
    #[test]
    fn recall_thresholds_use_source_hdr_count_rounding() {
        // Controlled reference fixture: overlaps3/4 and4/4. Source HDR rounds
        // target count to nearest, not Rust hdrhistogram's ceiling rule.
        let mut recall = Recall::new().unwrap();
        recall.add(3, 4);
        recall.add(4, 4);
        assert!(
            recall
                .final_report(4)
                .windows(b"  80.0%          25.00%\n".len())
                .any(|w| w == b"  80.0%          25.00%\n")
        );
    }
    #[test]
    fn recall_accumulation_and_threshold_labels() {
        let mut r = Recall::new().unwrap();
        r.add(3, 4);
        r.add(4, 4);
        assert_eq!(r.progress(4, false), b"Queries: 2 | Avg recall: 87.50%\n");
        let report = r.final_report(4);
        assert!(report.starts_with(
            b"\n\n====================================\n       Recall Test Results\n"
        ));
        assert!(
            report
                .windows(b"Total queries:   2\nAverage recall:  87.50%\n".len())
                .any(|w| w == b"Total queries:   2\nAverage recall:  87.50%\n")
        );
    }
}
