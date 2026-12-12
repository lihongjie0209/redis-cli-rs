//! Standalone CLI tools operating over a normal authenticated session.
use crate::args::Config;
use crate::input::c_string;
use crate::output::{OutputMode, try_format_reply};
use crate::resp::Reply;
use crate::session::{Session, error_text};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::Duration;
#[cfg(not(any(unix, windows)))]
use std::time::Instant;

pub fn path(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(c_string(bytes)))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(c_string(bytes)).into_owned())
    }
}

pub fn script_command(filename: &[u8], arguments: &[Vec<u8>]) -> io::Result<Vec<Vec<u8>>> {
    let mut file = std::fs::File::open(path(filename))?;
    let script = script_bytes(&mut file);
    Ok(eval_arguments(script, arguments))
}

fn script_bytes(reader: &mut impl Read) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut chunk = [0; 1024];
    // evalMode stops when fread returns zero, without checking ferror. Open
    // failures are still reported by script_command before this read loop.
    while let Ok(count) = reader.read(&mut chunk) {
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    bytes
}

fn eval_arguments(script: Vec<u8>, arguments: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let comma = arguments
        .iter()
        .position(|argument| c_string(argument) == b",");
    let keys = comma.unwrap_or(arguments.len());
    let mut command = vec![b"EVAL".to_vec(), script, keys.to_string().into_bytes()];
    for (index, argument) in arguments.iter().enumerate() {
        if Some(index) != comma {
            command.push(argument.clone());
        }
    }
    command
}

pub fn scan(session: &mut Session, config: &Config, standard: bool) -> io::Result<u8> {
    let guard = crate::key_analysis::InterruptGuard::new();
    let mut cursor = 0u64;
    loop {
        let mut command = vec![b"SCAN".to_vec(), cursor.to_string().into_bytes()];
        if let Some(pattern) = &config.pattern {
            command.extend([b"MATCH".to_vec(), pattern.clone()]);
        }
        command.extend([b"COUNT".to_vec(), config.count.to_string().into_bytes()]);
        let reply = match session.command(&command) {
            Ok(reply) => reply,
            Err(_) => {
                crate::cli_eprintln!("\nI/O error");
                return Ok(1);
            }
        };
        let keys = match scan_page(reply) {
            Ok((next, keys)) => {
                cursor = next;
                keys
            }
            Err(message) => {
                crate::stdio::stderr().write_all(&message)?;
                return Ok(1);
            }
        };
        for key in keys {
            if standard {
                let formatted =
                    try_format_reply(&Reply::Bulk(key), OutputMode::Standard, b"\n", b"\n")
                        .map_err(io::Error::other)?;
                crate::stdio::stdout().write_all(&formatted)?;
            } else {
                crate::stdio::stdout().write_all(c_string(&key))?;
                crate::stdio::stdout().write_all(b"\n")?;
            }
        }
        sleep_interval(config.interval);
        if cursor == 0 || guard.cancelled() {
            return Ok(0);
        }
    }
}

fn scan_page(reply: Reply) -> Result<(u64, Vec<Vec<u8>>), Vec<u8>> {
    let Reply::Array(mut entries) = reply else {
        return Err(match reply {
            Reply::Error(error) => [b"SCAN error: ".as_slice(), c_string(&error), b"\n"].concat(),
            _ => b"Non ARRAY response from SCAN!\n".to_vec(),
        });
    };
    if entries.len() != 2 {
        return Err(b"Invalid element count from SCAN!\n".to_vec());
    }
    let keys = entries.pop();
    let cursor = entries.pop();
    let (Some(Reply::Bulk(cursor)), Some(Reply::Array(keys))) = (cursor, keys) else {
        return Err(b"Invalid SCAN response types\n".to_vec());
    };
    let next = crate::key_analysis::scan_cursor(&cursor);
    let keys = keys
        .into_iter()
        .map(|key| match key {
            Reply::Bulk(bytes) => Ok(bytes),
            _ => Err(b"Invalid SCAN key type\n".to_vec()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((next, keys))
}

#[cfg(any(unix, windows))]
trait PipeIo {
    fn wait(&mut self, writable: bool) -> i32;
    fn read_buffer(&mut self) -> io::Result<()>;
    fn reply(&mut self) -> io::Result<Option<Reply>>;
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize>;
    fn last_error(&self) -> Option<io::Error>;
    fn stdin(&mut self, bytes: &mut [u8]) -> io::Result<usize>;
    fn seconds(&mut self) -> i64;
    fn magic(&mut self) -> [u8; 20];
}

#[cfg(unix)]
fn pipe_ready(result: i32, events: i16) -> i32 {
    if result != 1 {
        return result;
    }
    let mut mask = 0;
    if events & libc::POLLIN != 0 {
        mask |= 1;
    }
    // aeWait maps socket error/hangup to WRITABLE, never implicitly READABLE.
    if events & (libc::POLLOUT | libc::POLLERR | libc::POLLHUP) != 0 {
        mask |= 2;
    }
    mask
}

// winsock2.h WSAPOLLFD/WSAPoll; this is a standard ws2_32 API, not
// a cloned blocking transport or a private socket-layout dependency.
#[cfg(windows)]
mod windows_pipe {
    use std::os::windows::io::RawSocket;
    const POLLIN: i16 = 0x0300;
    const POLLOUT: i16 = 0x0010;
    const POLLERR: i16 = 0x0001;
    const POLLHUP: i16 = 0x0002;
    #[repr(C)]
    pub(super) struct PollFd {
        socket: usize,
        pub(super) events: i16,
        pub(super) revents: i16,
    }
    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn WSAPoll(events: *mut PollFd, count: u32, timeout: i32) -> i32;
    }
    pub(super) fn ready(result: i32, events: i16) -> i32 {
        if result != 1 {
            return result;
        }
        let mut mask = 0;
        if events & POLLIN != 0 {
            mask |= 1;
        }
        if events & (POLLOUT | POLLERR | POLLHUP) != 0 {
            mask |= 2;
        }
        mask
    }
    pub(super) fn wait(socket: RawSocket, writable: bool) -> i32 {
        let mut event = PollFd {
            socket: socket as usize,
            events: POLLIN | if writable { POLLOUT } else { 0 },
            revents: 0,
        };
        // SAFETY: the initialized record has the SDK layout; Session owns and
        // keeps the socket live for this borrowed, single-record poll.
        let result = unsafe { WSAPoll(&mut event, 1, 1000) };
        ready(result, event.revents)
    }
}

#[cfg(any(unix, windows))]
struct LivePipe<'a>(&'a mut Session);
#[cfg(any(unix, windows))]
impl PipeIo for LivePipe<'_> {
    #[cfg(unix)]
    fn wait(&mut self, writable: bool) -> i32 {
        let mut event = libc::pollfd {
            fd: self.0.raw_fd(),
            events: libc::POLLIN | if writable { libc::POLLOUT } else { 0 },
            revents: 0,
        };
        // SAFETY: event is initialized and the session owns this descriptor.
        let result = unsafe { libc::poll(&mut event, 1, 1000) };
        pipe_ready(result, event.revents)
    }
    #[cfg(windows)]
    fn wait(&mut self, writable: bool) -> i32 {
        windows_pipe::wait(self.0.raw_socket(), writable)
    }
    fn read_buffer(&mut self) -> io::Result<()> {
        self.0.read_buffer_once()
    }
    fn reply(&mut self) -> io::Result<Option<Reply>> {
        self.0.buffered_command_reply()
    }
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write_some(bytes)
    }
    fn last_error(&self) -> Option<io::Error> {
        self.0.last_error()
    }
    fn stdin(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        crate::input::read_stdin_chunk(bytes)
    }
    fn seconds(&mut self) -> i64 {
        // SAFETY: NULL requests no additional time_t output storage.
        unsafe { libc::time(std::ptr::null_mut()) as i64 }
    }
    fn magic(&mut self) -> [u8; 20] {
        let mut bytes = [0; 20];
        for byte in &mut bytes {
            // SAFETY: process-local C RNG, matching the source EOF sentinel.
            *byte = unsafe { libc::rand() as u8 };
        }
        bytes
    }
}

#[cfg(any(unix, windows))]
pub fn pipe(session: &mut Session, config: &Config) -> io::Result<u8> {
    // Source records the timeout epoch, seeds rand, then makes the socket nonblocking.
    // SAFETY: NULL requests no output storage; srand has no pointer arguments.
    let last_read = unsafe { libc::time(std::ptr::null_mut()) as i64 };
    // SAFETY: same process-local seed and timing as pipeMode.
    unsafe { libc::srand(libc::time(std::ptr::null_mut()) as u32) };
    if let Err(error) = session.set_nonblocking(true) {
        crate::cli_eprintln!(
            "Can't set the socket in non blocking mode: {}",
            error_text(&error)
        );
        return Ok(1);
    }
    let result = pipe_loop(
        &mut LivePipe(session),
        i64::from(config.pipe_timeout),
        last_read,
        &mut crate::stdio::stdout(),
        &mut crate::stdio::stderr(),
    );
    #[cfg(windows)]
    return finish_pipe_socket(session, result);
    #[cfg(not(windows))]
    result
}

#[cfg(windows)]
fn finish_pipe_socket(session: &mut Session, result: io::Result<u8>) -> io::Result<u8> {
    // Windows process teardown resets live sockets. Close only the owned TCP
    // inside any TLS wrapper, retaining the standalone no-close_notify policy.
    session.close_pipe_exit_socket();
    result
}

#[cfg(any(unix, windows))]
fn pipe_loop(
    io: &mut impl PipeIo,
    timeout: i64,
    mut last_read: i64,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<u8> {
    let (mut errors, mut replies) = (0i64, 0i64);
    let mut buffer = [0u8; 16384];
    let (mut length, mut position) = (0usize, 0usize);
    let (mut eof, mut done) = (false, false);
    let mut magic = [0u8; 20];
    while !done {
        let mask = io.wait(!eof || length != 0);
        if mask & 1 != 0 {
            let mut read_error = false;
            loop {
                if !read_error && io.read_buffer().is_err() {
                    read_error = true;
                }
                let reply = match io.reply() {
                    Ok(Some(reply)) => reply,
                    Ok(None) => break,
                    Err(_) => {
                        err.write_all(b"Error reading replies from server\n")?;
                        return Ok(1);
                    }
                };
                last_read = io.seconds();
                if let Reply::Error(error) = &reply {
                    err.write_all(c_string(error))?;
                    err.write_all(b"\n")?;
                    errors = errors.wrapping_add(1);
                } else if eof && matches!(&reply,Reply::Bulk(bytes) if bytes.as_slice()==magic) {
                    out.write_all(b"Last reply received from server.\n")?;
                    done = true;
                    replies = replies.wrapping_sub(1);
                }
                replies = replies.wrapping_add(1);
            }
            // A transport EOF is deliberately silent after draining complete replies.
            if read_error {
                return Ok(1);
            }
        }
        if mask & 2 != 0 {
            let mut written = 0usize;
            loop {
                if length != 0 {
                    // cliWriteConn forces EAGAIN for a nonblocking write failure;
                    // Session retains the original sticky error for the later branch.
                    let count = io.write(&buffer[position..position + length]).unwrap_or(0);
                    length -= count;
                    position += count;
                    written += count;
                    if length != 0 {
                        break;
                    }
                }
                if let Some(error) = io.last_error() {
                    writeln!(err, "Server I/O Error: {}", error_text(&error))?;
                    return Ok(1);
                }
                if length == 0 && !eof {
                    match io.stdin(&mut buffer) {
                        Ok(0) => {
                            eof = true;
                            magic = io.magic();
                            let mut echo = b"\r\n".to_vec();
                            crate::resp::write_command(
                                &mut echo,
                                &[b"ECHO".to_vec(), magic.to_vec()],
                            )?;
                            buffer[..echo.len()].copy_from_slice(&echo);
                            length = echo.len();
                            position = 0;
                            out.write_all(
                                b"All data transferred. Waiting for the last reply...\n",
                            )?;
                        }
                        Ok(count) => {
                            length = count;
                            position = 0;
                        }
                        Err(error) => {
                            writeln!(err, "Error reading from stdin: {}", error_text(&error))?;
                            return Ok(1);
                        }
                    }
                }
                if (length == 0 && eof) || written > 128 * 1024 {
                    break;
                }
            }
        }
        if eof && timeout > 0 && io.seconds() - last_read > timeout {
            writeln!(err, "No replies for {timeout} seconds: exiting.")?;
            errors = errors.wrapping_add(1);
            break;
        }
    }
    writeln!(out, "errors: {errors}, replies: {replies}")?;
    Ok(u8::from(errors != 0))
}

#[cfg(not(any(unix, windows)))]
pub fn pipe(session: &mut Session, config: &Config) -> io::Result<u8> {
    let mut writer = session.writer_clone()?;
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    // Match the reference's C PRNG byte generation; payload is deliberately opaque.
    let mut magic = vec![0; 20];
    // SAFETY: these C functions require no pointers; the CLI process generates one pipe marker.
    unsafe {
        libc::srand(libc::time(std::ptr::null_mut()) as u32);
        for byte in &mut magic {
            *byte = libc::rand() as u8;
        }
    }
    let marker = magic.clone();
    std::thread::spawn(move || {
        let result = (|| -> io::Result<()> {
            let mut input = io::stdin().lock();
            let mut chunk = [0; 16384];
            loop {
                let size = input.read(&mut chunk).map_err(|e| {
                    io::Error::other(format!("Error reading from stdin: {}", error_text(&e)))
                })?;
                if size == 0 {
                    break;
                }
                writer.write_all(&chunk[..size]).map_err(|e| {
                    io::Error::other(format!("Error writing to the server: {}", error_text(&e)))
                })?;
            }
            crate::cli_println!("All data transferred. Waiting for the last reply...");
            crate::stdio::stdout().flush()?;
            done_tx
                .send(Ok(()))
                .map_err(|_| io::Error::other("pipe reader closed"))?;
            writer.write_all(b"\r\n")?;
            crate::resp::write_command(&mut writer, &[b"ECHO".to_vec(), marker])?;
            writer.flush()
        })();
        if let Err(error) = result {
            let _ = done_tx.send(Err(error.to_string()));
        }
    });
    session.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut eof = false;
    let mut last_read = Instant::now();
    let mut replies = 0u64;
    let mut errors = 0u64;
    loop {
        while let Ok(result) = done_rx.try_recv() {
            match result {
                Ok(()) => eof = true,
                Err(message) => {
                    crate::cli_eprintln!("{message}");
                    return Ok(1);
                }
            }
        }
        match session.read() {
            Ok(Reply::Bulk(value)) if value == magic => {
                crate::cli_println!("Last reply received from server.");
                break;
            }
            Ok(reply) => {
                last_read = Instant::now();
                if let Reply::Error(error) = reply {
                    crate::stdio::stderr().write_all(c_string(&error))?;
                    crate::cli_eprintln!();
                    errors += 1;
                }
                replies += 1;
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(_) => {
                crate::cli_eprintln!("Error reading replies from server");
                return Ok(1);
            }
        }
        if eof
            && config.pipe_timeout > 0
            && last_read.elapsed().as_secs() > config.pipe_timeout as u64
        {
            crate::cli_eprintln!("No replies for {} seconds: exiting.", config.pipe_timeout);
            errors += 1;
            break;
        }
    }
    crate::cli_println!("errors: {errors}, replies: {replies}");
    Ok(u8::from(errors != 0))
}

fn sleep_interval(seconds: f64) {
    let micros = crate::input::interval_micros(seconds) as u32;
    if micros != 0 {
        crate::extra_diagnostics::pause(i64::from(micros));
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Replconf {
    Accepted,
    Unsupported,
    Failed,
}
fn replconf_reply(
    reply: io::Result<Reply>,
    key: &[u8],
    err: &mut impl Write,
) -> io::Result<Replconf> {
    let reply = match reply {
        Ok(reply) => reply,
        Err(_) => {
            err.write_all(b"\nI/O error\n")?;
            return Ok(Replconf::Failed);
        }
    };
    match reply {
        Reply::Error(error) => {
            err.write_all(
                &[
                    b"REPLCONF ".as_slice(),
                    key,
                    b" error: ",
                    c_string(&error),
                    b"\n",
                ]
                .concat(),
            )?;
            Ok(Replconf::Unsupported)
        }
        _ => Ok(Replconf::Accepted),
    }
}
fn replconf(session: &mut Session, key: &[u8], value: &[u8]) -> io::Result<Replconf> {
    crate::stdio::stderr()
        .write_all(&[b"sending REPLCONF ".as_slice(), key, b" ", value, b"\n"].concat())?;
    let result = replconf_reply(
        session.command(&[b"REPLCONF".to_vec(), key.to_vec(), value.to_vec()]),
        key,
        &mut crate::stdio::stderr(),
    )?;
    if result == Replconf::Failed {
        std::process::exit(1);
    }
    Ok(result)
}

fn rdb_started(filename: &[u8], length: Option<u64>) -> Vec<u8> {
    let mut result = match length {
        Some(n) => format!("SYNC sent to master, writing {n} bytes to '").into_bytes(),
        None => {
            b"SYNC sent to master, writing bytes of bulk transfer until EOF marker to '".to_vec()
        }
    };
    result.extend_from_slice(c_string(filename));
    result.extend_from_slice(b"'\n");
    result
}
fn rdb_finished(marker: bool, count: u64) -> Vec<u8> {
    if marker {
        format!("Transfer finished with success after {count} bytes\n").into_bytes()
    } else {
        b"Transfer finished with success.\n".to_vec()
    }
}
fn rdb_file_error(prefix: &[u8], filename: &[u8], error: &io::Error) -> Vec<u8> {
    [
        prefix,
        b" '",
        c_string(filename),
        b"': ",
        error_text(error).as_bytes(),
        b"\n",
    ]
    .concat()
}

pub fn download_rdb(session: &mut Session, config: &Config) -> io::Result<u8> {
    if replconf(session, b"capa", b"eof")? == Replconf::Failed {
        std::process::exit(1);
    }
    if replconf(session, b"rdb-only", b"1")? == Replconf::Failed {
        std::process::exit(1);
    }
    if config.functions_rdb {
        match replconf(session, b"rdb-filter-only", b"functions")? {
            Replconf::Accepted => {}
            Replconf::Failed => std::process::exit(1),
            Replconf::Unsupported => {
                crate::cli_eprintln!("Failed requesting functions only RDB from server, aborting");
                std::process::exit(1);
            }
        }
    }
    backup_rdb(session, config)
}

/// Transfer without CLI setup, as cluster backup's getRDB(node) does.
pub(crate) fn backup_rdb(session: &mut Session, config: &Config) -> io::Result<u8> {
    let filename = config.rdb.as_deref().unwrap_or(b"-");
    let header = match crate::replication::send_sync(session, true, &mut crate::stdio::stderr()) {
        Ok(header) => header,
        Err(error) => {
            crate::stdio::stderr().write_all(&error.0)?;
            std::process::exit(1);
        }
    };
    let length = header.length;
    // getRDB passes no full-mode output to sendSync, so CONTINUE's zero
    // return takes the same static zero-marker path as a numeric zero.
    let marker = header
        .marker
        .or_else(|| (!header.full_mode).then_some([0; 40]));
    crate::stdio::stderr().write_all(&rdb_started(filename, length))?;
    let mut file = if filename == b"-" {
        None
    } else {
        let mut options = std::fs::OpenOptions::new();
        options.create(true).write(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o644);
        }
        match options.open(path(filename)) {
            Ok(file) => Some(file),
            Err(error) => {
                crate::stdio::stderr().write_all(&rdb_file_error(
                    b"Error opening",
                    filename,
                    &error,
                ))?;
                std::process::exit(1);
            }
        }
    };
    let mut count = 0u64;
    let mut tail = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let needed = length
            .map(|n| (n - count).min(buffer.len() as u64) as usize)
            .unwrap_or(buffer.len());
        if needed == 0 {
            break;
        }
        let size = session.read_raw(&mut buffer[..needed]).unwrap_or(0);
        if size == 0 {
            crate::cli_eprintln!("I/O Error reading RDB payload from socket");
            std::process::exit(1);
        }
        count += size as u64;
        if !write_rdb(&mut file, &buffer[..size])? {
            std::process::exit(1);
        }
        if let Some(marker) = &marker {
            tail.extend_from_slice(&buffer[..size]);
            if tail.len() > marker.len() {
                tail.drain(..tail.len() - marker.len());
            }
            if tail.as_slice() == marker {
                count -= marker.len() as u64;
                break;
            }
        }
    }
    if let Some(file) = &file
        && marker.is_some()
        && let Err(error) = file.set_len(count)
    {
        crate::cli_eprintln!("ftruncate failed: {}.", error_text(&error));
    }
    crate::stdio::stderr().write_all(&rdb_finished(marker.is_some(), count))?;
    // Source frees the network context before potentially slow fsync.
    session.disconnect();
    if let Some(file) = &file
        && let Err(error) = file.sync_all()
    {
        crate::stdio::stderr().write_all(&rdb_file_error(b"Fail to fsync", filename, &error))?;
        std::process::exit(1);
    }
    #[cfg(unix)]
    if file.is_none() {
        // Source getRDB closes fd1 for --rdb -, without fclose(stdout).
        // Any pending stdio data therefore has the same failed final flush.
        unsafe {
            libc::close(1);
        }
    }
    Ok(0)
}

fn write_rdb(file: &mut Option<std::fs::File>, bytes: &[u8]) -> io::Result<bool> {
    let result = if let Some(file) = file {
        file.write(bytes)
    } else {
        #[cfg(unix)]
        {
            // SAFETY: stdout is borrowed, and bytes is readable for its length.
            let n = unsafe { libc::write(1, bytes.as_ptr().cast(), bytes.len()) };
            if n < 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(n as usize)
            }
        }
        #[cfg(not(unix))]
        {
            io::stdout().write(bytes)
        }
    };
    match result {
        Ok(size) if size == bytes.len() => Ok(true),
        other => {
            let message = match other {
                Err(error) => error_text(&error),
                _ => "short write".to_owned(),
            };
            writeln!(
                crate::stdio::stderr(),
                "Error writing data to file: {message}"
            )?;
            Ok(false)
        }
    }
}
/// Consume the replication snapshot then display the master's command stream.
pub fn replica(session: &mut Session, setup: bool, send_sync: bool) -> io::Result<u8> {
    if setup {
        if replconf(session, b"capa", b"eof")? == Replconf::Failed {
            return Ok(1);
        }
        if replconf(session, b"rdb-filter-only", b"")? == Replconf::Failed {
            return Ok(1);
        }
    }
    let header =
        match crate::replication::send_sync(session, send_sync, &mut crate::stdio::stderr()) {
            Ok(header) => header,
            Err(error) => {
                crate::stdio::stderr().write_all(&error.0)?;
                return Ok(1);
            }
        };
    let partial = !header.full_mode;
    let length = if partial { Some(0) } else { header.length };
    let marker = header.marker;
    let kind = if partial {
        "Partial resync"
    } else {
        "Full resync"
    };
    if partial {
        crate::cli_eprintln!("{kind} with master...");
    } else if marker.is_some() {
        crate::cli_eprintln!(
            "{kind} with master, discarding bytes of bulk transfer until EOF marker..."
        );
    } else {
        crate::cli_eprintln!(
            "{kind} with master, discarding {} bytes of bulk transfer...",
            length.unwrap_or(0)
        );
    }
    let mut count = 0u64;
    let mut tail = Vec::new();
    let mut buffer = [0; 1024];
    loop {
        let needed = length
            .map(|n| (n - count).min(buffer.len() as u64) as usize)
            .unwrap_or(buffer.len());
        if needed == 0 {
            break;
        }
        let size = session.read_raw(&mut buffer[..needed])?;
        if size == 0 {
            crate::cli_eprintln!("Error reading RDB payload while {kind}ing");
            return Ok(1);
        }
        count += size as u64;
        if let Some(marker) = &marker {
            tail.extend_from_slice(&buffer[..size]);
            if tail.ends_with(marker.as_slice()) {
                break;
            }
            if tail.len() > marker.len() {
                tail.drain(..tail.len() - marker.len());
            }
        }
    }
    if marker.is_some() {
        crate::cli_eprintln!("{kind} done after {count} bytes. Logging commands from master.");
        std::thread::sleep(Duration::from_secs(1));
        if replconf(session, b"ACK", b"0")? == Replconf::Failed {
            return Ok(1);
        }
    } else {
        crate::cli_eprintln!("{kind} done. Logging commands from master.");
    }
    loop {
        let reply = session.read()?;
        let bytes =
            try_format_reply(&reply, OutputMode::Csv, b"\n", b"\n").map_err(io::Error::other)?;
        crate::stdio::stdout().write_all(&bytes)?;
        crate::stdio::stdout().flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eval_file_read_error_preserves_bytes_already_read() {
        struct ReadError {
            remaining: &'static [u8],
        }
        impl Read for ReadError {
            fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
                if self.remaining.is_empty() {
                    return Err(io::Error::other("read failed"));
                }
                let count = output.len().min(self.remaining.len());
                output[..count].copy_from_slice(&self.remaining[..count]);
                self.remaining = &self.remaining[count..];
                Ok(count)
            }
        }
        // evalMode appends successful fread results and ignores ferror.
        assert_eq!(
            script_bytes(&mut ReadError {
                remaining: b"return 1\0\xff"
            }),
            b"return 1\0\xff"
        );
        assert!(script_bytes(&mut ReadError { remaining: b"" }).is_empty());
    }
    #[test]
    fn eval_key_separator_preserves_remaining_commas_and_binary_script() {
        assert_eq!(
            eval_arguments(
                b"return '\0'".to_vec(),
                &[
                    b"key".to_vec(),
                    b",".to_vec(),
                    b"arg".to_vec(),
                    b",".to_vec()
                ]
            ),
            vec![
                b"EVAL".to_vec(),
                b"return '\0'".to_vec(),
                b"1".to_vec(),
                b"key".to_vec(),
                b"arg".to_vec(),
                b",".to_vec()
            ]
        );
    }
    #[test]
    fn scan_page_preserves_binary_keys_and_next_cursor() {
        assert_eq!(
            scan_page(Reply::Array(vec![
                Reply::Bulk(b"12".to_vec()),
                Reply::Array(vec![Reply::Bulk(b"a\0b".to_vec())])
            ]))
            .unwrap(),
            (12, vec![b"a\0b".to_vec()])
        );
    }
    #[test]
    fn replconf_eof_uses_upstream_io_diagnostic_and_fatal_status() {
        let mut errors = Vec::new();
        assert_eq!(
            replconf_reply(
                Err(io::ErrorKind::UnexpectedEof.into()),
                b"capa",
                &mut errors
            )
            .unwrap(),
            Replconf::Failed
        );
        assert_eq!(errors, b"\nI/O error\n");
    }
    #[test]
    fn rdb_fixed_length_and_marker_diagnostics_preserve_filename_bytes() {
        assert_eq!(
            rdb_started(b"dump-\xff.rdb", Some(3)),
            b"SYNC sent to master, writing 3 bytes to 'dump-\xff.rdb'\n"
        );
        assert_eq!(rdb_finished(false, 3), b"Transfer finished with success.\n");
        assert_eq!(
            rdb_finished(true, 3),
            b"Transfer finished with success after 3 bytes\n"
        );
    }
    #[test]
    fn scan_cursor_accepts_c_unsigned_prefixes() {
        for (cursor, expected) in [
            (b"12tail".as_slice(), 12),
            (b"\x0b +12tail", 12),
            (b"-1tail", u64::MAX),
        ] {
            let page = Reply::Array(vec![Reply::Bulk(cursor.to_vec()), Reply::Array(vec![])]);
            assert_eq!(scan_page(page).unwrap().0, expected);
        }
    }
    #[test]
    fn scan_server_diagnostic_is_not_normal_reply_output() {
        assert_eq!(
            scan_page(Reply::Error(b"NOPERM denied".to_vec())).unwrap_err(),
            b"SCAN error: NOPERM denied\n"
        );
    }
}

#[cfg(all(test, any(unix, windows)))]
mod pipe_source_tests {
    use super::*;
    use std::collections::VecDeque;
    struct Fake {
        ready: VecDeque<i32>,
        replies: VecDeque<io::Result<Option<Reply>>>,
        input: VecDeque<Vec<u8>>,
        events: Vec<&'static str>,
        writes: Vec<Vec<u8>>,
        seconds: i64,
    }
    impl PipeIo for Fake {
        fn wait(&mut self, writable: bool) -> i32 {
            assert!(writable || self.input.is_empty());
            self.events.push("wait");
            self.ready.pop_front().expect("unexpected poll")
        }
        fn read_buffer(&mut self) -> io::Result<()> {
            self.events.push("read");
            Err(io::ErrorKind::UnexpectedEof.into())
        }
        fn reply(&mut self) -> io::Result<Option<Reply>> {
            self.events.push("reply");
            self.replies.pop_front().unwrap_or(Ok(None))
        }
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.events.push("write");
            self.writes.push(bytes.to_vec());
            Ok(bytes.len())
        }
        fn last_error(&self) -> Option<io::Error> {
            None
        }
        fn stdin(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            self.events.push("stdin");
            let data = self.input.pop_front().unwrap_or_default();
            bytes[..data.len()].copy_from_slice(&data);
            Ok(data.len())
        }
        fn seconds(&mut self) -> i64 {
            self.seconds += 1;
            self.seconds
        }
        fn magic(&mut self) -> [u8; 20] {
            [42; 20]
        }
    }
    fn fake(ready: &[i32]) -> Fake {
        Fake {
            ready: ready.iter().copied().collect(),
            replies: VecDeque::new(),
            input: VecDeque::new(),
            events: Vec::new(),
            writes: Vec::new(),
            seconds: 0,
        }
    }
    #[cfg(unix)]
    #[test]
    fn source_poll_error_and_hangup_are_writable_only() {
        assert_eq!(pipe_ready(1, libc::POLLERR | libc::POLLHUP), 2);
        assert_eq!(pipe_ready(1, libc::POLLIN | libc::POLLHUP), 3);
        assert_eq!(pipe_ready(0, libc::POLLIN), 0);
        assert_eq!(pipe_ready(-1, 0), -1);
    }
    #[test]
    fn source_readable_first_drains_buffered_replies_after_transport_failure_silently() {
        let mut io = fake(&[3]);
        io.replies = VecDeque::from([
            Ok(Some(Reply::Error(b"ERR \xff\0hidden".to_vec()))),
            Ok(Some(Reply::Simple(b"OK".to_vec()))),
            Ok(None),
        ]);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(pipe_loop(&mut io, 0, 0, &mut out, &mut err).unwrap(), 1);
        assert_eq!(io.events, ["wait", "read", "reply", "reply", "reply"]);
        assert!(io.writes.is_empty());
        assert!(out.is_empty());
        assert_eq!(err, b"ERR \xff\n");
    }
    #[test]
    fn source_parser_failure_has_diagnostic_unlike_transport_eof() {
        let mut io = fake(&[1]);
        io.replies.push_back(Err(io::ErrorKind::InvalidData.into()));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(pipe_loop(&mut io, 0, 0, &mut out, &mut err).unwrap(), 1);
        assert_eq!(err, b"Error reading replies from server\n");
        assert!(out.is_empty());
    }
    #[test]
    fn source_writable_loop_blocks_on_stdin_and_sends_echo_before_next_poll() {
        let mut io = fake(&[2, 1]);
        io.input = VecDeque::from([b"first".to_vec(), b"second".to_vec(), Vec::new()]);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(pipe_loop(&mut io, 0, 0, &mut out, &mut err).unwrap(), 1);
        assert_eq!(
            &io.events[..8],
            [
                "wait", "stdin", "write", "stdin", "write", "stdin", "write", "wait"
            ]
        );
        assert_eq!(&io.writes[..2], [b"first".to_vec(), b"second".to_vec()]);
        assert_eq!(
            io.writes[2],
            [
                b"\r\n*2\r\n$4\r\nECHO\r\n$20\r\n".as_slice(),
                &[42; 20],
                b"\r\n"
            ]
            .concat()
        );
        assert_eq!(
            out,
            b"All data transferred. Waiting for the last reply...\n"
        );
        assert!(err.is_empty());
    }
    #[test]
    fn source_budget_is_strict_greater_and_wallclock_timeout_is_strict() {
        let mut io = fake(&[2, 1]);
        io.input = VecDeque::from(vec![vec![b'x'; 16384]; 12]);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(pipe_loop(&mut io, 0, 0, &mut out, &mut err).unwrap(), 1);
        assert_eq!(io.writes.len(), 9);
        assert_eq!(io.events.iter().filter(|v| **v == "stdin").count(), 10);
        let mut io = fake(&[2, 0, 0]);
        assert_eq!(pipe_loop(&mut io, 2, 0, &mut out, &mut err).unwrap(), 1);
        assert!(err.ends_with(b"No replies for 2 seconds: exiting.\n"));
        assert!(out.ends_with(b"errors: 1, replies: 0\n"));
    }
}

#[cfg(all(test, windows))]
mod windows_pipe_port_regressions {
    use super::windows_pipe::{PollFd, ready};
    use super::{Config, Session};

    #[test]
    fn winsock_ready_masks_match_source_read_first_contract() {
        assert_eq!(ready(1, 0x0300), 1);
        assert_eq!(ready(1, 0x0010), 2);
        assert_eq!(ready(1, 0x0001 | 0x0002), 2);
        assert_eq!(ready(1, 0x0100 | 0x0002), 3);
        assert_eq!(ready(1, 0x0004), 0);
        assert_eq!(ready(0, 0x0313), 0);
        assert_eq!(ready(-1, 0), -1);
    }
    #[test]
    fn wsapoll_record_uses_socket_word_and_two_signed_shorts() {
        assert_eq!(
            std::mem::size_of::<PollFd>(),
            2 * std::mem::size_of::<usize>()
        );
        assert_eq!(
            std::mem::align_of::<PollFd>(),
            std::mem::align_of::<usize>()
        );
        assert_eq!(
            std::mem::offset_of!(PollFd, events),
            std::mem::size_of::<usize>()
        );
        assert_eq!(
            std::mem::offset_of!(PollFd, revents),
            std::mem::size_of::<usize>() + 2
        );
    }
    #[test]
    fn plain_pipe_finish_preserves_status_and_error() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut session = Session::connect(&Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            connect_timeout: 0.5,
            ..Config::default()
        })
        .unwrap();
        let (_peer, _) = listener.accept().unwrap();
        assert_eq!(super::finish_pipe_socket(&mut session, Ok(7)).unwrap(), 7);
        let error =
            super::finish_pipe_socket(&mut session, Err(std::io::Error::other("owned result")))
                .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::Other);
        assert_eq!(error.to_string(), "owned result");
    }
}
