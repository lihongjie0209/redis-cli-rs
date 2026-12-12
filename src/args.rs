//! Argument parsing for the pinned, non-TLS upstream Redis CLI.
use std::ffi::OsString;

#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub port: i32,
    pub socket: Option<String>,
    pub user: Option<Vec<u8>>,
    pub auth: Option<Vec<u8>>,
    pub db: i64,
    pub resp3: bool,
    pub output: Option<String>,
    pub delimiter: Vec<u8>,
    pub bulk_delimiter: Vec<u8>,
    pub stdin_last: bool,
    pub stdin_tag: Option<Vec<u8>>,
    pub quoted_input: bool,
    pub repeat: i64,
    /// Repeat interval in seconds. Upstream truncates to integer microseconds.
    pub interval: f64,
    pub extra: crate::extra_diagnostics::ExtraOptions,
    pub analysis: crate::key_analysis::AnalysisOptions,
    pub cluster: bool,
    pub cluster_manager: crate::cluster::ClusterOptions,
    pub exit_on_error: bool,
    pub no_auth_warning: bool,
    pub command: Vec<Vec<u8>>,
    pub tls: crate::tls::TlsOptions,
    pub connect_timeout: f64,
    pub ipv4: bool,
    pub ipv6: bool,
    pub client_name: Option<Vec<u8>>,
    pub show_pushes: Option<bool>,
    pub verbose: bool,
    pub askpass: bool,
    pub eval: Option<Vec<u8>>,
    pub ldb: bool,
    pub ldb_sync: bool,
    pub latency: bool,
    pub latency_history: bool,
    pub latency_percentiles: Vec<(Vec<u8>, f64)>,
    pub scan: bool,
    pub pattern: Option<Vec<u8>>,
    pub count: i32,
    pub pipe: bool,
    pub pipe_timeout: i32,
    pub rdb: Option<Vec<u8>>,
    pub functions_rdb: bool,
    pub replica: bool,
    pub test_hint: Option<Vec<u8>>,
    pub test_hint_file: Option<Vec<u8>>,
    /// Authoritative connection bytes; String fields are display conveniences.
    pub host_bytes: Vec<u8>,
    pub socket_bytes: Option<Vec<u8>>,
    /// Explicit -2 and -3 are kept separately from JSON's implied RESP3.
    pub resp2: bool,
    pub resp3_explicit: bool,
    /// Emit to stderr before connecting, never for REDISCLI_AUTH alone.
    pub warnings: Vec<u8>,
}

#[derive(Debug, Clone)]
pub enum Action {
    Run(Box<Config>),
    Help,
    Version,
    HelpWithWarnings(Vec<u8>),
    VersionWithWarnings(Vec<u8>),
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            host_bytes: b"127.0.0.1".to_vec(),
            port: 6379,
            socket: None,
            socket_bytes: None,
            user: None,
            auth: None,
            db: 0,
            resp3: false,
            output: None,
            delimiter: b"\n".to_vec(),
            bulk_delimiter: b"\n".to_vec(),
            stdin_last: false,
            stdin_tag: None,
            quoted_input: false,
            repeat: 1,
            interval: 0.0,
            extra: crate::extra_diagnostics::ExtraOptions::default(),
            analysis: crate::key_analysis::AnalysisOptions::default(),
            cluster: false,
            cluster_manager: crate::cluster::ClusterOptions::default(),
            exit_on_error: false,
            no_auth_warning: false,
            command: Vec::new(),
            tls: crate::tls::TlsOptions::default(),
            connect_timeout: 0.0,
            ipv4: false,
            ipv6: false,
            client_name: None,
            show_pushes: None,
            verbose: false,
            askpass: false,
            eval: None,
            ldb: false,
            ldb_sync: false,
            latency: false,
            latency_history: false,
            latency_percentiles: Vec::new(),
            scan: false,
            pattern: None,
            count: 10,
            pipe: false,
            pipe_timeout: 30,
            rdb: None,
            functions_rdb: false,
            replica: false,
            test_hint: None,
            test_hint_file: None,
            resp2: false,
            resp3_explicit: false,
            warnings: Vec::new(),
        }
    }
}

#[cfg(unix)]
fn bytes(s: OsString) -> Vec<u8> {
    use std::os::unix::ffi::OsStringExt;
    s.into_vec()
}
#[cfg(not(unix))]
fn bytes(s: OsString) -> Vec<u8> {
    s.to_string_lossy().as_bytes().to_vec()
}

const AUTH_WARNING: &[u8] = b"Warning: Using a password with '-a' or '-u' option on the command line interface may not be safe.\n";

/// Parse argv excluding the executable. Errors are complete stderr bytes.
/// Command arguments remain quoted until the caller prepares the command,
/// preserving upstream connection-before-quoted-input-error ordering.
pub fn parse(args: Vec<OsString>) -> Result<Action, Vec<u8>> {
    parse_with_auth(args, std::env::var_os("REDISCLI_AUTH").map(bytes))
}

pub fn parse_cli(
    args: Vec<OsString>,
    mut diagnostic: impl FnMut(&[u8]),
) -> Result<Action, Vec<u8>> {
    let program = std::env::args_os()
        .next()
        .map(bytes)
        .unwrap_or_else(|| b"redis-cli".to_vec());
    parse_dispatch(
        args,
        std::env::var_os("REDISCLI_AUTH").map(bytes),
        &program,
        true,
        &mut diagnostic,
    )
}
fn parse_with_auth(args: Vec<OsString>, env_auth: Option<Vec<u8>>) -> Result<Action, Vec<u8>> {
    parse_dispatch(args, env_auth, b"redis-cli", false, &mut |_| {})
}
fn parse_dispatch(
    args: Vec<OsString>,
    env_auth: Option<Vec<u8>>,
    program: &[u8],
    emitted: bool,
    diagnostic: &mut dyn FnMut(&[u8]),
) -> Result<Action, Vec<u8>> {
    let mut earlier = Vec::new();
    let result = parse_body(args, env_auth, program, &mut |warning| {
        earlier.extend_from_slice(warning);
        if emitted {
            diagnostic(warning);
        }
    });
    match result {
        Err(mut error) => {
            if emitted && !earlier.is_empty() && error.starts_with(&earlier) {
                error.drain(..earlier.len());
            } else if !emitted && !earlier.is_empty() && !error.starts_with(&earlier) {
                earlier.extend(error);
                return Err(earlier);
            }
            Err(error)
        }
        Ok(Action::Run(mut config)) => {
            if emitted && config.warnings.starts_with(&earlier) {
                config.warnings.drain(..earlier.len());
            }
            Ok(Action::Run(config))
        }
        Ok(Action::HelpWithWarnings(mut warnings)) => {
            if emitted && warnings.starts_with(&earlier) {
                warnings.drain(..earlier.len());
            }
            Ok(if warnings.is_empty() {
                Action::Help
            } else {
                Action::HelpWithWarnings(warnings)
            })
        }
        Ok(Action::VersionWithWarnings(mut warnings)) => {
            if emitted && warnings.starts_with(&earlier) {
                warnings.drain(..earlier.len());
            }
            Ok(if warnings.is_empty() {
                Action::Version
            } else {
                Action::VersionWithWarnings(warnings)
            })
        }
        other => other,
    }
}
fn parse_body(
    args: Vec<OsString>,
    env_auth: Option<Vec<u8>>,
    program: &[u8],
    diagnostic: &mut dyn FnMut(&[u8]),
) -> Result<Action, Vec<u8>> {
    let args: Vec<Vec<u8>> = args.into_iter().map(bytes).collect();
    let mut c = Config::default();
    let mut i = 0;
    let mut ordinary_rdb = false;
    while i < args.len() {
        let arg = args[i].as_slice();
        let value = args.get(i + 1);
        if let Some(next) = crate::extra_diagnostics::parse_option(&mut c.extra, &args, i)? {
            i = next;
            continue;
        }
        if let Some(next) = crate::tls::parse_option(&mut c.tls, &args, i)? {
            i = next;
            continue;
        }
        if let Some(next) = crate::key_analysis::parse_option(&mut c.analysis, &args, i)? {
            i = next;
            continue;
        }
        if let Some(next) =
            crate::cluster::parse_option(&mut c.cluster_manager, &args, i).map_err(|error| {
                if cfg!(feature = "tls") && error == include_bytes!("../data/help.txt") {
                    include_bytes!("../data/help-tls.txt").to_vec()
                } else {
                    error
                }
            })?
        {
            if arg == b"--cluster" {
                if c.stdin_last {
                    let input = crate::input::read_stdin_argument().map_err(|error| {
                        format!(
                            "Reading from standard input: {}\n",
                            crate::session::error_text(&error)
                        )
                        .into_bytes()
                    })?;
                    c.cluster_manager.args.push(input);
                } else if let Some(tag) = &c.stdin_tag {
                    let input = crate::input::read_stdin_argument().map_err(|error| {
                        format!(
                            "Reading from standard input: {}\n",
                            crate::session::error_text(&error)
                        )
                        .into_bytes()
                    })?;
                    let Some(target) = c.cluster_manager.args.iter_mut().find(|argument| {
                        crate::input::c_string(argument) == crate::input::c_string(tag)
                    }) else {
                        return Err(b"Using -X option but stdin tag not match.\n".to_vec());
                    };
                    *target = input;
                }
            }
            i = next;
            continue;
        }
        if c.cluster_manager.enabled() && !arg.starts_with(b"-") {
            if c.cluster_manager.args.is_empty() {
                while i < args.len() && !args[i].starts_with(b"-") {
                    c.cluster_manager.args.push(args[i].clone());
                    i += 1;
                }
            } else {
                i += 1;
            }
            continue;
        }
        match arg {
            b"--help" => {
                return Ok(if c.warnings.is_empty() {
                    Action::Help
                } else {
                    Action::HelpWithWarnings(c.warnings)
                });
            }
            b"-h" if value.is_none() => {
                return Ok(if c.warnings.is_empty() {
                    Action::Help
                } else {
                    Action::HelpWithWarnings(c.warnings)
                });
            }
            b"-v" | b"--version" => {
                return Ok(if c.warnings.is_empty() {
                    Action::Version
                } else {
                    Action::VersionWithWarnings(c.warnings)
                });
            }
            b"-x" => c.stdin_last = true,
            b"--latency" => c.latency = true,
            b"--latency-history" => {
                c.latency = true;
                c.latency_history = true;
            }
            b"--latency-percentiles" if value.is_some() => {
                c.latency = true;
                i += 1;
                let list = crate::input::c_string(&args[i]);
                if list.is_empty() {
                    return Err(b"Invalid --latency-percentiles list.\n".to_vec());
                }
                c.latency_percentiles.clear();
                for token in list.split(|byte| *byte == b',') {
                    let (number, consumed) = c_double(token);
                    if consumed == 0
                        || consumed != token.len()
                        || number.is_nan()
                        || !(0.0..=100.0).contains(&number)
                    {
                        return Err([
                            b"Invalid percentile '".as_slice(),
                            token,
                            b"' in --latency-percentiles (must be a number between 0 and 100).\n",
                        ]
                        .concat());
                    }
                    c.latency_percentiles.push((token.to_vec(), number));
                }
            }
            b"--scan" => c.scan = true,
            b"--pipe" => c.pipe = true,
            b"--slave" | b"--replica" => c.replica = true,
            b"--askpass" => c.askpass = true,
            b"--verbose" => c.verbose = true,
            b"-4" => c.ipv4 = true,
            b"-6" => c.ipv6 = true,
            b"--ldb" | b"--ldb-sync-mode" => {
                c.ldb = true;
                c.ldb_sync = arg == b"--ldb-sync-mode";
                c.output = Some("raw".into());
            }
            b"-t" | b"--name" | b"--show-pushes" | b"--eval" | b"--pattern"
            | b"--quoted-pattern" | b"--count" | b"--pipe-timeout" | b"--rdb"
            | b"--functions-rdb" | b"--test_hint" | b"--test_hint_file"
                if value.is_some() =>
            {
                i += 1;
                let v = &args[i];
                match arg {
                    b"-t" => {
                        let (seconds, consumed) = c_double(v);
                        if consumed != crate::input::c_string(v).len()
                            || seconds.is_nan()
                            || seconds < 0.0
                        {
                            return Err(b"Invalid connection timeout for -t.\n".to_vec());
                        }
                        c.connect_timeout = seconds;
                    }
                    b"--name" => c.client_name = Some(v.clone()),
                    b"--show-pushes" => match v.first().map(u8::to_ascii_lowercase) {
                        Some(b'n') => c.show_pushes = Some(false),
                        Some(b'y') => c.show_pushes = Some(true),
                        _ => {
                            let warning = [
                                b"Unknown --show-pushes value '".as_slice(),
                                v,
                                b"' (valid: '[y]es', '[n]o')\n",
                            ]
                            .concat();
                            diagnostic(&warning);
                            c.warnings.extend(warning);
                        }
                    },
                    b"--eval" => c.eval = Some(v.clone()),
                    b"--pattern" => c.pattern = Some(v.clone()),
                    b"--quoted-pattern" => {
                        let mut parsed = crate::input::split_args(v).map_err(|_| {
                            b"Invalid quoted string specified for --quoted-pattern.\n".to_vec()
                        })?;
                        if parsed.len() != 1 {
                            return Err(
                                b"Invalid quoted string specified for --quoted-pattern.\n".to_vec()
                            );
                        }
                        c.pattern = Some(parsed.remove(0));
                    }
                    b"--count" => c.count = integer(v) as i32,
                    b"--pipe-timeout" => c.pipe_timeout = integer(v) as i32,
                    b"--rdb" => {
                        ordinary_rdb = true;
                        c.rdb = Some(v.clone());
                    }
                    b"--functions-rdb" => {
                        c.functions_rdb = true;
                        c.rdb = Some(v.clone());
                    }
                    b"--test_hint" => c.test_hint = Some(v.clone()),
                    b"--test_hint_file" => c.test_hint_file = Some(v.clone()),
                    _ => unreachable!(),
                }
            }
            b"--raw" => c.output = Some("raw".into()),
            b"--no-raw" => c.output = Some("standard".into()),
            b"--csv" => c.output = Some("csv".into()),
            b"--json" | b"--quoted-json" => {
                c.output = Some(String::from_utf8_lossy(&arg[2..]).into_owned());
                c.resp3 = true;
            }
            b"--quoted-input" => c.quoted_input = true,
            b"--no-auth-warning" => c.no_auth_warning = true,
            b"-2" => c.resp2 = true,
            b"-3" => {
                c.resp3 = true;
                c.resp3_explicit = true;
            }
            b"-c" => c.cluster = true,
            b"-e" => c.exit_on_error = true,
            b"-h" | b"-p" | b"-s" | b"-r" | b"-i" | b"-n" | b"-a" | b"--pass" | b"--user"
            | b"-u" | b"-X" | b"-d" | b"-D"
                if value.is_some() =>
            {
                i += 1;
                let v = &args[i];
                match arg {
                    b"-h" => {
                        c.host_bytes = v.clone();
                        c.host = String::from_utf8_lossy(v).into_owned();
                    }
                    b"-p" => c.port = port(v)?,
                    b"-s" => {
                        c.socket_bytes = Some(v.clone());
                        c.socket = Some(String::from_utf8_lossy(v).into_owned());
                    }
                    b"-r" => c.repeat = integer(v),
                    b"-i" => c.interval = float_prefix(v),
                    b"-n" => c.db = i64::from(integer(v) as i32),
                    b"-a" | b"--pass" => c.auth = Some(v.clone()),
                    b"--user" => c.user = Some(v.clone()),
                    b"-u" => {
                        uri(v, &mut c)?;
                        // parseRedisUri uses atoi, but parseOptions validates
                        // immediately, before subsequent flags or --help.
                        if !(0..=65535).contains(&c.port) {
                            return Err(b"Invalid server port.\n".to_vec());
                        }
                    }
                    b"-X" => c.stdin_tag = Some(v.clone()),
                    b"-d" => c.delimiter = v.clone(),
                    b"-D" => c.bulk_delimiter = v.clone(),
                    _ => unreachable!(),
                }
            }
            _ if arg.starts_with(b"-") => {
                let mut err = b"Unrecognized option or bad number of args for: '".to_vec();
                err.extend_from_slice(arg);
                err.extend_from_slice(b"'\n");
                return Err(err);
            }
            _ => {
                c.command = args[i..].to_vec();
                break;
            }
        }
        i += 1;
    }
    if c.socket.is_some() && c.cluster {
        return Err(b"Options -c and -s are mutually exclusive.\n".to_vec());
    }
    if c.resp2 && c.resp3_explicit {
        return Err(b"Options -2 and -3 are mutually exclusive.\n".to_vec());
    }
    if c.ldb && c.eval.is_none() {
        // The executable spelling is substituted by main for this diagnostic.
        return Err([
            b"Options --ldb and --ldb-sync-mode require --eval.\nTry ".as_slice(),
            crate::input::c_string(program),
            b" --help for more information.\n",
        ]
        .concat());
    }
    if !c.no_auth_warning && c.auth.is_some() {
        c.warnings.extend_from_slice(AUTH_WARNING);
    }
    if ordinary_rdb && c.functions_rdb {
        c.warnings
            .extend_from_slice(b"Option --functions-rdb and --rdb are mutually exclusive.\n");
        return Err(c.warnings);
    }
    if c.stdin_last && c.stdin_tag.is_some() {
        c.warnings
            .extend_from_slice(b"Options -x and -X are mutually exclusive.\n");
        return Err(c.warnings);
    }
    if c.ipv4 && c.ipv6 {
        c.warnings
            .extend_from_slice(b"Options -4 and -6 are mutually exclusive.\n");
        return Err(c.warnings);
    }
    match c.tls.validate() {
        Ok(warnings) => c.warnings.extend(warnings),
        Err(error) => {
            c.warnings.extend(error);
            return Err(c.warnings);
        }
    }
    if std::env::var_os("REDISCLI_CLUSTER_YES").is_some_and(|value| value == "1") {
        c.cluster_manager.yes = true;
    }
    if c.auth.is_none() {
        c.auth = env_auth;
    }
    if c.resp2 {
        c.resp3 = false;
    }
    Ok(Action::Run(Box::new(c)))
}

// strtoll(..., NULL, 10): whitespace, sign, decimal prefix, saturation.
fn integer(v: &[u8]) -> i64 {
    let mut i = 0;
    while i < v.len() && matches!(v[i], b' ' | b'\t' | b'\n' | b'\r' | 11 | 12) {
        i += 1;
    }
    let negative = v.get(i) == Some(&b'-');
    if negative || v.get(i) == Some(&b'+') {
        i += 1;
    }
    let mut n = 0_u64;
    let cap = i64::MAX as u64 + u64::from(negative);
    while let Some(c @ b'0'..=b'9') = v.get(i) {
        n = n
            .saturating_mul(10)
            .saturating_add(u64::from(c - b'0'))
            .min(cap);
        i += 1;
    }
    if negative {
        (n as i128).neg() as i64
    } else {
        n as i64
    }
}

/// Pinned libc atoi: decimal prefix via signed-long conversion, then int cast.
/// Values outside C int range model the pinned libc conversion, not portable C.
pub fn atoi(v: &[u8]) -> i32 {
    integer(crate::input::c_string(v)) as i32
}

fn port(v: &[u8]) -> Result<i32, Vec<u8>> {
    let value = atoi(v);
    if (0..=65535).contains(&value) {
        Ok(value)
    } else {
        Err(b"Invalid server port.\n".to_vec())
    }
}

fn c_double(v: &[u8]) -> (f64, usize) {
    let value = crate::input::c_string(v);
    let mut terminated = value.to_vec();
    terminated.push(0);
    let mut end = std::ptr::null_mut();
    // SAFETY: terminated is NUL terminated, and end is a writable pointer variable.
    let number = unsafe { libc::strtod(terminated.as_ptr().cast(), &mut end) };
    (
        number,
        (end as usize).saturating_sub(terminated.as_ptr() as usize),
    )
}

fn float_prefix(v: &[u8]) -> f64 {
    c_double(v).0
}

fn percent(v: &[u8]) -> Result<Vec<u8>, Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < v.len() {
        if v[i] == b'%' {
            if i + 1 >= v.len() {
                return Err(b"Incomplete URI encoding\n".to_vec());
            }
            let h = v.get(i + 1).and_then(|c| (*c as char).to_digit(16));
            let l = v.get(i + 2).and_then(|c| (*c as char).to_digit(16));
            match (h, l) {
                (Some(h), Some(l)) => out.push((h * 16 + l) as u8),
                _ => return Err(b"Illegal character in URI encoding\n".to_vec()),
            }
            i += 3;
        } else {
            out.push(v[i]);
            i += 1;
        }
    }
    Ok(out)
}

fn uri(v: &[u8], c: &mut Config) -> Result<(), Vec<u8>> {
    let tls = v
        .get(..9)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"rediss://"));
    if tls && !cfg!(feature = "tls") {
        return Err(
            b"rediss:// is only supported when redis-cli is compiled with OpenSSL\n".to_vec(),
        );
    }
    if !tls
        && !v
            .get(..8)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"redis://"))
    {
        return Err(b"Invalid URI scheme\n".to_vec());
    }
    if tls {
        c.tls.enabled = true;
    }
    let mut rest = &v[if tls { 9 } else { 8 }..];
    if let Some(at) = rest.iter().position(|&c| c == b'@') {
        let mut auth = &rest[..at];
        if let Some(colon) = auth.iter().position(|&c| c == b':') {
            c.user = if colon == 0 {
                None
            } else {
                Some(percent(&auth[..colon])?)
            };
            auth = &auth[colon + 1..];
        }
        c.auth = if auth.is_empty() {
            None
        } else {
            Some(percent(auth)?)
        };
        rest = &rest[at + 1..];
    }
    if rest.is_empty() {
        return Ok(());
    }
    let path = rest.iter().position(|&c| c == b'/');
    if rest[0] != b'/' {
        let mut host = &rest[..path.unwrap_or(rest.len())];
        if rest[0] == b'[' {
            host = &host[1..];
            if let Some(close) = rest.iter().position(|&c| c == b']') {
                if rest.get(close + 1) == Some(&b':') {
                    c.port = atoi(&rest[close + 2..]);
                }
                host = &rest[1..close];
            }
        } else if let Some(colon) = rest.iter().position(|&c| c == b':') {
            c.port = atoi(&rest[colon + 1..]);
            host = &rest[..colon];
        }
        c.host_bytes = host.to_vec();
        c.host = String::from_utf8_lossy(host).into_owned();
    }
    if let Some(path) = path
        && path + 1 < rest.len()
    {
        c.db = i64::from(integer(&rest[path + 1..]) as i32);
    }
    Ok(())
}

use std::ops::Neg;

#[cfg(test)]
mod tests {
    use super::*;
    fn run(argv: &[&str]) -> Config {
        match parse_with_auth(argv.iter().map(OsString::from).collect(), None).unwrap() {
            Action::Run(c) => *c,
            _ => panic!("expected Run"),
        }
    }
    #[test]
    fn shared_atoi_uses_c_prefix_and_int_width() {
        for (input, expected) in [
            (&b" \t\r\n\x0b\x0c-42tail"[..], -42),
            (b"+20001suffix", 20001),
            (b"2147483647", i32::MAX),
            (b"-2147483648", i32::MIN),
            (b"17\0ignored", 17),
            (b"junk", 0),
            (b"", 0),
        ] {
            assert_eq!(atoi(input), expected);
        }
        assert_eq!(
            parse(vec!["-p".into(), "65536".into()]).err().unwrap(),
            b"Invalid server port.\n"
        );
    }

    // Pinned cli_common.c522/528 uses atoi; its caller redis-cli.c2805–2811
    // immediately validates range, before any later option can override it.
    #[test]
    fn uri_parser_uses_atoi_but_u_caller_range_checks_immediately() {
        for (value, expected) in [
            ("redis://127.0.0.1:65536", 65536_i32),
            ("redis://127.0.0.1:-1", -1),
            ("redis://127.0.0.1:20001suffix", 20001),
        ] {
            let mut config = Config::default();
            uri(value.as_bytes(), &mut config).unwrap();
            assert_eq!(config.port, expected);
        }
        assert_eq!(run(&["-u", "redis://127.0.0.1:20001suffix"]).port, 20001);
        for value in [
            "redis://127.0.0.1:65536",
            "redis://127.0.0.1:-1",
            "redis://127.0.0.1:200017",
        ] {
            assert_eq!(
                parse(vec!["-u".into(), value.into(), "--help".into()])
                    .err()
                    .unwrap(),
                b"Invalid server port.\n"
            );
        }
    }

    #[test]
    fn command_stops_option_parsing() {
        let c = run(&["-p", "6380tail", "SET", "--raw", "-x"]);
        assert_eq!(c.port, 6380);
        assert_eq!(
            c.command,
            [b"SET".to_vec(), b"--raw".to_vec(), b"-x".to_vec()]
        );
        assert!(!c.stdin_last);
    }
    #[test]
    fn numeric_prefix_and_overflow() {
        assert_eq!(integer(b" -123tail"), -123);
        assert_eq!(integer(b"9223372036854775808"), i64::MAX);
        assert_eq!(integer(b"-9223372036854775809"), i64::MIN);
        assert_eq!(run(&["-p", "4294967297"]).port, 1);
        assert_eq!(run(&["-r", "-2", "-i", "0.25tail"]).interval, 0.25);
        assert_eq!(
            parse(vec!["-p".into(), "-1".into()]).unwrap_err(),
            b"Invalid server port.\n"
        );
    }
    #[test]
    fn output_and_resp_precedence() {
        let c = run(&["--json", "--raw", "-2"]);
        assert_eq!(c.output.as_deref(), Some("raw"));
        assert!(!c.resp3);
        assert_eq!(
            parse(vec!["-2".into(), "-3".into()]).unwrap_err(),
            b"Options -2 and -3 are mutually exclusive.\n"
        );
    }
    #[test]
    fn delimiters_and_stdin_tag_are_bytes() {
        let c = run(&["-d", "|", "-D", ":", "-X", "tag", "SET", "k", "tag"]);
        assert_eq!(c.delimiter, b"|");
        assert_eq!(c.bulk_delimiter, b":");
        assert_eq!(c.stdin_tag.as_deref(), Some(b"tag".as_slice()));
    }
    // Redis 666220065 tests/integration/redis-cli.tcl: "Options -X with illegal argument".
    #[test]
    fn upstream_stdin_conflicts() {
        assert_eq!(
            parse(vec!["-x".into(), "-X".into(), "tag".into()]).unwrap_err(),
            b"Options -x and -X are mutually exclusive.\n"
        );
        assert_eq!(
            parse(vec!["-X".into()]).unwrap_err(),
            b"Unrecognized option or bad number of args for: '-X'\n"
        );
    }
    #[test]
    fn uri_percent_decoding_and_ipv6() {
        let c = run(&["--no-auth-warning", "-u", "REDIS://a%00:%ff@[::1]:6381/2"]);
        assert_eq!(c.user, Some(vec![b'a', 0]));
        assert_eq!(c.auth, Some(vec![255]));
        assert_eq!((c.host.as_str(), c.port, c.db), ("::1", 6381, 2));
    }
    #[test]
    fn show_push_warning_survives_later_help_or_version() {
        for tail in ["--help", "--version"] {
            let action = parse(vec!["--show-pushes".into(), "other".into(), tail.into()]).unwrap();
            let warnings = match action {
                Action::HelpWithWarnings(w) | Action::VersionWithWarnings(w) => w,
                _ => panic!("warning was dropped"),
            };
            assert_eq!(
                warnings,
                b"Unknown --show-pushes value 'other' (valid: '[y]es', '[n]o')\n"
            );
        }
    }
    #[test]
    fn cluster_usage_has_matching_build_profile_help() {
        let error = parse_with_auth(vec!["--cluster".into()], None).unwrap_err();
        let expected = if cfg!(feature = "tls") {
            include_bytes!("../data/help-tls.txt").as_slice()
        } else {
            include_bytes!("../data/help.txt").as_slice()
        };
        assert_eq!(error, expected);
    }
    #[test]
    fn uri_errors_are_exact() {
        for (uri, err) in [
            ("http://x", "Invalid URI scheme\n"),
            ("redis://a%@x", "Incomplete URI encoding\n"),
            ("redis://a%f@x", "Illegal character in URI encoding\n"),
            (
                "rediss://x",
                "rediss:// is only supported when redis-cli is compiled with OpenSSL\n",
            ),
        ] {
            if cfg!(feature = "tls") && uri == "rediss://x" {
                continue;
            }
            assert_eq!(
                parse(vec!["-u".into(), uri.into()]).unwrap_err(),
                err.as_bytes()
            );
        }
    }
    #[cfg(unix)]
    #[test]
    fn non_utf8_argv_preserved() {
        use std::os::unix::ffi::OsStringExt;
        let argv = vec![
            OsString::from("SET"),
            OsString::from_vec(vec![255]),
            OsString::from_vec(vec![254]),
        ];
        let Action::Run(c) = parse(argv).unwrap() else {
            panic!()
        };
        assert_eq!(c.command, vec![b"SET".to_vec(), vec![255], vec![254]]);
    }
    // Provenance: Redis 666220065 tests/integration/redis-cli.tcl:1539-1616.
    // These project all eight upstream -u auth regressions onto parsed fields;
    // exact PONG/NOAUTH server assertions must remain in the external suite.
    #[test]
    fn upstream_uri_auth_regression_projections() {
        let c = run(&["-u", "redis://:uri-no-username-pass@localhost:6379", "PING"]);
        assert_eq!(c.user, None);
        assert_eq!(c.auth.as_deref(), Some(b"uri-no-username-pass".as_slice()));
        let c = run(&[
            "-u",
            "redis://default:uri-no-username-pass@localhost:6379",
            "PING",
        ]);
        assert_eq!(c.user.as_deref(), Some(b"default".as_slice()));
        assert_eq!(c.auth.as_deref(), Some(b"uri-no-username-pass".as_slice()));
        let c = run(&[
            "-a",
            "wrong-pass",
            "-u",
            "redis://default:uri-no-username-pass@localhost:6379",
            "PING",
        ]);
        assert_eq!(c.auth.as_deref(), Some(b"uri-no-username-pass".as_slice()));
        let c = run(&[
            "--user",
            "wronguser",
            "-u",
            "redis://default:uri-no-username-pass@localhost:6379",
            "PING",
        ]);
        assert_eq!(c.user.as_deref(), Some(b"default".as_slice()));
        let c = run(&[
            "--user",
            "wronguser",
            "-u",
            "redis://:uri-no-username-pass@localhost:6379",
            "PING",
        ]);
        assert_eq!(c.user, None);
        let c = run(&[
            "-a",
            "uri-no-username-pass",
            "-u",
            "redis://@localhost:6379",
            "PING",
        ]);
        assert_eq!(c.auth, None);
        let c = run(&["-u", "redis://@localhost:6379", "PING"]);
        assert_eq!(c.auth, None);
        let c = run(&["-u", "redis://default:@localhost:6379", "PING"]);
        assert_eq!(c.user.as_deref(), Some(b"default".as_slice()));
        assert_eq!(c.auth, None);
    }
    #[test]
    fn environment_fallback_and_password_warning_order() {
        fn env_run(argv: &[&str]) -> Config {
            let Action::Run(c) = parse_with_auth(
                argv.iter().map(OsString::from).collect(),
                Some(vec![255, b'p']),
            )
            .unwrap() else {
                panic!()
            };
            *c
        }
        let c = env_run(&[]);
        assert_eq!(c.auth, Some(vec![255, b'p']));
        assert!(c.warnings.is_empty());
        assert_eq!(env_run(&["-a", ""]).auth, Some(Vec::new()));
        let c = env_run(&["-a", "pw", "-u", "redis://@localhost"]);
        assert_eq!(c.auth, Some(vec![255, b'p']));
        assert!(c.warnings.is_empty());
        let c = env_run(&["-a", "pw"]);
        assert_eq!(c.warnings, AUTH_WARNING);
        let err = parse_with_auth(
            ["-a", "pw", "-x", "-X", "tag"].map(OsString::from).to_vec(),
            None,
        )
        .unwrap_err();
        let mut expected = AUTH_WARNING.to_vec();
        expected.extend_from_slice(b"Options -x and -X are mutually exclusive.\n");
        assert_eq!(err, expected);
        assert!(
            env_run(&["-a", "pw", "--no-auth-warning"])
                .warnings
                .is_empty()
        );
    }
    #[test]
    fn c_numeric_vertical_tab_whitespace_regression() {
        assert_eq!(integer(b"\x0b-12tail"), -12);
        assert_eq!(float_prefix(b"\x0b0.5tail"), 0.5);
    }
}

// Differential provenance: pinned redis-cli.c parseOptions emits the invalid
// --show-pushes warning immediately, before every later parsing/validation error.
// Regression-only ownership: production parsing remains parent's responsibility.
#[cfg(all(test, unix))]
mod push_warning_regressions {
    use super::*;
    use std::os::unix::ffi::OsStringExt;

    const WARNING: &[u8] = b"Unknown --show-pushes value '\xffbad' (valid: '[y]es', '[n]o')\n";

    fn assert_warning_before_fatal(tail: &[&[u8]], fatal: &[u8]) {
        // The API excludes argv[0]. Model the full invocation explicitly, with
        // the SAME controlled spelling used by tools/option-fuzz.py for BOTH
        // binaries. Never replace an absolute executable path in diagnostics.
        let mut full_argv = vec![
            b"redis-cli".to_vec(),
            b"--show-pushes".to_vec(),
            b"\xffbad".to_vec(),
        ];
        full_argv.extend(tail.iter().map(|value| value.to_vec()));
        let actual = parse_with_auth(
            full_argv
                .into_iter()
                .skip(1)
                .map(OsString::from_vec)
                .collect(),
            None,
        )
        .unwrap_err();
        let mut expected = WARNING.to_vec();
        expected.extend_from_slice(fatal);
        assert_eq!(actual, expected);
    }

    macro_rules! regression {
        ($name:ident, $tail:expr, $fatal:expr) => {
            #[test]
            fn $name() {
                assert_warning_before_fatal($tail, $fatal);
            }
        };
    }

    regression!(
        warning_before_unknown_option,
        &[b"--bad-option"],
        b"Unrecognized option or bad number of args for: '--bad-option'\n"
    );
    regression!(
        warning_before_missing_value,
        &[b"--user"],
        b"Unrecognized option or bad number of args for: '--user'\n"
    );
    regression!(
        warning_before_invalid_port,
        &[b"-p", b"65536"],
        b"Invalid server port.\n"
    );
    regression!(
        warning_before_invalid_connection_timeout,
        &[b"-t", b"nan"],
        b"Invalid connection timeout for -t.\n"
    );
    regression!(
        warning_before_invalid_uri_scheme,
        &[b"-u", b"bad://"],
        b"Invalid URI scheme\n"
    );
    regression!(
        warning_before_invalid_uri_percent_encoding,
        &[b"-u", b"redis://p%zz@"],
        b"Illegal character in URI encoding\n"
    );
    regression!(
        warning_before_invalid_quoted_pattern,
        &[b"--quoted-pattern", b"\"unterminated"],
        b"Invalid quoted string specified for --quoted-pattern.\n"
    );
    regression!(warning_before_invalid_percentile,
        &[b"--latency-percentiles", b"101"], b"Invalid percentile '101' in --latency-percentiles (must be a number between 0 and 100).\n");
    regression!(
        warning_before_key_analysis_conversion_error,
        &[b"--memkeys-samples", b"bad"],
        b"--memkeys-samples conversion error.\n"
    );
    regression!(
        warning_before_key_analysis_negative_samples,
        &[b"--keystats-samples", b"-1"],
        b"--keystats-samples value should be positive.\n"
    );
    regression!(
        warning_before_invalid_unsigned_cursor,
        &[b"--cursor", b"-1"],
        b"--cursor should be followed by a positive integer.\n"
    );
    regression!(
        warning_before_invalid_unsigned_top,
        &[b"--top", b"bad"],
        b"--top conversion error.\n"
    );
    regression!(warning_before_cluster_weight_duplicate,
        &[b"--cluster-weight", b"a=1", b"--cluster-weight", b"b=2"],
        b"WARNING: you cannot use --cluster-weight more than once.\nYou can set more weights by adding them as a space-separated list, ie:\n--cluster-weight n1=w n2=w\n");
    regression!(
        warning_before_resp_conflict,
        &[b"-2", b"-3"],
        b"Options -2 and -3 are mutually exclusive.\n"
    );
    regression!(
        warning_before_socket_cluster_conflict,
        &[b"-c", b"-s", b"unused.sock"],
        b"Options -c and -s are mutually exclusive.\n"
    );
    regression!(warning_before_ldb_missing_eval_controlled_argv0,
        &[b"--ldb"], b"Options --ldb and --ldb-sync-mode require --eval.\nTry redis-cli --help for more information.\n");
    regression!(warning_before_ldb_sync_missing_eval_controlled_argv0,
        &[b"--ldb-sync-mode"], b"Options --ldb and --ldb-sync-mode require --eval.\nTry redis-cli --help for more information.\n");
    // These later checks already retained warnings; keep the assertions to catch
    // double-prefix regressions when parent wraps earlier parser errors.
    regression!(
        warning_before_stdin_conflict,
        &[b"-x", b"-X", b"tag"],
        b"Options -x and -X are mutually exclusive.\n"
    );
    regression!(
        warning_before_ip_family_conflict,
        &[b"-4", b"-6"],
        b"Options -4 and -6 are mutually exclusive.\n"
    );
    regression!(
        warning_before_rdb_conflict,
        &[b"--rdb", b"a", b"--functions-rdb", b"b"],
        b"Option --functions-rdb and --rdb are mutually exclusive.\n"
    );

    #[cfg(feature = "tls")]
    regression!(
        warning_before_tls_identity_conflict,
        &[b"--tls-expected-peer-name", b"host", b"--insecure"],
        b"Option --insecure cannot be combined with --tls-expected-peer-name.\n"
    );

    #[test]
    fn multiple_raw_warnings_retain_original_order_before_fatal() {
        let argv: Vec<_> = [
            b"--show-pushes".as_slice(),
            b"\xffbad",
            b"--show-pushes",
            b"\x80later",
            b"--bad-option",
        ]
        .map(|value| OsString::from_vec(value.to_vec()))
        .into();
        let mut expected = WARNING.to_vec();
        expected.extend_from_slice(b"Unknown --show-pushes value '\x80later' (valid: '[y]es', '[n]o')\nUnrecognized option or bad number of args for: '--bad-option'\n");
        assert_eq!(parse_with_auth(argv, None).unwrap_err(), expected);
    }
}
