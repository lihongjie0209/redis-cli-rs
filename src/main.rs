use redis_cli_rs::args::{self, Action, Config};
use redis_cli_rs::help::Help;
use redis_cli_rs::input::{c_string, repeat_prefix, split_args};
use redis_cli_rs::modes;
use redis_cli_rs::output::{OutputMode, format_push_reply, try_format_reply};
use redis_cli_rs::resp::Reply;
use redis_cli_rs::session::{Session, error_text};
use redis_cli_rs::terminal::Editor;
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

#[cfg(unix)]
static BLOCKING_FD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
#[cfg(unix)]
static CANCEL_BLOCKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(unix)]
extern "C" fn interactive_interrupt(_: libc::c_int) {
    use std::sync::atomic::Ordering;
    let fd = BLOCKING_FD.load(Ordering::Relaxed);
    // SAFETY: the descriptor is only published while Session owns it. shutdown
    // wakes a blocking read without releasing Rust's ownership of the descriptor.
    unsafe {
        if fd >= 0 {
            CANCEL_BLOCKING.store(true, Ordering::Relaxed);
            libc::shutdown(fd, libc::SHUT_RDWR);
        } else {
            libc::_exit(1);
        }
    }
}

fn report_cli_error(error: &io::Error) {
    if error.kind() == io::ErrorKind::Unsupported {
        let _ = writeln!(redis_cli_rs::stdio::stderr(), "{}", error_text(error));
    } else {
        let _ = writeln!(
            redis_cli_rs::stdio::stderr(),
            "Error: {}",
            error_text(error)
        );
    }
}

fn write_exit_error(error: &[u8], output: &mut impl Write) -> io::Result<()> {
    output.write_all(c_string(error))?;
    output.write_all(b"\n")
}

fn finish_standalone_tool(result: io::Result<u8>) -> ! {
    let status = match result {
        Ok(status) => status,
        Err(error) => {
            report_cli_error(&error);
            1
        }
    };
    // Pinned standalone modes call exit(), which flushes stdio without
    // unwinding a live Redis/TLS context and sending an extra close_notify.
    #[cfg(windows)]
    {
        // Rust's Windows process exit does not run the static CRT's exit
        // cleanup. Flush our actual C FILEs before terminating; ignore write
        // failures like upstream exit(), and keep live transport ownership.
        let _ = redis_cli_rs::stdio::stdout().flush();
        let _ = redis_cli_rs::stdio::stderr().flush();
    }
    std::process::exit(i32::from(status));
}

fn main() -> ExitCode {
    redis_cli_rs::runtime_signals::restore_inherited_sigpipe();
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            report_cli_error(&error);
            ExitCode::FAILURE
        }
    }
}

fn usage_bytes() -> &'static [u8] {
    #[cfg(feature = "tls")]
    {
        include_bytes!("../data/help-tls.txt")
    }
    #[cfg(not(feature = "tls"))]
    {
        include_bytes!("../data/help.txt")
    }
}

fn run() -> io::Result<u8> {
    let action = match args::parse_cli(std::env::args_os().skip(1).collect(), |warning| {
        let _ = redis_cli_rs::stdio::stderr().write_all(warning);
    }) {
        Ok(action) => action,
        Err(message) => {
            redis_cli_rs::stdio::stderr().write_all(&message)?;
            return Ok(1);
        }
    };
    let mut config = match action {
        Action::Run(config) => *config,
        Action::Help => {
            redis_cli_rs::stdio::stdout().write_all(usage_bytes())?;
            return Ok(0);
        }
        Action::HelpWithWarnings(warnings) => {
            redis_cli_rs::stdio::stderr().write_all(&warnings)?;
            redis_cli_rs::stdio::stdout().write_all(usage_bytes())?;
            return Ok(0);
        }
        Action::VersionWithWarnings(warnings) => {
            redis_cli_rs::stdio::stderr().write_all(&warnings)?;
            redis_cli_rs::stdio::stdout().write_all(include_bytes!("../data/version.txt"))?;
            return Ok(0);
        }
        Action::Version => {
            redis_cli_rs::stdio::stdout().write_all(include_bytes!("../data/version.txt"))?;
            return Ok(0);
        }
    };
    redis_cli_rs::stdio::stderr().write_all(&config.warnings)?;
    if config.askpass {
        config.auth = Editor::new().read_password(b"Please input password: ")?;
    }
    if config.cluster_manager.from_askpass {
        config.cluster_manager.from_pass =
            Editor::new().read_password(b"Please input import source node password: ")?;
        config.cluster_manager.from_askpass = false;
    }
    if config.cluster_manager.enabled() {
        return redis_cli_rs::cluster::run(&config.cluster_manager, &config);
    }
    if let Some(tool) = selected_tool(&config) {
        if tool == Tool::Extra && !config.extra.requires_connection() {
            finish_standalone_tool(redis_cli_rs::extra_diagnostics::run(
                None,
                &config,
                &config.extra,
            ));
        }
        let Some(mut session) = connect(&config, false)? else {
            return Ok(1);
        };
        if !matches!(initialize(&mut session, &config), Ok(true)) {
            std::process::exit(1);
        }
        let result = match tool {
            Tool::Latency => {
                redis_cli_rs::diagnostics::latency(&mut session, &config, mode(&config))
            }
            Tool::Extra => {
                redis_cli_rs::extra_diagnostics::run(Some(&mut session), &config, &config.extra)
            }
            Tool::Replica => modes::replica(&mut session, true, true),
            Tool::Rdb => modes::download_rdb(&mut session, &config),
            Tool::Pipe => modes::pipe(&mut session, &config),
            Tool::Analysis => {
                redis_cli_rs::key_analysis::run(&mut session, &config, &config.analysis)
            }
            Tool::Scan => modes::scan(
                &mut session,
                &config,
                matches!(mode(&config), OutputMode::Standard),
            ),
        };
        finish_standalone_tool(result);
    }
    if config.test_hint.is_some() || config.test_hint_file.is_some() {
        let mut session = connect(&config, true)?;
        if let Some(session) = &mut session {
            let _ = initialize(session, &config);
        }
        let (hint_file, help) = if config.test_hint.is_none()
            && let Some(filename) = &config.test_hint_file
        {
            match open_hint_file_then(filename, || load_help(session.as_mut())) {
                Ok((file, help)) => (Some(file), help),
                Err(error) => {
                    redis_cli_rs::stdio::stderr().write_all(b"Can't open file '")?;
                    redis_cli_rs::stdio::stderr().write_all(c_string(filename))?;
                    writeln!(redis_cli_rs::stdio::stderr(), "': {}", error_text(&error))?;
                    std::process::exit(255);
                }
            }
        } else {
            (None, load_help(session.as_mut()))
        };
        if let Some(input) = &config.test_hint {
            let Some(hint) = help.hint(input) else {
                #[cfg(unix)]
                // SAFETY: the reference's puts(NULL) is reproduced as an explicit
                // process signal, without dereferencing an invalid Rust pointer.
                unsafe {
                    libc::signal(libc::SIGSEGV, libc::SIG_DFL);
                    libc::raise(libc::SIGSEGV);
                }
                return Ok(139);
            };
            redis_cli_rs::stdio::stdout().write_all(&hint)?;
            redis_cli_rs::cli_println!();
            return Ok(0);
        }
        if let Some(mut file) = hint_file {
            return hint_suite(&help, &hint_file_bytes(&mut file), config.verbose);
        }
    }
    if config.command.is_empty() && config.eval.is_none() {
        return repl(config);
    }
    if config.eval.is_some() {
        return run_eval(config);
    }
    // Upstream probes the connection before validating quoted arguments or reading stdin.
    let mut session = connect(&config, true)?;
    if let Some(active) = &mut session
        && initialize(active, &config).is_err()
    {
        session = None;
    }
    let mut command = std::mem::take(&mut config.command);
    if config.quoted_input {
        for arg in &mut command {
            match split_args(arg) {
                Ok(mut words) if words.len() == 1 => *arg = words.remove(0),
                _ => {
                    redis_cli_rs::stdio::stdout().write_all(b"Invalid quoted string\n")?;
                    return Ok(1);
                }
            }
        }
    }
    if config.stdin_last {
        let mut input = Vec::new();
        let result = redis_cli_rs::input::read_stdin_argument().map(|bytes| input = bytes);
        if let Err(error) = result {
            writeln!(
                redis_cli_rs::stdio::stderr(),
                "Reading from standard input: {}",
                error_text(&error)
            )?;
            return Ok(1);
        }
        command.push(input);
    } else if let Some(tag) = &config.stdin_tag {
        let Some(arg) = command
            .iter_mut()
            .find(|arg| c_string(arg) == c_string(tag))
        else {
            redis_cli_rs::stdio::stderr()
                .write_all(b"Using -X option but stdin tag not match.\n")?;
            return Ok(1);
        };
        arg.clear();
        let result = redis_cli_rs::input::read_stdin_argument().map(|bytes| *arg = bytes);
        if let Err(error) = result {
            writeln!(
                redis_cli_rs::stdio::stderr(),
                "Reading from standard input: {}",
                error_text(&error)
            )?;
            return Ok(1);
        }
    }
    if let Some(help) = local_help(&command) {
        redis_cli_rs::stdio::stdout().write_all(help)?;
        return Ok(0);
    }
    if command
        .first()
        .is_some_and(|name| equal(name, b"HELP") || equal(name, b"?"))
    {
        let help = load_help(session.as_mut());
        redis_cli_rs::stdio::stdout().write_all(&help.help(&command[1..]))?;
        return Ok(0);
    }
    if session.is_none() {
        session = connect(&config, false)?;
        if let Some(active) = &mut session {
            match initialize(active, &config) {
                Ok(true) => {}
                Ok(false) => {
                    redis_cli_rs::stdio::stderr().write_all(b"Error: \n")?;
                    return Ok(1);
                }
                Err(error) => return Err(error),
            }
        }
    }
    let Some(mut session) = session else {
        return Ok(1);
    };
    execute(&mut session, &mut config, &command, false)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Latency,
    Extra,
    Replica,
    Rdb,
    Pipe,
    Analysis,
    Scan,
}
fn selected_tool(config: &Config) -> Option<Tool> {
    if config.latency {
        Some(Tool::Latency)
    } else if config.extra.latency_dist || config.extra.vset_recall.is_some() {
        Some(Tool::Extra)
    } else if config.replica {
        Some(Tool::Replica)
    } else if config.rdb.is_some() {
        Some(Tool::Rdb)
    } else if config.pipe {
        Some(Tool::Pipe)
    } else if config.analysis.enabled() {
        Some(Tool::Analysis)
    } else if config.extra.stat {
        Some(Tool::Extra)
    } else if config.scan {
        Some(Tool::Scan)
    } else if config.extra.lru_test.is_some() || config.extra.intrinsic_latency.is_some() {
        Some(Tool::Extra)
    } else {
        None
    }
}

fn run_eval(mut config: Config) -> io::Result<u8> {
    loop {
        let Some(mut session) = connect(&config, false)? else {
            return Ok(1);
        };
        if !matches!(initialize(&mut session, &config), Ok(true)) {
            std::process::exit(1);
        }
        if config.ldb {
            redis_cli_rs::cli_println!(
                "Lua debugging session started, please use:\nquit    -- End the session.\nrestart -- Restart the script in debug mode again.\nhelp    -- Show Lua script debugging commands.\n"
            );
        }
        let filename = config.eval.as_deref().unwrap_or(b"");
        let command = match modes::script_command(filename, &config.command) {
            Ok(command) => command,
            Err(error) => {
                redis_cli_rs::stdio::stderr().write_all(
                    &[
                        b"Can't open file '".as_slice(),
                        c_string(filename),
                        format!("': {}\n", error_text(&error)).as_bytes(),
                    ]
                    .concat(),
                )?;
                std::process::exit(1);
            }
        };
        if config.ldb {
            let _ = session.command(&[
                b"SCRIPT".to_vec(),
                b"DEBUG".to_vec(),
                if config.ldb_sync {
                    b"sync".to_vec()
                } else {
                    b"yes".to_vec()
                },
            ])?;
            session.debugger.start(config.ldb_sync, true);
        }
        let status = execute(&mut session, &mut config, &command, false)?;
        if !config.ldb || !session.debugger.active {
            return Ok(status);
        }
        match repl_session(config.clone(), Some(session)) {
            Err(error)
                if error.kind() == io::ErrorKind::Interrupted
                    && error.to_string() == "redis-cli restart" =>
            {
                config.output = Some("raw".into());
                redis_cli_rs::cli_println!();
            }
            result => return result,
        }
    }
}

fn connection_diagnostic(config: &Config, error: &io::Error, quiet: bool) -> Vec<u8> {
    if quiet {
        return Vec::new();
    }
    if let Some(message) = error.to_string().strip_prefix("TLS: ") {
        return format!("Could not negotiate a TLS connection: {message}\n").into_bytes();
    }
    let mut message = b"Could not connect to Redis at ".to_vec();
    if let Some(socket) = &config.socket_bytes {
        message.extend_from_slice(socket);
    } else {
        message.extend_from_slice(&config.host_bytes);
        message.extend_from_slice(format!(":{}", config.port).as_bytes());
    }
    message.extend_from_slice(format!(": {}\n", error_text(error)).as_bytes());
    message
}

fn connect(config: &Config, quiet: bool) -> io::Result<Option<Session>> {
    match Session::connect(config) {
        Ok(session) => Ok(Some(session)),
        Err(error) => {
            redis_cli_rs::stdio::stderr()
                .write_all(&connection_diagnostic(config, &error, quiet))?;
            Ok(None)
        }
    }
}

fn initialize(session: &mut Session, config: &Config) -> io::Result<bool> {
    let result = initialize_inner(session, config);
    if result.is_err() {
        redis_cli_rs::stdio::stderr().write_all(b"\nI/O error\n")?;
    }
    result
}

fn initialize_inner(session: &mut Session, config: &Config) -> io::Result<bool> {
    if let Some(auth) = &config.auth {
        let mut command = vec![b"AUTH".to_vec()];
        if let Some(user) = &config.user {
            command.push(c_string(user).to_vec());
        }
        command.push(c_string(auth).to_vec());
        if let Reply::Error(error) = session.command(&command)? {
            redis_cli_rs::stdio::stderr().write_all(b"AUTH failed: ")?;
            redis_cli_rs::stdio::stderr().write_all(c_string(&error))?;
            redis_cli_rs::stdio::stderr().write_all(b"\n")?;
            return Ok(false);
        }
    }
    if select_database(session, config)? {
        return Ok(false);
    }
    if config.resp3 && !config.resp2 {
        let reply = session.command(&[b"HELLO".to_vec(), b"3".to_vec()])?;
        let rejected = matches!(reply, Reply::Error(_)) && config.resp3_explicit;
        if let Reply::Error(error) = &reply {
            redis_cli_rs::stdio::stderr().write_all(b"HELLO 3 failed: ")?;
            redis_cli_rs::stdio::stderr().write_all(c_string(error))?;
            redis_cli_rs::stdio::stderr().write_all(b"\n")?;
        } else {
            if let Some(version) = redis_cli_rs::hello::server_version(&reply) {
                session.server_version = Some(version);
            }
        }
        // cliSwitchProto sets this flag even when the server rejects HELLO.
        session.current_resp3 = true;
        if rejected {
            return Ok(false);
        }
    }
    if let Some(name) = &config.client_name
        && let Reply::Error(error) = session.command(&[
            b"CLIENT".to_vec(),
            b"SETNAME".to_vec(),
            c_string(name).to_vec(),
        ])?
    {
        redis_cli_rs::stdio::stderr().write_all(b"CLIENT SETNAME failed: ")?;
        redis_cli_rs::stdio::stderr().write_all(c_string(&error))?;
        redis_cli_rs::stdio::stderr().write_all(b"\n")?;
        return Ok(false);
    }
    configure_push_handler(session, config);
    Ok(true)
}

fn configure_push_handler(session: &mut Session, config: &Config) {
    if !config.show_pushes.unwrap_or_else(|| {
        redis_cli_rs::stdio::stdout().is_terminal() || std::env::var_os("FAKETTY").is_some()
    }) {
        return;
    }
    let output = mode(config);
    let command_delimiter = config.bulk_delimiter.clone();
    let element_delimiter = config.delimiter.clone();
    session.set_push_handler(move |reply| {
        match format_push_reply(reply, output, &command_delimiter, &element_delimiter) {
            Ok(bytes) => {
                let _ = redis_cli_rs::stdio::stdout().write_all(&bytes);
            }
            Err(message) => {
                let _ = writeln!(redis_cli_rs::stdio::stderr(), "{message}");
                // The C callback exits immediately on unsupported reply types.
                std::process::exit(1);
            }
        }
    });
}

fn select_database(session: &mut Session, config: &Config) -> io::Result<bool> {
    if let Some(Reply::Error(error)) = session.select_database(config.db)? {
        write!(
            redis_cli_rs::stdio::stderr(),
            "SELECT {} failed: ",
            config.db
        )?;
        redis_cli_rs::stdio::stderr().write_all(c_string(&error))?;
        redis_cli_rs::stdio::stderr().write_all(b"\n")?;
        return Ok(true);
    }
    Ok(false)
}

fn mode(config: &Config) -> OutputMode {
    match config.output.as_deref() {
        Some("raw") => OutputMode::Raw,
        Some("csv") => OutputMode::Csv,
        Some("json") => OutputMode::Json,
        Some("quoted-json") => OutputMode::QuotedJson,
        Some("standard") | Some("no-raw") => OutputMode::Standard,
        _ if redis_cli_rs::stdio::stdout().is_terminal()
            || std::env::var_os("FAKETTY").is_some() =>
        {
            OutputMode::Standard
        }
        _ => OutputMode::Raw,
    }
}

fn docs_requires_legacy_help(reply: &Reply) -> bool {
    matches!(reply, Reply::Error(_))
}

fn load_help(session: Option<&mut Session>) -> Help {
    let Some(session) = session else {
        return Help::builtin();
    };
    if let Some(help) = &session.help {
        return help.clone();
    }
    let reply = session.command(&[b"COMMAND".to_vec(), b"DOCS".to_vec()]);
    let help = match reply {
        Ok(reply) if docs_requires_legacy_help(&reply) => legacy_help(session),
        Ok(reply) => {
            redis_cli_rs::help::validate_docs(&reply);
            Help::from_reply(&reply).unwrap_or_default()
        }
        Err(_) => legacy_help(session),
    };
    session.help = Some(help.clone());
    help
}
fn info_version(info: &[u8]) -> Option<Vec<u8>> {
    let key = b"\nredis_version:";
    let info = c_string(info);
    let offset = info.windows(key.len()).position(|window| window == key)? + key.len();
    let end = info[offset..].iter().position(|byte| *byte == b'\r')?;
    let version = &info[offset..offset + end];
    if version.is_empty() {
        None
    } else {
        Some(version.to_vec())
    }
}
fn connected_server_version(reply: &Reply) -> Option<Vec<u8>> {
    redis_cli_rs::help::validate_server_info(reply);
    match reply {
        Reply::Bulk(info) | Reply::Verbatim(_, info) => info_version(info),
        _ => Some(Vec::new()),
    }
}

fn legacy_help(session: &mut Session) -> Help {
    if session.server_version.is_none() {
        session.server_version = match session.command(&[b"INFO".to_vec(), b"SERVER".to_vec()]) {
            Ok(reply) => connected_server_version(&reply),
            Err(_) => Some(Vec::new()),
        };
    }
    let mut help = Help::builtin_for_version(session.server_version.as_deref());
    if let Ok(reply) = session.command(&[b"COMMAND".to_vec()]) {
        help.integrate_legacy(&reply);
    }
    help
}

fn open_hint_file_then<T>(
    filename: &[u8],
    initialize: impl FnOnce() -> T,
) -> io::Result<(std::fs::File, T)> {
    let file = std::fs::File::open(modes::path(c_string(filename)))?;
    Ok((file, initialize()))
}

fn hint_file_bytes(reader: &mut impl io::Read) -> Vec<u8> {
    let mut data = Vec::new();
    let mut buffer = [0; 1024];
    // fgets treats an I/O error as end of input; the suite does not inspect ferror.
    while let Ok(count) = reader.read(&mut buffer) {
        if count == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..count]);
    }
    data
}

fn hint_suite(help: &Help, data: &[u8], verbose: bool) -> io::Result<u8> {
    let mut passed = 0u32;
    let mut failed = 0u32;
    // fgets uses a 256-byte array, preserving oversized-line fragmentation.
    for raw in data.split_inclusive(|byte| *byte == b'\n') {
        for chunk in raw.chunks(255) {
            if chunk.first() == Some(&b'#') {
                continue;
            }
            let line = chunk.strip_suffix(b"\n").unwrap_or(chunk);
            let Ok(words) = split_args(line) else {
                continue;
            };
            if words.is_empty() {
                continue;
            }
            if words.len() == 1 {
                redis_cli_rs::stdio::stderr().write_all(
                    &[
                        b"Missing expected hint for input '".as_slice(),
                        c_string(&words[0]),
                        b"'\n",
                    ]
                    .concat(),
                )?;
                return Ok(255);
            }
            let hint = help.hint(&words[0]);
            if verbose {
                redis_cli_rs::stdio::stdout().write_all(
                    &[
                        b"Input: '".as_slice(),
                        c_string(&words[0]),
                        b"', Expected: '",
                        c_string(&words[1]),
                        b"', Hint: '",
                        hint.as_deref().unwrap_or(b"(null)"),
                        b"'\n",
                    ]
                    .concat(),
                )?;
            }
            let hint = hint.map(|mut hint| {
                while hint.last() == Some(&b' ') {
                    hint.pop();
                }
                hint
            });
            if hint.as_deref() == Some(c_string(&words[1])) {
                passed += 1;
            } else {
                failed += 1;
                redis_cli_rs::stdio::stderr().write_all(
                    &[
                        b"Test case '".as_slice(),
                        c_string(&words[0]),
                        b"' FAILED: expected '",
                        c_string(&words[1]),
                        b"', got '",
                        hint.as_deref().unwrap_or(b"(null)"),
                        b"'\n",
                    ]
                    .concat(),
                )?;
            }
        }
    }
    redis_cli_rs::cli_println!(
        "{}: {}/{} passed",
        if failed == 0 { "SUCCESS" } else { "FAILURE" },
        passed,
        passed + failed
    );
    Ok(failed as u8)
}

fn local_help(command: &[Vec<u8>]) -> Option<&'static [u8]> {
    if command.len() == 1 && (equal(&command[0], b"HELP") || equal(&command[0], b"?")) {
        Some(include_bytes!("../data/repl-help.txt"))
    } else {
        None
    }
}

fn equal(arg: &[u8], expected: &[u8]) -> bool {
    c_string(arg).eq_ignore_ascii_case(expected)
}

fn verbatim(command: &[Vec<u8>]) -> bool {
    let Some(name) = command.first() else {
        return false;
    };
    if equal(name, b"INFO") || equal(name, b"LOLWUT") {
        return true;
    }
    let Some(sub) = command.get(1) else {
        return false;
    };
    (equal(name, b"DEBUG")
        && [b"htstats".as_slice(), b"htstats-key", b"client-eviction"]
            .iter()
            .any(|v| equal(sub, v)))
        || (equal(name, b"MEMORY")
            && [b"malloc-stats".as_slice(), b"doctor"]
                .iter()
                .any(|v| equal(sub, v)))
        || (equal(name, b"CLUSTER")
            && command.len() == 2
            && [b"nodes".as_slice(), b"info"].iter().any(|v| equal(sub, v)))
        || (equal(name, b"CLIENT") && [b"list".as_slice(), b"info"].iter().any(|v| equal(sub, v)))
        || (equal(name, b"LATENCY")
            && ((command.len() == 3 && equal(sub, b"graph"))
                || (command.len() == 2 && equal(sub, b"doctor"))))
        || (equal(name, b"PROXY") && equal(sub, b"info"))
}

fn rendered(reply: &Reply, config: &Config, command: &[Vec<u8>]) -> Result<Vec<u8>, &'static str> {
    if verbatim(command) {
        try_format_reply(reply, OutputMode::Raw, b"", &config.delimiter)
    } else {
        try_format_reply(
            reply,
            mode(config),
            &config.bulk_delimiter,
            &config.delimiter,
        )
    }
}

fn emit(reply: &Reply, config: &Config, command: &[Vec<u8>]) -> io::Result<()> {
    let bytes = rendered(reply, config, command)
        .map_err(|message| io::Error::new(io::ErrorKind::Unsupported, message))?;
    let mut out = redis_cli_rs::stdio::stdout().lock();
    out.write_all(&bytes)?;
    out.flush()
}

fn asking_reply(reply: io::Result<Reply>, errors: &mut impl Write) -> io::Result<bool> {
    match reply {
        Ok(Reply::Error(error)) => {
            errors.write_all(
                &[
                    b"ASKING failed: ".as_slice(),
                    c_string(&error),
                    b"\nError: \n",
                ]
                .concat(),
            )?;
            Ok(false)
        }
        Ok(_) => Ok(true),
        Err(error) => {
            errors.write_all(b"\nI/O error\n")?;
            Err(error)
        }
    }
}

fn execute(
    session: &mut Session,
    config: &mut Config,
    command: &[Vec<u8>],
    interactive: bool,
) -> io::Result<u8> {
    let Some(name) = command.first() else {
        return Ok(0);
    };
    if !session.debugger.active && (equal(name, b"HELP") || equal(name, b"?")) {
        redis_cli_rs::stdio::stdout().write_all(&load_help(Some(session)).help(&command[1..]))?;
        return Ok(0);
    }
    if equal(name, b"SCRIPT") && command.len() == 3 && equal(&command[1], b"DEBUG") {
        session.debugger.enabled = if equal(&command[2], b"YES") {
            Some(false)
        } else if equal(&command[2], b"SYNC") {
            Some(true)
        } else {
            None
        };
    }
    if equal(name, b"EVAL")
        && let Some(sync) = session.debugger.enabled
    {
        let file_prompt = session.debugger.file_prompt;
        session.debugger.start(sync, file_prompt);
        config.output = Some("raw".into());
    }
    let mut count = 0i64;
    while config.repeat < 0 || count < config.repeat {
        session.send(command)?;
        if equal(name, b"SYNC") || equal(name, b"PSYNC") {
            redis_cli_rs::cli_println!("Entering replica output mode...  (press Ctrl-C to quit)");
            return modes::replica(session, false, false);
        }
        let mut confirmations = if is_subscription_command(name) {
            command.len().saturating_sub(1).max(1)
        } else {
            0
        };
        let mut emitted = false;
        let reply = loop {
            let reply = match session.read() {
                Ok(reply) => reply,
                Err(_) if equal(name, b"SHUTDOWN") => return Ok(0),
                Err(error) if !interactive => {
                    report_cli_error(&error);
                    // cliReadReply exits before freeing its context.
                    std::process::exit(1);
                }
                Err(error) => return Err(error),
            };
            if let Reply::Error(error) = &reply
                && config.cluster
                && (error.starts_with(b"MOVED ") || error.starts_with(b"ASK "))
                && let Some((slot, host, port, asking)) = redirect(error, &config.host_bytes)
            {
                config.host = String::from_utf8_lossy(&host).into_owned();
                config.host_bytes = host;
                config.port = port;
                if interactive {
                    redis_cli_rs::stdio::stdout().write_all(&redirect_message(
                        slot,
                        &config.host_bytes,
                        port,
                    ))?;
                }
                let Some(new_session) = connect(config, false)? else {
                    return Ok(1);
                };
                *session = new_session;
                if !initialize(session, config)? {
                    redis_cli_rs::stdio::stderr().write_all(b"Error: \n")?;
                    return Ok(1);
                }
                if asking
                    && !asking_reply(
                        session.command(&[b"ASKING".to_vec()]),
                        &mut redis_cli_rs::stdio::stderr(),
                    )?
                {
                    return Ok(1);
                }
                session.send(command)?;
                continue;
            }
            if (session.subscribed || confirmations > 0) && is_pubsub_reply(&reply) {
                update_subscriptions(session, &reply);
                emit(&reply, config, command)?;
                if pubsub_kind(&reply).is_some_and(|kind| equal(kind, name)) && confirmations > 0 {
                    confirmations -= 1;
                    if confirmations == 0 {
                        emitted = true;
                        break reply;
                    }
                }
                continue;
            }
            if matches!(reply, Reply::Push(_)) {
                if session.subscribed {
                    emit(&reply, config, command)?;
                } else if session.has_push_handler() {
                    let bytes = format_push_reply(
                        &reply,
                        mode(config),
                        &config.bulk_delimiter,
                        &config.delimiter,
                    )
                    .map_err(|message| io::Error::new(io::ErrorKind::Unsupported, message))?;
                    // cliPushHandler leaves fflush to the in-band reply.
                    redis_cli_rs::stdio::stdout().write_all(&bytes)?;
                }
                continue;
            }
            break reply;
        };
        if config.exit_on_error
            && !interactive
            && let Reply::Error(error) = &reply
        {
            write_exit_error(error, &mut redis_cli_rs::stdio::stderr())?;
            std::process::exit(1);
        }
        if !emitted {
            if session.debugger.active && matches!(mode(config), OutputMode::Raw) {
                let color = std::env::var("TERM").is_ok_and(|term| term.contains("xterm"));
                let output = redis_cli_rs::debugger::format_reply(
                    &reply,
                    &mut session.debugger,
                    &config.bulk_delimiter,
                    &config.delimiter,
                    color,
                )
                .map_err(io::Error::other)?;
                redis_cli_rs::stdio::stdout().write_all(&output)?;
                redis_cli_rs::stdio::stdout().flush()?;
            } else {
                emit(&reply, config, command)?;
            }
        }
        if session.debugger.ended {
            session.debugger.ended = false;
            config.output = Some("standard".into());
            session.help = None;
            if !interactive {
                redis_cli_rs::cli_println!("Eval debugging session can't start:");
            }
            let final_reply = session.read()?;
            emit(&final_reply, config, &[])?;
            if interactive {
                redis_cli_rs::cli_println!(
                    "\n(Lua debugging session ended{})\n",
                    if config.ldb_sync {
                        ""
                    } else {
                        " -- dataset changes rolled back"
                    }
                );
                let _ = load_help(Some(session));
            }
        }
        if equal(name, b"HELLO") {
            match &reply {
                Reply::Map(_) => session.current_resp3 = true,
                Reply::Array(_) => session.current_resp3 = false,
                _ => {}
            }
        }
        if equal(name, b"AUTH") && (command.len() == 2 || command.len() == 3) {
            select_database(session, config)?;
        }
        if !matches!(reply, Reply::Error(_)) {
            if equal(name, b"SELECT")
                && command.len() == 2
                && let Ok(db) = String::from_utf8_lossy(&command[1]).parse()
            {
                config.db = db;
                session.selected_db = db;
            }
            if equal(name, b"RESET") {
                config.db = 0;
                session.selected_db = 0;
                session.subscribed = false;
                session.current_resp3 = false;
                session.in_multi = false;
            }
            if equal(name, b"MULTI") && command.len() == 1 {
                session.in_multi = true;
                session.pre_multi_db = session.selected_db;
            }
            if equal(name, b"DISCARD") && session.in_multi {
                session.in_multi = false;
                session.selected_db = session.pre_multi_db;
                config.db = session.pre_multi_db;
            }
            if equal(name, b"EXEC") && session.in_multi {
                session.in_multi = false;
                if matches!(reply, Reply::Nil) {
                    session.selected_db = session.pre_multi_db;
                    config.db = session.pre_multi_db;
                }
            }
            if equal(name, b"MONITOR") {
                loop {
                    emit(&session.read()?, config, command)?;
                }
            }
        }
        count += 1;
        let micros = repeat_delay_micros(config.interval);
        if micros != 0 {
            #[cfg(unix)]
            // SAFETY: usleep accepts the source's wrapping useconds_t value;
            // interrupted sleeps are deliberately not resumed.
            unsafe {
                libc::usleep(micros);
            }
            #[cfg(not(unix))]
            std::thread::sleep(std::time::Duration::from_micros(u64::from(micros)));
        }
    }
    if !interactive && session.subscribed {
        loop {
            let reply = session.read()?;
            emit(&reply, config, command)?;
            update_subscriptions(session, &reply);
        }
    }
    Ok(0)
}

fn is_subscription_command(name: &[u8]) -> bool {
    [
        b"SUBSCRIBE".as_slice(),
        b"PSUBSCRIBE",
        b"SSUBSCRIBE",
        b"UNSUBSCRIBE",
        b"PUNSUBSCRIBE",
        b"SUNSUBSCRIBE",
    ]
    .iter()
    .any(|verb| equal(name, verb))
}
fn pubsub_kind(reply: &Reply) -> Option<&[u8]> {
    match reply {
        Reply::Array(entries) | Reply::Push(entries) if entries.len() >= 3 => match &entries[0] {
            Reply::Bulk(kind) => Some(kind),
            _ => None,
        },
        _ => None,
    }
}
fn is_pubsub_reply(reply: &Reply) -> bool {
    pubsub_kind(reply)
        .is_some_and(|kind| kind.ends_with(b"message") || kind.ends_with(b"subscribe"))
}
fn update_subscriptions(session: &mut Session, reply: &Reply) {
    if pubsub_kind(reply).is_some_and(|kind| kind.ends_with(b"subscribe"))
        && let Reply::Array(entries) | Reply::Push(entries) = reply
        && let Some(Reply::Integer(count)) = entries.get(2)
    {
        session.subscribed = *count != 0;
    }
}

#[cfg(unix)]
struct MessageInputMode(Option<libc::termios>);
#[cfg(unix)]
impl MessageInputMode {
    fn new() -> Self {
        let mut original = std::mem::MaybeUninit::<libc::termios>::uninit();
        // SAFETY: tcgetattr initializes original on success; stdin may be a pipe.
        unsafe {
            if libc::tcgetattr(0, original.as_mut_ptr()) != 0 {
                return Self(None);
            }
            let original = original.assume_init();
            let mut raw = original;
            raw.c_lflag &= !(libc::ICANON | libc::ECHO);
            raw.c_cc[libc::VMIN] = 1;
            raw.c_cc[libc::VTIME] = 0;
            if libc::tcsetattr(0, libc::TCSANOW, &raw) == 0 {
                Self(Some(original))
            } else {
                Self(None)
            }
        }
    }
}
#[cfg(unix)]
impl Drop for MessageInputMode {
    fn drop(&mut self) {
        if let Some(original) = &self.0 {
            // SAFETY: original was obtained successfully from stdin before entering this scope.
            unsafe {
                libc::tcsetattr(0, libc::TCSANOW, original);
            }
        }
    }
}

#[cfg(unix)]
fn wait_subscribed(session: &mut Session, config: &Config) -> io::Result<()> {
    let _mode = MessageInputMode::new();
    let show = !matches!(mode(config), OutputMode::Raw)
        && (redis_cli_rs::stdio::stdout().is_terminal() || std::env::var_os("FAKETTY").is_some());
    while session.subscribed {
        while let Some(reply) = session.buffered_reply()? {
            emit(&reply, config, &[])?;
            update_subscriptions(session, &reply);
        }
        if show {
            redis_cli_rs::cli_print!(
                "Reading messages... (press Ctrl-C to quit or any key to type command)\r"
            );
            redis_cli_rs::stdio::stdout().flush()?;
        }
        let mut events = [
            libc::pollfd {
                fd: session.raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        // SAFETY: events is an initialized two-element pollfd array.
        let result = unsafe { libc::poll(events.as_mut_ptr(), 2, 5000) };
        if show {
            redis_cli_rs::cli_print!("\x1b[K");
            redis_cli_rs::stdio::stdout().flush()?;
        }
        if result < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if events[0].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            let reply = session.read()?;
            emit(&reply, config, &[])?;
            update_subscriptions(session, &reply);
        } else if events[1].revents & (libc::POLLIN | libc::POLLHUP) != 0 {
            return Ok(());
        }
    }
    Ok(())
}

// Pinned redis-cli.c cliReadReply mutates a C-string using literal spaces
// and its last colon. Missing separators are upstream NULL-pointer UB; safely
// declining those inputs remains an explicit held divergence.
fn redirect(error: &[u8], previous_host: &[u8]) -> Option<(i32, Vec<u8>, i32, bool)> {
    let error = c_string(error);
    let first = error.iter().position(|&b| b == b' ')?;
    let second = first + 1 + error[first + 1..].iter().position(|&b| b == b' ')?;
    let endpoint = &error[second + 1..];
    let colon = endpoint.iter().rposition(|&b| b == b':')?;
    let host = if colon == 0 {
        c_string(previous_host)
    } else {
        &endpoint[..colon]
    };
    Some((
        args::atoi(&error[first + 1..second]),
        host.to_vec(),
        args::atoi(&endpoint[colon + 1..]),
        error.starts_with(b"ASK "),
    ))
}

fn redirect_message(slot: i32, host: &[u8], port: i32) -> Vec<u8> {
    let mut message = format!("-> Redirected to slot [{slot}] located at ").into_bytes();
    message.extend_from_slice(host);
    message.extend_from_slice(format!(":{port}\n").as_bytes());
    message
}

fn dotfile(env: &str, name: &str) -> Option<std::path::PathBuf> {
    if let Some(value) = std::env::var_os(env) {
        return Some(value.into());
    }
    std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(name))
}
fn prompt_text(config: &Config, session: Option<&Session>) -> Vec<u8> {
    let Some(session) = session else {
        return b"not connected> ".to_vec();
    };
    if session.debugger.active && session.debugger.file_prompt {
        return b"lua debugger> ".to_vec();
    }
    let mut prompt = if let Some(socket) = &config.socket_bytes {
        [b"redis ".as_slice(), socket].concat()
    } else {
        [
            config.host_bytes.as_slice(),
            format!(":{}", config.port).as_bytes(),
        ]
        .concat()
    };
    if session.selected_db != 0 {
        prompt.extend_from_slice(format!("[{}]", session.selected_db).as_bytes());
    }
    if session.in_multi {
        prompt.extend_from_slice(b"(TX)");
    }
    if session.subscribed {
        prompt.extend_from_slice(b"(subscribed mode)");
    }
    prompt.extend_from_slice(b"> ");
    prompt
}
fn preference(command: &[Vec<u8>], hints: &mut bool, interactive: bool) -> Vec<u8> {
    if command.is_empty() {
        return Vec::new();
    }
    let prefix = if interactive {
        b"".as_slice()
    } else {
        b".redisclirc: ".as_slice()
    };
    if equal(&command[0], b":SET") && command.len() >= 2 {
        if equal(&command[1], b"HINTS") {
            *hints = true;
            Vec::new()
        } else if equal(&command[1], b"NOHINTS") {
            *hints = false;
            Vec::new()
        } else {
            [
                prefix,
                b"unknown redis-cli preference '",
                c_string(&command[1]),
                b"'\n",
            ]
            .concat()
        }
    } else {
        [
            prefix,
            b"unknown redis-cli internal command '",
            c_string(&command[0]),
            b"'\n",
        ]
        .concat()
    }
}
fn sensitive_command(command: &[Vec<u8>]) -> bool {
    let Some(name) = command.first() else {
        return false;
    };
    if equal(name, b"AUTH") {
        return true;
    }
    if equal(name, b"ACL")
        && command.get(1).is_some_and(|sub| {
            [b"DELUSER".as_slice(), b"SETUSER", b"GETUSER"]
                .iter()
                .any(|v| equal(sub, v))
        })
    {
        return true;
    }
    if equal(name, b"CONFIG") && command.get(1).is_some_and(|sub| equal(sub, b"SET")) {
        return command.iter().skip(2).step_by(2).any(|arg| {
            [
                b"masterauth".as_slice(),
                b"masteruser",
                b"tls-key-file-pass",
                b"requirepass",
            ]
            .iter()
            .any(|v| equal(arg, v))
        });
    }
    if equal(name, b"HELLO") {
        return command.iter().skip(2).any(|arg| equal(arg, b"AUTH"));
    }
    if equal(name, b"MIGRATE") {
        return command
            .iter()
            .skip(6)
            .any(|arg| equal(arg, b"AUTH") || equal(arg, b"AUTH2"));
    }
    if equal(name, b"SENTINEL") && command.len() > 4 {
        return (equal(&command[1], b"CONFIG")
            && equal(&command[2], b"SET")
            && [b"sentinel-pass".as_slice(), b"sentinel-user"]
                .iter()
                .any(|v| equal(&command[3], v)))
            || (equal(&command[1], b"SET")
                && [b"auth-pass".as_slice(), b"auth-user"]
                    .iter()
                    .any(|v| equal(&command[3], v)));
    }
    false
}

fn reconnect_config(config: &Config, negotiated_resp3: bool) -> Config {
    let mut reconnect = config.clone();
    if negotiated_resp3 && !config.resp3 {
        reconnect.resp3 = true;
    }
    reconnect
}

fn repl(config: Config) -> io::Result<u8> {
    #[cfg(unix)]
    // SAFETY: handler uses atomics and socket shutdown/_exit only.
    unsafe {
        libc::signal(
            libc::SIGINT,
            interactive_interrupt as *const () as libc::sighandler_t,
        );
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
    let mut session = connect(&config, false)?;
    if let Some(session) = &mut session {
        initialize(session, &config)?;
    }
    repl_session(config, session)
}

fn flushed_repl_message(message: &[u8], output: &mut impl Write) -> io::Result<()> {
    output.write_all(message)?;
    output.flush()
}

fn repl_session(mut config: Config, mut session: Option<Session>) -> io::Result<u8> {
    let history = io::stdin().is_terminal() || std::env::var_os("FAKETTY_WITH_PROMPT").is_some();
    let mut help = if io::stdin().is_terminal()
        && !session
            .as_ref()
            .is_some_and(|active| active.debugger.active)
    {
        load_help(session.as_mut())
    } else {
        Help::default()
    };
    let mut negotiated_resp3 = false;
    let mut help_loaded = io::stdin().is_terminal()
        && !session
            .as_ref()
            .is_some_and(|active| active.debugger.active);
    let mut editor = Editor::new();
    let mut hints_enabled = true;
    if history {
        editor.set_history_file(dotfile("REDISCLI_HISTFILE", ".rediscli_history"));
        let _ = editor.load_history();
        if let Some(rc) = dotfile("REDISCLI_RCFILE", ".redisclirc")
            && let Ok(data) = std::fs::read(rc)
        {
            for line in data.split(|byte| *byte == b'\n') {
                if let Ok(command) = split_args(line)
                    && !command.is_empty()
                {
                    redis_cli_rs::stdio::stdout().write_all(&preference(
                        &command,
                        &mut hints_enabled,
                        false,
                    ))?;
                }
            }
        }
    }
    loop {
        let prompt = prompt_text(&config, session.as_ref());
        let line = match editor.read_line(&prompt, &mut |line| help.complete(line), &mut |line| {
            if hints_enabled { help.hint(line) } else { None }
        }) {
            Ok(Some(line)) => line,
            Ok(None) if session.as_ref().is_some_and(|active| active.subscribed) => {
                session = connect(&config, false)?;
                if let Some(active) = &mut session {
                    let _ = initialize(active, &config);
                }
                continue;
            }
            Ok(None) => break,
            Err(error) if error.raw_os_error() == Some(libc::EAGAIN) => break,
            Err(_) => break,
        };
        let debugging = session
            .as_ref()
            .is_some_and(|active| active.debugger.active);
        let mut command = match redis_cli_rs::debugger::split_line(&line, debugging) {
            Ok(command) => command,
            Err(_) => {
                flushed_repl_message(b"Invalid argument(s)\n", &mut redis_cli_rs::stdio::stdout())?;
                if history {
                    editor.add_history(&line, false);
                    let _ = editor.save_history();
                }
                continue;
            }
        };
        if command.is_empty() {
            continue;
        }
        config.repeat = 1;
        let skip = if command.len() > 1
            && let Some(repeat) = repeat_prefix(&command[0])
        {
            match repeat {
                Ok(repeat) => {
                    config.repeat = repeat;
                    1
                }
                Err(_) => {
                    redis_cli_rs::cli_println!("Invalid redis-cli repeat command option value.");
                    continue;
                }
            }
        } else {
            0
        };
        if history {
            let sensitive = sensitive_command(&command[skip..]);
            editor.add_history(&line, sensitive);
            if !sensitive {
                let _ = editor.save_history();
            }
        }
        if equal(&command[0], b"QUIT") || equal(&command[0], b"EXIT") {
            break;
        }
        if command[0].first() == Some(&b':') {
            redis_cli_rs::stdio::stdout().write_all(&preference(
                &command,
                &mut hints_enabled,
                true,
            ))?;
            continue;
        }
        if equal(&command[0], b"RESTART") {
            if config.eval.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "redis-cli restart",
                ));
            }
            flushed_repl_message(
                b"Use 'restart' only in Lua debugging mode.\n",
                &mut redis_cli_rs::stdio::stdout(),
            )?;
            continue;
        }
        if command.len() == 3 && equal(&command[0], b"CONNECT") {
            config.host = String::from_utf8_lossy(c_string(&command[1])).into_owned();
            config.host_bytes = c_string(&command[1]).to_vec();
            config.port = args::atoi(&command[2]);
            session = connect(&config, false)?;
            if let Some(active) = &mut session {
                let _ = initialize(active, &config);
            }
            continue;
        }
        if command.len() == 1 && equal(&command[0], b"CLEAR") {
            // linenoiseClearScreen writes directly to the descriptor, without
            // flushing other pending stdio output.
            let mut raw = io::stdout().lock();
            let _ = raw.write_all(b"\x1b[H\x1b[2J");
            let _ = raw.flush();
            continue;
        }
        if skip == 1 {
            command.remove(0);
        }
        if !debugging && let Some(help) = local_help(&command) {
            redis_cli_rs::stdio::stdout().write_all(help)?;
            continue;
        }
        if !debugging && (equal(&command[0], b"HELP") || equal(&command[0], b"?")) {
            if !help_loaded {
                help = load_help(session.as_mut());
                help_loaded = true;
            }
            redis_cli_rs::stdio::stdout().write_all(&help.help(&command[1..]))?;
            continue;
        }
        if session.is_none() {
            session = connect(&config, false)?;
            if let Some(active) = &mut session {
                let reconnect = reconnect_config(&config, negotiated_resp3);
                let _ = initialize(active, &reconnect);
            }
        }
        if let Some(active) = &mut session {
            #[cfg(unix)]
            if active.subscribed
                || is_subscription_command(&command[0])
                || equal(&command[0], b"MONITOR")
            {
                BLOCKING_FD.store(active.raw_fd(), std::sync::atomic::Ordering::Relaxed);
            }
            let result = execute(active, &mut config, &command, true);
            #[cfg(unix)]
            let result = result.and_then(|_| {
                if active.subscribed {
                    wait_subscribed(active, &config)?;
                }
                Ok(0)
            });
            #[cfg(not(unix))]
            let result = result.map(|_| 0);
            negotiated_resp3 = active.current_resp3;
            if !active.debugger.active
                && let Some(cached) = &active.help
            {
                help = cached.clone();
                help_loaded = true;
            }
            #[cfg(unix)]
            {
                BLOCKING_FD.store(-1, std::sync::atomic::Ordering::Relaxed);
                if CANCEL_BLOCKING.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    session = connect(&config, false)?;
                    if let Some(active) = &mut session {
                        let _ = initialize(active, &config);
                    }
                    continue;
                }
            }
            if let Err(error) = result {
                redis_cli_rs::cli_eprintln!("Error: {}", error_text(&error));
                session = None;
            }
        }
    }
    Ok(0)
}

fn repeat_delay_micros(seconds: f64) -> u32 {
    // redis-cli stores a truncated signed long before conversion to useconds_t.
    redis_cli_rs::input::interval_micros(seconds) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn standalone_exit_flushes_c_streams_and_keeps_status() {
        const CHILD: &str = "RCLI_TEST_STANDALONE_CRT_EXIT_CHILD";
        const PAYLOAD: &[u8] = b"pending standalone output\n\0\xff";
        if std::env::var_os(CHILD).is_some() {
            redis_cli_rs::stdio::stdout().write_all(PAYLOAD).unwrap();
            redis_cli_rs::stdio::stderr()
                .write_all(b"pending standalone stderr\n")
                .unwrap();
            finish_standalone_tool(Ok(37));
        }
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::standalone_exit_flushes_c_streams_and_keeps_status",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while child.try_wait().unwrap().is_none() {
            if std::time::Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("owned standalone exit child exceeded its deadline");
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(37));
        // libtest can also emit its own progress text around the child call.
        assert_eq!(
            output
                .stdout
                .windows(PAYLOAD.len())
                .filter(|bytes| *bytes == PAYLOAD)
                .count(),
            1,
            "{:?}",
            output.stdout
        );
        assert_eq!(output.stderr, b"pending standalone stderr\n");
    }

    #[test]
    fn missing_hint_file_does_not_initialize_metadata() {
        let result = open_hint_file_then(b"/dev/null/missing-hint-file", || {
            panic!("metadata initialized before fopen failed")
        });
        assert!(result.is_err());
    }

    #[test]
    fn hint_file_read_error_is_an_empty_fgets_suite() {
        struct Failed;
        impl std::io::Read for Failed {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::from_raw_os_error(libc::EISDIR))
            }
        }
        assert!(hint_file_bytes(&mut Failed).is_empty());
    }

    #[test]
    fn exit_error_diagnostic_uses_c_string_bytes() {
        let mut output = Vec::new();
        write_exit_error(b"ERR \xff\0hidden", &mut output).unwrap();
        assert_eq!(output, b"ERR \xff\n");
    }
    #[test]
    fn repeat_delay_uses_truncated_wrapping_c_microseconds() {
        assert_eq!(repeat_delay_micros(4294.967296), 0);
        assert_eq!(repeat_delay_micros(0.0000009), 0);
        assert_eq!(repeat_delay_micros(0.0000019), 1);
        assert_eq!(repeat_delay_micros(-4294.967296), 0);
    }
    // Pinned redis-cli.c cliGetServerVersionFromContext: missing key returns
    // NULL; command ERROR/EOF returns sdsempty. Original reference fixture JSON
    // artifacts/help-info-before-review/info-missing-version/reference.json
    // SHA256 dc98a0ad9fdd8e026ffedc5317ec06a52bc32d587023962194b14b823e449ed9.
    #[test]
    fn local_repl_diagnostic_flushes_before_the_next_input_read() {
        #[derive(Default)]
        struct Output {
            bytes: Vec<u8>,
            flushes: usize,
        }
        impl Write for Output {
            fn write(&mut self, value: &[u8]) -> io::Result<usize> {
                self.bytes.extend_from_slice(value);
                Ok(value.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                self.flushes += 1;
                Ok(())
            }
        }
        let mut out = Output::default();
        flushed_repl_message(b"Invalid argument(s)\n", &mut out).unwrap();
        assert_eq!(out.bytes, b"Invalid argument(s)\n");
        assert_eq!(out.flushes, 1);
    }
    #[test]
    fn connected_info_error_and_missing_key_have_distinct_versions() {
        assert_eq!(
            connected_server_version(&Reply::Error(b"NOPERM".to_vec())),
            Some(vec![])
        );
        assert_eq!(
            connected_server_version(&Reply::Bulk(b"missing key".to_vec())),
            None
        );
    }
    #[test]
    fn null_command_docs_is_empty_help_without_legacy_queries() {
        assert!(docs_requires_legacy_help(&Reply::Error(
            b"ERR unsupported".to_vec()
        )));
        assert!(!docs_requires_legacy_help(&Reply::Nil));
        assert!(!docs_requires_legacy_help(&Reply::Simple(b"OK".to_vec())));
        assert!(!docs_requires_legacy_help(&Reply::Array(vec![])));
    }
    #[test]
    fn info_version_requires_source_delimiters_and_truncates_at_c_nul() {
        assert_eq!(
            info_version(b"# Server\r\nredis_version:7.2.0\r\n"),
            Some(b"7.2.0".to_vec())
        );
        assert!(info_version(b"redis_version:7.2.0\r\n").is_none());
        assert!(info_version(b"x\0\nredis_version:7.2.0\r\n").is_none());
    }
    #[test]
    fn combined_mode_flags_follow_pinned_main_dispatch_priority() {
        let mut config = Config {
            scan: true,
            ..Config::default()
        };
        config.analysis.bigkeys = true;
        assert_eq!(selected_tool(&config), Some(Tool::Analysis));
        config.extra.stat = true;
        assert_eq!(selected_tool(&config), Some(Tool::Analysis));
        config.extra.latency_dist = true;
        assert_eq!(selected_tool(&config), Some(Tool::Extra));
        config.latency = true;
        assert_eq!(selected_tool(&config), Some(Tool::Latency));
    }
    #[test]
    fn negotiated_upgrade_is_restored_without_latching_a_later_downgrade() {
        let config = Config::default();
        assert!(reconnect_config(&config, true).resp3);
        assert!(!reconnect_config(&config, false).resp3);
        let configured = Config {
            resp3: true,
            ..Config::default()
        };
        assert!(reconnect_config(&configured, false).resp3);
    }
    #[test]
    fn preference_commands_are_local_and_match_unknown_diagnostics() {
        let mut hints = true;
        assert!(preference(&[b":set".to_vec(), b"nohints".to_vec()], &mut hints, true).is_empty());
        assert!(!hints);
        assert_eq!(
            preference(&[b":set".to_vec(), b"invalid".to_vec()], &mut hints, false),
            b".redisclirc: unknown redis-cli preference 'invalid'\n"
        );
    }
    #[test]
    fn bare_help_and_question_mark_are_local_commands() {
        assert_eq!(
            local_help(&[b"HELP".to_vec()]),
            Some(include_bytes!("../data/repl-help.txt").as_slice())
        );
        assert!(local_help(&[b"?".to_vec()]).is_some());
        assert!(local_help(&[b"HELP".to_vec(), b"GET".to_vec()]).is_none());
    }
    #[test]
    fn quiet_initial_probe_does_not_add_stderr_to_input_errors() {
        let error = io::Error::from(io::ErrorKind::ConnectionRefused);
        assert!(connection_diagnostic(&Config::default(), &error, true).is_empty());
    }
    #[test]
    fn raw_custom_separators_distinguish_elements_from_commands() {
        let config = Config {
            output: Some("raw".into()),
            delimiter: b"|".to_vec(),
            bulk_delimiter: b"END".to_vec(),
            ..Config::default()
        };
        let reply = Reply::Array(vec![Reply::Bulk(b"a".to_vec()), Reply::Bulk(b"b".to_vec())]);
        assert_eq!(
            rendered(&reply, &config, &[b"MGET".to_vec()]).unwrap(),
            b"a|bEND"
        );
    }
    #[test]
    fn moved_empty_endpoint_preserves_previous_host() {
        assert_eq!(
            redirect(b"MOVED 42 :6380", b"localhost"),
            Some((42, b"localhost".to_vec(), 6380, false))
        );
    }
    // Pinned redis-cli.c cliReadReply first/second literal space and atoi.
    #[test]
    fn redirect_numeric_prefixes_are_not_strict_rust_numbers() {
        assert_eq!(
            redirect(b"MOVED 00042tail 127.0.0.1:6380suffix", b"localhost"),
            Some((42, b"127.0.0.1".to_vec(), 6380, false))
        );
        assert_eq!(
            redirect(b"MOVED 42 \xff:6380", b"localhost"),
            Some((42, vec![0xff], 6380, false))
        );
    }

    #[test]
    fn redirect_uses_literal_spaces_last_colon_and_c_string_bytes() {
        for (input, expected) in [
            (
                &b"MOVED  127.0.0.1:20001"[..],
                (0, b"127.0.0.1".to_vec(), 20001, false),
            ),
            (
                b"MOVED -0002tail :+20001suffix",
                (-2, vec![0xff], 20001, false),
            ),
            (
                b"MOVED 42 127.0.0.1:20001 ignored:1",
                (42, b"127.0.0.1:20001 ignored".to_vec(), 1, false),
            ),
            (b"ASK +42tail [::1]:-1", (42, b"[::1]".to_vec(), -1, true)),
            (
                b"MOVED 42 \xff:20001tail\0 ignored:99",
                (42, vec![0xff], 20001, false),
            ),
        ] {
            assert_eq!(redirect(input, &[0xff]), Some(expected));
        }
        for input in [
            &b"MOVED 42"[..],
            b"MOVED 42 nowhere",
            b"MOVED 42\t127.0.0.1:20001",
        ] {
            // Source NULL-pointer UB stays an explicitly held safe divergence.
            assert_eq!(redirect(input, b"old"), None);
        }
        assert_eq!(
            redirect_message(-2, &[0xff, b' ', b'x'], -1),
            b"-> Redirected to slot [-2] located at \xff x:-1\n"
        );
    }

    #[test]
    fn handshake_server_errors_return_failed_connection_status() {
        use std::io::BufReader;
        use std::net::TcpListener;
        for stage in 0..5 {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let mut config = Config {
                port: i32::from(listener.local_addr().unwrap().port()),
                ..Config::default()
            };
            let expected = match stage {
                0 => {
                    config.auth = Some(b"pw".to_vec());
                    vec![b"AUTH".to_vec(), b"pw".to_vec()]
                }
                1 => {
                    config.db = 2;
                    vec![b"SELECT".to_vec(), b"2".to_vec()]
                }
                2 => {
                    config.resp3 = true;
                    config.resp3_explicit = true;
                    vec![b"HELLO".to_vec(), b"3".to_vec()]
                }
                3 => {
                    config.client_name = Some(b"x".to_vec());
                    vec![b"CLIENT".to_vec(), b"SETNAME".to_vec(), b"x".to_vec()]
                }
                _ => {
                    config.resp3 = true;
                    vec![b"HELLO".to_vec(), b"3".to_vec()]
                }
            };
            let worker = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                assert_eq!(
                    redis_cli_rs::resp::read_reply(&mut reader).unwrap(),
                    Reply::Array(expected.into_iter().map(Reply::Bulk).collect())
                );
                stream.write_all(b"-ERR fail\r\n").unwrap();
            });
            let mut session = Session::connect(&config).unwrap();
            assert_eq!(
                initialize_inner(&mut session, &config).unwrap(),
                stage == 4,
                "stage {stage}"
            );
            if stage == 2 || stage == 4 {
                assert!(session.current_resp3);
            }
            worker.join().unwrap();
        }
    }
    #[test]
    fn rejected_asking_does_not_authorize_the_redirected_command() {
        let mut errors = Vec::new();
        assert!(!asking_reply(Ok(Reply::Error(b"NOPERM \xff".to_vec())), &mut errors).unwrap());
        assert_eq!(errors, b"ASKING failed: NOPERM \xff\nError: \n");
        errors.clear();
        assert!(asking_reply(Err(io::ErrorKind::UnexpectedEof.into()), &mut errors).is_err());
        assert_eq!(errors, b"\nI/O error\n");
    }
    #[test]
    fn source_redirect_preserves_ipv6_brackets_as_hostname_bytes() {
        assert_eq!(
            redirect(b"ASK 42 [::1]:6380", b"localhost"),
            Some((42, b"[::1]".to_vec(), 6380, true))
        );
    }
    #[test]
    fn malformed_redirect_does_not_panic() {
        assert_eq!(redirect(b"MOVED bad", b"localhost"), None);
    }
    #[test]
    fn special_command_output_applies_only_to_matching_subcommands() {
        assert!(verbatim(&[b"CLUSTER".to_vec(), b"NODES".to_vec()]));
        assert!(!verbatim(&[b"CLUSTER".to_vec(), b"SLOTS".to_vec()]));
    }
}
