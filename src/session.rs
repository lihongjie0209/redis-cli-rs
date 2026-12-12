//! A persistent CLI connection; commands share authentication and database state.
use crate::args::Config;
use crate::resp::{self, Reply};
use std::io::{self, Read, Write};
use std::net::TcpStream;
#[cfg(unix)]
use std::os::unix::net::UnixStream;

enum Transport {
    Closed,
    #[cfg(feature = "tls")]
    Tls(Box<openssl::ssl::SslStream<Transport>>),
    Tcp(TcpStream),
    #[cfg(unix)]
    Unix(UnixStream),
}
#[cfg(feature = "tls")]
impl Drop for Transport {
    fn drop(&mut self) {
        if let Self::Tls(stream) = self {
            let _ = stream.shutdown();
        }
    }
}

impl Read for Transport {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Closed => Err(io::ErrorKind::NotConnected.into()),
            Self::Tcp(s) => s.read(buf),
            #[cfg(feature = "tls")]
            Self::Tls(stream) => {
                use foreign_types::ForeignTypeRef;
                if buf.is_empty() {
                    return Ok(0);
                }
                // hiredis uses SSL_read, classifying a zero return as EOF
                // before consulting SSL_get_error. SSL_read_ex hides that
                // distinction behind an OpenSSL protocol error on abrupt EOF.
                // SAFETY: this session exclusively owns the live SSL object;
                // buf is writable for the clamped positive length.
                let count = unsafe {
                    openssl_sys::SSL_read(
                        stream.ssl().as_ptr(),
                        buf.as_mut_ptr().cast(),
                        buf.len().min(libc::c_int::MAX as usize) as libc::c_int,
                    )
                };
                let errno = io::Error::last_os_error().raw_os_error().unwrap_or(0);
                tls_read_result(count, errno)
            }
            #[cfg(unix)]
            Self::Unix(s) => s.read(buf),
        }
    }
}
#[cfg(feature = "tls")]
fn tls_read_result(count: libc::c_int, errno: libc::c_int) -> io::Result<usize> {
    match count {
        1.. => Ok(count as usize),
        0 => Err(io::ErrorKind::UnexpectedEof.into()),
        _ => Err(io::Error::from_raw_os_error(errno)),
    }
}

impl Write for Transport {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Closed => Err(io::ErrorKind::NotConnected.into()),
            Self::Tcp(s) => {
                #[cfg(unix)]
                {
                    use std::os::fd::AsRawFd;
                    // SAFETY: buf is readable and Session owns this fd. Flags
                    // zero preserve inherited SIGPIPE, unlike Rust MSG_NOSIGNAL.
                    let size =
                        unsafe { libc::send(s.as_raw_fd(), buf.as_ptr().cast(), buf.len(), 0) };
                    if size < 0 {
                        Err(io::Error::last_os_error())
                    } else {
                        Ok(size as usize)
                    }
                }
                #[cfg(not(unix))]
                {
                    s.write(buf)
                }
            }
            #[cfg(feature = "tls")]
            Self::Tls(stream) => stream.write(buf),
            #[cfg(unix)]
            Self::Unix(s) => {
                use std::os::fd::AsRawFd;
                // SAFETY: buf and the live Unix socket descriptor are valid.
                let size = unsafe { libc::write(s.as_raw_fd(), buf.as_ptr().cast(), buf.len()) };
                if size < 0 {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(size as usize)
                }
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Closed => Err(io::ErrorKind::NotConnected.into()),
            Self::Tcp(s) => s.flush(),
            #[cfg(feature = "tls")]
            Self::Tls(stream) => stream.flush(),
            #[cfg(unix)]
            Self::Unix(s) => s.flush(),
        }
    }
}

impl Transport {
    #[cfg(windows)]
    fn close_pipe_exit_socket(&mut self) -> bool {
        match self {
            Self::Tcp(_) => {
                // Only this owned TCP value is dropped. In particular do not
                // drop an enclosing SslStream or invoke SSL_shutdown.
                *self = Self::Closed;
                true
            }
            Self::Closed => true,
            #[cfg(feature = "tls")]
            Self::Tls(stream) => stream.get_mut().close_pipe_exit_socket(),
        }
    }
    #[cfg(unix)]
    fn raw_fd(&self) -> std::os::fd::RawFd {
        use std::os::fd::AsRawFd;
        match self {
            Self::Closed => -1,
            Self::Tcp(stream) => stream.as_raw_fd(),
            Self::Unix(stream) => stream.as_raw_fd(),
            #[cfg(feature = "tls")]
            Self::Tls(stream) => stream.get_ref().raw_fd(),
        }
    }
    #[cfg(windows)]
    fn raw_socket(&self) -> std::os::windows::io::RawSocket {
        use std::os::windows::io::AsRawSocket;
        match self {
            Self::Closed => usize::MAX as std::os::windows::io::RawSocket,
            Self::Tcp(stream) => stream.as_raw_socket(),
            #[cfg(feature = "tls")]
            Self::Tls(stream) => stream.get_ref().raw_socket(),
        }
    }
    fn set_nonblocking(&self, enabled: bool) -> io::Result<()> {
        match self {
            Self::Closed => Err(io::ErrorKind::NotConnected.into()),
            Self::Tcp(stream) => stream.set_nonblocking(enabled),
            #[cfg(unix)]
            Self::Unix(stream) => stream.set_nonblocking(enabled),
            #[cfg(feature = "tls")]
            Self::Tls(stream) => stream.get_ref().set_nonblocking(enabled),
        }
    }
    fn set_read_timeout(&self, timeout: Option<std::time::Duration>) -> io::Result<()> {
        match self {
            Self::Closed => Err(io::ErrorKind::NotConnected.into()),
            Self::Tcp(stream) => stream.set_read_timeout(timeout),
            #[cfg(unix)]
            Self::Unix(stream) => stream.set_read_timeout(timeout),
            #[cfg(feature = "tls")]
            Self::Tls(stream) => stream.get_ref().set_read_timeout(timeout),
        }
    }
}

type PushHandler = Box<dyn FnMut(&Reply) + Send>;

pub struct Session {
    push_handler: Option<PushHandler>,
    stream: Transport,
    pending: Vec<u8>,
    error: Option<io::Error>,
    pub selected_db: i64,
    pub current_resp3: bool,
    pub server_version: Option<Vec<u8>>,
    pub subscribed: bool,
    pub in_multi: bool,
    pub pre_multi_db: i64,
    pub help: Option<crate::help::Help>,
    pub debugger: crate::debugger::DebugState,
}

impl Session {
    /// Release the current socket and buffered replies before a reconnect.
    /// TLS shutdown happens here, matching redisFree before redisConnectWrapper.
    pub fn disconnect(&mut self) {
        self.stream = Transport::Closed;
        self.pending.clear();
        self.error = None;
    }

    /// Close only an actual plain socket before Windows standalone pipe exit.
    #[cfg(windows)]
    pub fn disconnect_plain(&mut self) -> bool {
        match self.stream {
            Transport::Tcp(_) => {
                self.disconnect();
                true
            }
            Transport::Closed => true,
            #[cfg(feature = "tls")]
            Transport::Tls(_) => false,
        }
    }

    /// Release only the owned socket, preserving any TLS wrapper for pipe exit.
    #[cfg(windows)]
    pub fn close_pipe_exit_socket(&mut self) -> bool {
        self.stream.close_pipe_exit_socket()
    }

    pub fn connect(config: &Config) -> io::Result<Self> {
        #[cfg(unix)]
        let stream = if let Some(path) = &config.socket_bytes {
            Transport::Unix(connect_unix(path, config.connect_timeout)?)
        } else {
            Transport::Tcp(connect_tcp(config)?)
        };
        #[cfg(not(unix))]
        let stream = Transport::Tcp(connect_tcp(config)?);
        #[cfg(feature = "tls")]
        let stream = if config.tls.enabled {
            Transport::Tls(Box::new(crate::tls::connect(
                stream,
                &config.tls,
                if config.socket_bytes.is_some() {
                    None
                } else {
                    Some(config.host_bytes.as_slice())
                },
            )?))
        } else {
            stream
        };
        Ok(Self {
            push_handler: None,
            stream,
            pending: Vec::new(),
            error: None,
            selected_db: 0,
            current_resp3: false,
            server_version: None,
            subscribed: false,
            in_multi: false,
            pre_multi_db: 0,
            help: None,
            debugger: crate::debugger::DebugState::default(),
        })
    }

    #[cfg(unix)]
    pub fn raw_fd(&self) -> std::os::fd::RawFd {
        self.stream.raw_fd()
    }
    /// Borrow the underlying socket for Windows readiness polling.
    #[cfg(windows)]
    pub fn raw_socket(&self) -> std::os::windows::io::RawSocket {
        self.stream.raw_socket()
    }
    pub fn buffered_reply(&mut self) -> io::Result<Option<Reply>> {
        let mut cursor = io::Cursor::new(self.pending.as_slice());
        match resp::read_reply(&mut cursor) {
            Ok(reply) => {
                let consumed = cursor.position() as usize;
                self.pending.drain(..consumed);
                Ok(Some(reply))
            }
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// One redisBufferRead-style step, separate from parsing pending replies.
    /// Pipe mode must drain its reader even after this reports a transport error.
    pub fn read_buffer_once(&mut self) -> io::Result<()> {
        self.check_error()?;
        let mut bytes = [0; 16384];
        match self.stream.read(&mut bytes) {
            Ok(0) => Err(self.record_error(io::ErrorKind::UnexpectedEof.into())),
            Ok(count) => {
                self.pending.extend_from_slice(&bytes[..count]);
                Ok(())
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(())
            }
            Err(error) => Err(self.record_error(error)),
        }
    }

    /// Nonblocking redisGetReply reader step; a transport error does not erase
    /// replies already buffered before that error.
    pub fn buffered_command_reply(&mut self) -> io::Result<Option<Reply>> {
        loop {
            match self
                .buffered_reply()
                .map_err(|error| self.record_error(error))?
            {
                Some(reply @ Reply::Push(_)) => {
                    if let Some(handler) = &mut self.push_handler {
                        handler(&reply);
                    }
                }
                reply => return Ok(reply),
            }
        }
    }

    pub fn last_error(&self) -> Option<io::Error> {
        self.error.as_ref().map(copy_error)
    }

    pub fn writer_clone(&self) -> io::Result<Box<dyn Write + Send>> {
        match &self.stream {
            Transport::Closed => Err(io::ErrorKind::NotConnected.into()),
            Transport::Tcp(s) => Ok(Box::new(s.try_clone()?)),
            #[cfg(feature = "tls")]
            Transport::Tls(_) => Err(io::Error::other(
                "TLS transport cannot clone encrypted writer",
            )),
            #[cfg(unix)]
            Transport::Unix(s) => Ok(Box::new(s.try_clone()?)),
        }
    }

    pub fn set_read_timeout(&self, timeout: Option<std::time::Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(timeout)
    }

    pub fn set_nonblocking(&self, enabled: bool) -> io::Result<()> {
        self.stream.set_nonblocking(enabled)
    }
    fn check_error(&self) -> io::Result<()> {
        match &self.error {
            Some(error) => Err(copy_error(error)),
            None => Ok(()),
        }
    }
    fn record_error(&mut self, error: io::Error) -> io::Error {
        // Polling/timeouts are resumable in the incremental reader. A real EOF,
        // malformed frame or transport failure poisons the hiredis context.
        let resumable = matches!(
            error.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
        ) || (error.kind() == io::ErrorKind::TimedOut
            && error.raw_os_error().is_none());
        if !resumable {
            self.error = Some(copy_error(&error));
        }
        error
    }
    pub fn write_some(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.check_error()?;
        self.stream
            .write(bytes)
            .map_err(|error| self.record_error(error))
    }

    pub fn write_raw(&mut self, data: &[u8]) -> io::Result<()> {
        self.check_error()?;
        let result = self
            .stream
            .write_all(data)
            .and_then(|_| self.stream.flush());
        result.map_err(|error| self.record_error(error))
    }

    pub fn read_raw(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.check_error()?;
        if !self.pending.is_empty() {
            let count = buf.len().min(self.pending.len());
            buf[..count].copy_from_slice(&self.pending[..count]);
            self.pending.drain(..count);
            return Ok(count);
        }
        match self.stream.read(buf) {
            Ok(0) if !buf.is_empty() => {
                self.error = Some(io::ErrorKind::UnexpectedEof.into());
                Ok(0)
            }
            Ok(count) => Ok(count),
            Err(error) => Err(self.record_error(error)),
        }
    }

    pub fn read_line_raw(&mut self) -> io::Result<Vec<u8>> {
        let mut line = Vec::new();
        loop {
            let mut byte = [0];
            if self.read_raw(&mut byte)? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            line.push(byte[0]);
            if byte[0] == b'\n' {
                return Ok(line);
            }
        }
    }

    /// Cache only successful selections; AUTH may make a previously rejected selection possible.
    pub fn select_database(&mut self, db: i64) -> io::Result<Option<Reply>> {
        if self.selected_db == db {
            return Ok(None);
        }
        let reply = self.command(&[b"SELECT".to_vec(), db.to_string().into_bytes()])?;
        if !matches!(reply, Reply::Error(_)) {
            self.selected_db = db;
        }
        Ok(Some(reply))
    }

    pub fn send(&mut self, args: &[Vec<u8>]) -> io::Result<()> {
        self.check_error()?;
        let result = resp::write_command(&mut self.stream, args).and_then(|_| self.stream.flush());
        result.map_err(|error| self.record_error(error))
    }

    pub fn read(&mut self) -> io::Result<Reply> {
        self.check_error()?;
        loop {
            let mut cursor = io::Cursor::new(self.pending.as_slice());
            match resp::read_reply(&mut cursor) {
                Ok(reply) => {
                    let consumed = cursor.position() as usize;
                    self.pending.drain(..consumed);
                    return Ok(reply);
                }
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {}
                Err(error) => return Err(self.record_error(error)),
            }
            let mut bytes = [0; 16384];
            match self.stream.read(&mut bytes) {
                Ok(0) => return Err(self.record_error(io::ErrorKind::UnexpectedEof.into())),
                Ok(count) => self.pending.extend_from_slice(&bytes[..count]),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(self.record_error(error)),
            }
        }
    }

    /// Handle out-of-band PUSH replies consumed by `command`. The default
    /// discards them, matching hiredis redisPushAutoFree. Raw `read` does not
    /// invoke this handler; its caller owns PUSH/pubsub dispatch.
    pub fn has_push_handler(&self) -> bool {
        self.push_handler.is_some()
    }

    pub fn set_push_handler(&mut self, handler: impl FnMut(&Reply) + Send + 'static) {
        self.push_handler = Some(Box::new(handler));
    }

    pub fn command(&mut self, args: &[Vec<u8>]) -> io::Result<Reply> {
        self.send(args)?;
        loop {
            let reply = self.read()?;
            if matches!(reply, Reply::Push(_)) {
                if let Some(handler) = &mut self.push_handler {
                    handler(&reply);
                }
            } else {
                return Ok(reply);
            }
        }
    }
}

fn copy_error(error: &io::Error) -> io::Error {
    match error.raw_os_error() {
        Some(code) => io::Error::from_raw_os_error(code),
        None => io::Error::new(error.kind(), error.to_string()),
    }
}

/// Native sockaddr construction from pinned hiredis net.c
/// redisContextConnectUnix/redisContextWaitReady (666220065). In particular,
/// full sockaddr size gives empty paths abstract-address semantics on Linux.
#[cfg(unix)]
fn connect_unix(path: &[u8], timeout: f64) -> io::Result<UnixStream> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    // SAFETY: socket has no pointer arguments and returns a new owned fd.
    let raw = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: socket returned a new live descriptor, transferred exactly once.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    unix_set_blocking(fd.as_raw_fd(), false)?;
    let timeout_ms = connect_timeout_millis(timeout)?;
    // SAFETY: all-zero is a valid initialized representation for sockaddr_un.
    let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    let path = crate::input::c_string(path);
    let count = path.len().min(address.sun_path.len() - 1);
    for (to, &from) in address.sun_path.iter_mut().zip(&path[..count]) {
        *to = from as libc::c_char;
    }
    // Source strncpy copies at most107 bytes, but leaves its final byte
    // uninitialized. Zeroing it matches the observed default safely; allocator
    // perturbation changes upstream behavior, so universal UB parity is not
    // claimed. Full sizeof, rather than pathname length, is intentional.
    if unix_connect_call(fd.as_raw_fd(), &address) < 0 {
        let error = io::Error::last_os_error();
        // Hiredis WaitReady accepts only EINPROGRESS. Unix backlog EAGAIN must
        // be fatal immediately, even when a positive timeout was requested.
        if error.raw_os_error() != Some(libc::EINPROGRESS) {
            return Err(error);
        }
        unix_wait_ready(fd.as_raw_fd(), &address, timeout_ms)?;
    }
    unix_set_blocking(fd.as_raw_fd(), true)?;
    Ok(UnixStream::from(fd))
}

#[cfg(unix)]
fn unix_set_blocking(fd: std::os::fd::RawFd, blocking: bool) -> io::Result<()> {
    // SAFETY: fd is owned by the caller; these fcntl commands use integer args.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::other(format!(
            "fcntl(F_GETFL): {}",
            error_text(&io::Error::last_os_error())
        )));
    }
    let flags = if blocking {
        flags & !libc::O_NONBLOCK
    } else {
        flags | libc::O_NONBLOCK
    };
    // SAFETY: fd is live, and flags came from F_GETFL with O_NONBLOCK adjusted.
    if unsafe { libc::fcntl(fd, libc::F_SETFL, flags) } < 0 {
        return Err(io::Error::other(format!(
            "fcntl(F_SETFL): {}",
            error_text(&io::Error::last_os_error())
        )));
    }
    Ok(())
}

fn connect_timeout_millis(seconds: f64) -> io::Result<i32> {
    // parseOptions first truncates into timeval seconds/microseconds; wrapper
    // treats an all-zero timeval as no timeout. Hiredis rounds microseconds UP
    // to milliseconds, checks long overflow, then clamps to poll's INT_MAX.
    // Explicitly model the pinned x86 MIN result for out-of-range C casts.
    // These observations remain held as C UB even when raw tuples match.
    let whole = crate::input::signed_long(seconds) as libc::c_long;
    let micros = crate::input::interval_micros(seconds) % 1_000_000;
    if whole == 0 && micros == 0 {
        return Ok(-1);
    }
    if whole > (libc::c_long::MAX - 999) / 1000 {
        return Err(io::Error::other("Invalid timeout specified"));
    }
    let millis = i128::from(whole) * 1000 + i128::from((micros + 999) / 1000);
    Ok(if millis < 0 || millis > i128::from(i32::MAX) {
        i32::MAX
    } else {
        millis as i32
    })
}

#[cfg(unix)]
fn unix_connect_call(fd: std::os::fd::RawFd, address: &libc::sockaddr_un) -> libc::c_int {
    // SAFETY: address is fully initialized and lives for the call; fd is live.
    unsafe {
        libc::connect(
            fd,
            std::ptr::from_ref(address).cast(),
            std::mem::size_of_val(address) as libc::socklen_t,
        )
    }
}

#[cfg(unix)]
fn unix_socket_error(fd: std::os::fd::RawFd) -> io::Result<i32> {
    let mut error: libc::c_int = 0;
    let mut length = std::mem::size_of_val(&error) as libc::socklen_t;
    // SAFETY: error and length are writable initialized values of correct sizes.
    if unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_ERROR,
            std::ptr::from_mut(&mut error).cast(),
            &mut length,
        )
    } < 0
    {
        Err(io::Error::other(format!(
            "getsockopt(SO_ERROR): {}",
            error_text(&io::Error::last_os_error())
        )))
    } else {
        Ok(error)
    }
}

#[cfg(unix)]
fn unix_wait_ready(
    fd: std::os::fd::RawFd,
    address: &libc::sockaddr_un,
    mut millis: i32,
) -> io::Result<()> {
    let start = std::time::Instant::now();
    let budget = millis;
    loop {
        let mut event = libc::pollfd {
            fd,
            events: libc::POLLOUT,
            revents: 0,
        };
        // SAFETY: event is a writable pollfd and contains the owned socket fd.
        let result = unsafe { libc::poll(&mut event, 1, millis) };
        if result < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::EINTR) {
                return Err(io::Error::other(format!("poll(2): {}", error_text(&error))));
            }
        } else if result == 0 {
            return Err(io::Error::from_raw_os_error(libc::ETIMEDOUT));
        } else if unix_connect_call(fd, address) == 0 {
            return Ok(());
        } else {
            let mut error = io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::EINPROGRESS) {
                let code = unix_socket_error(fd)?;
                if code == 0 {
                    return Ok(());
                }
                error = io::Error::from_raw_os_error(code);
            }
            match error.raw_os_error() {
                Some(libc::EISCONN) => return Ok(()),
                Some(libc::EALREADY) | Some(libc::EWOULDBLOCK) => {}
                _ => {
                    let code = unix_socket_error(fd)?;
                    return Err(if code == 0 {
                        error
                    } else {
                        io::Error::from_raw_os_error(code)
                    });
                }
            }
        }
        if budget >= 0 {
            let elapsed = start.elapsed().as_millis();
            if elapsed >= budget as u128 {
                return Err(io::Error::from_raw_os_error(libc::ETIMEDOUT));
            }
            millis = budget - elapsed as i32;
        }
    }
}

/// Match hiredis net.c's char _port[6] and snprintf(...,6,"%d",port).
#[cfg(unix)]
fn tcp_service(port: i32) -> [u8; 6] {
    let text = port.to_string();
    let count = text.len().min(5);
    let mut service = [0; 6];
    service[..count].copy_from_slice(&text.as_bytes()[..count]);
    service
}

#[cfg(unix)]
fn tcp_addresses(host: &[u8], port: i32) -> io::Result<Vec<std::net::SocketAddr>> {
    use std::ffi::{CStr, CString};
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
    struct Addresses(*mut libc::addrinfo);
    impl Drop for Addresses {
        fn drop(&mut self) {
            // SAFETY: this non-null chain was allocated by successful
            // getaddrinfo, is freed exactly once, and no pointers escape.
            unsafe { libc::freeaddrinfo(self.0) };
        }
    }
    let host = CString::new(crate::input::c_string(host))
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let service = tcp_service(port);
    // SAFETY: all-zero is a valid initialized addrinfo hints value.
    let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
    hints.ai_family = libc::AF_INET;
    hints.ai_socktype = libc::SOCK_STREAM;
    let mut result = std::ptr::null_mut();
    // SAFETY: host/service are NUL terminated; hints/result are valid for call.
    let mut error =
        unsafe { libc::getaddrinfo(host.as_ptr(), service.as_ptr().cast(), &hints, &mut result) };
    if error != 0 {
        // Hiredis tries the other family only when resolution fails, not when
        // connecting to a successfully resolved IPv4 address fails.
        hints.ai_family = libc::AF_INET6;
        result = std::ptr::null_mut();
        // SAFETY: same live NUL-terminated strings and writable output as above.
        error = unsafe {
            libc::getaddrinfo(host.as_ptr(), service.as_ptr().cast(), &hints, &mut result)
        };
    }
    if error != 0 {
        // SAFETY: gai_strerror returns a static NUL-terminated error string.
        let message = unsafe { CStr::from_ptr(libc::gai_strerror(error)) };
        return Err(io::Error::other(message.to_string_lossy().into_owned()));
    }
    if result.is_null() {
        return Ok(Vec::new());
    }
    let _owned = Addresses(result);
    let mut addresses = Vec::new();
    let mut current = result;
    while !current.is_null() {
        // SAFETY: nodes belong to the live getaddrinfo chain owned above.
        let info = unsafe { &*current };
        if !info.ai_addr.is_null() {
            if info.ai_family == libc::AF_INET
                && info.ai_addrlen as usize >= std::mem::size_of::<libc::sockaddr_in>()
            {
                // SAFETY: family and length identify a complete sockaddr_in;
                // unaligned read avoids assuming sockaddr pointer alignment.
                let addr = unsafe { info.ai_addr.cast::<libc::sockaddr_in>().read_unaligned() };
                addresses.push(SocketAddr::V4(SocketAddrV4::new(
                    Ipv4Addr::from(addr.sin_addr.s_addr.to_ne_bytes()),
                    u16::from_be(addr.sin_port),
                )));
            } else if info.ai_family == libc::AF_INET6
                && info.ai_addrlen as usize >= std::mem::size_of::<libc::sockaddr_in6>()
            {
                // SAFETY: checked family/length identify a full sockaddr_in6.
                let addr = unsafe { info.ai_addr.cast::<libc::sockaddr_in6>().read_unaligned() };
                addresses.push(SocketAddr::V6(SocketAddrV6::new(
                    Ipv6Addr::from(addr.sin6_addr.s6_addr),
                    u16::from_be(addr.sin6_port),
                    u32::from_be(addr.sin6_flowinfo),
                    addr.sin6_scope_id,
                )));
            }
        }
        current = info.ai_next;
    }
    Ok(addresses)
}

#[cfg(not(unix))]
fn tcp_addresses(host: &[u8], port: i32) -> io::Result<Vec<std::net::SocketAddr>> {
    // Explicitly unvalidated fallback: pinned raw getaddrinfo/service behavior
    // is implemented and tested on Unix only.
    use std::net::ToSocketAddrs;
    (String::from_utf8_lossy(host).as_ref(), port as u16)
        .to_socket_addrs()
        .map(Iterator::collect)
}

fn tcp_timeout_duration(seconds: f64) -> io::Result<Option<std::time::Duration>> {
    let millis = connect_timeout_millis(seconds)?;
    Ok(if millis < 0 {
        None
    } else {
        Some(std::time::Duration::from_millis(millis as u64))
    })
}

fn connect_tcp(config: &Config) -> io::Result<TcpStream> {
    let timeout = tcp_timeout_duration(config.connect_timeout)?;
    let mut last = io::Error::from(io::ErrorKind::AddrNotAvailable);
    for address in tcp_addresses(&config.host_bytes, config.port)? {
        // -4/-6 affect cluster hostname discovery only in the pinned CLI.
        let result = if let Some(timeout) = timeout {
            TcpStream::connect_timeout(&address, timeout)
        } else {
            TcpStream::connect(address)
        };
        match result {
            Ok(stream) => {
                stream.set_nodelay(true)?;
                return Ok(stream);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Convert OS errors into the corresponding libc message style used by hiredis.
pub fn error_text(error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::UnexpectedEof {
        return "Server closed the connection".to_owned();
    }
    if error.kind() == io::ErrorKind::TimedOut && error.raw_os_error().is_none() {
        #[cfg(unix)]
        return error_text(&io::Error::from_raw_os_error(libc::ETIMEDOUT));
        #[cfg(not(unix))]
        return "Connection timed out".to_owned();
    }
    let text = error.to_string();
    let text = text
        .strip_prefix("failed to lookup address information: ")
        .unwrap_or(&text);
    text.split(" (os error ").next().unwrap_or(text).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;
    use std::net::TcpListener;
    use std::thread;

    #[cfg(any(unix, windows))]
    #[test]
    fn pipe_drains_buffered_replies_after_transport_eof() {
        let (mut session, worker) = push_peer(Vec::new());
        session.send(&[b"PING".to_vec()]).unwrap();
        worker.join().unwrap();
        session
            .pending
            .extend_from_slice(b">1\r\n+notice\r\n-ERR before EOF\r\n+OK\r\n");
        assert_eq!(
            session.read_buffer_once().unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert_eq!(
            session.last_error().unwrap().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert_eq!(
            session.buffered_command_reply().unwrap(),
            Some(Reply::Error(b"ERR before EOF".to_vec()))
        );
        assert_eq!(
            session.buffered_command_reply().unwrap(),
            Some(Reply::Simple(b"OK".to_vec()))
        );
        assert_eq!(session.buffered_command_reply().unwrap(), None);
    }

    #[cfg(windows)]
    #[test]
    fn pipe_drains_complete_frames_and_retains_partial_trailer_after_eof() {
        let (mut session, worker) = push_peer(Vec::new());
        session.send(&[b"PING".to_vec()]).unwrap();
        worker.join().unwrap();
        session
            .pending
            .extend_from_slice(b"-ERR before EOF\r\n+OK\r\n$5\r\nhe");
        assert_eq!(
            session.read_buffer_once().unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert_eq!(
            session.buffered_command_reply().unwrap(),
            Some(Reply::Error(b"ERR before EOF".to_vec()))
        );
        assert_eq!(
            session.buffered_command_reply().unwrap(),
            Some(Reply::Simple(b"OK".to_vec()))
        );
        assert_eq!(session.buffered_command_reply().unwrap(), None);
        assert_eq!(session.pending, b"$5\r\nhe");
        assert_eq!(
            session.last_error().unwrap().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert_eq!(
            session.read().unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn pipe_nonblocking_empty_read_does_not_poison_context() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut session = Session::connect(&Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            ..Config::default()
        })
        .unwrap();
        let (_peer, _) = listener.accept().unwrap();
        session.set_nonblocking(true).unwrap();
        session.read_buffer_once().unwrap();
        assert!(session.last_error().is_none());
        assert!(session.buffered_command_reply().unwrap().is_none());
    }

    #[cfg(feature = "tls")]
    #[test]
    fn tls_zero_read_is_eof_even_after_an_openssl_protocol_error() {
        assert_eq!(
            tls_read_result(0, 0).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        #[cfg(not(windows))]
        assert_eq!(
            tls_read_result(-1, libc::EINTR).unwrap_err().kind(),
            io::ErrorKind::Interrupted
        );
        #[cfg(windows)]
        for code in [4, 10004, 10035, 995] {
            // Preserve the Windows error domain and let std classify it.
            // CRT EINTR and WSAEINTR do not map to Interrupted on Windows.
            let error = tls_read_result(-1, code).unwrap_err();
            assert_eq!(error.raw_os_error(), Some(code));
            assert_eq!(error.kind(), io::Error::from_raw_os_error(code).kind());
        }
        assert_eq!(tls_read_result(3, 0).unwrap(), 3);
    }

    #[cfg(unix)]
    #[test]
    fn native_service_and_sockaddr_preserve_hiredis_port_semantics() {
        assert_eq!(&tcp_service(200017), b"20001\0");
        assert_eq!(&tcp_service(85537), b"85537\0");
        assert_eq!(&tcp_service(-1), b"-1\0\0\0\0");
        assert_eq!(&tcp_service(i32::MIN), b"-2147\0");
        assert_eq!(&tcp_service(i32::MAX), b"21474\0");
        // Native C oracle 48986331368 confirms 200017 -> service/port 20001
        // on both Macs. This valid numeric truncation control stays all-Unix.
        for host in [&b"127.0.0.1"[..], b"::1"] {
            let addresses = tcp_addresses(host, 200017).unwrap();
            assert!(!addresses.is_empty());
            assert!(addresses.iter().all(|address| address.port() == 20001));
            assert!(addresses.iter().all(|address| address.ip().is_loopback()));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn native_service_preserves_linux_out_of_range_and_negative_diagnostics() {
        // Original glibc observations: five-digit 85537 wraps to port 20001;
        // its negative-service diagnostic is not a cross-libc literal.
        let addresses = tcp_addresses(b"127.0.0.1", 85537).unwrap();
        assert!(!addresses.is_empty());
        assert!(addresses.iter().all(|address| address.port() == 20001));
        assert!(addresses.iter().all(|address| address.ip().is_loopback()));
        let error = tcp_addresses(b"127.0.0.1", -1).unwrap_err();
        assert_eq!(error_text(&error), "Servname not supported for ai_socktype");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_service_preserves_darwin_out_of_range_rejection() {
        // Native C oracle 48986331368 observes this literal for numeric 85537
        // with AI_NUMERICHOST. The first Rust CI also observed this flags=0
        // error. This does not establish general flags=0/NSS or -1 behavior.
        for host in [&b"127.0.0.1"[..], b"::1"] {
            let error = tcp_addresses(host, 85537).unwrap_err();
            assert_eq!(
                error_text(&error),
                "nodename nor servname provided, or not known"
            );
        }
    }

    // Pinned hiredis net.c snprintf(_port,6,"%d",port): six decimal
    // characters lose their last digit before getaddrinfo sees the service.
    #[cfg(unix)]
    #[test]
    fn tcp_six_digit_service_reaches_owned_five_digit_port() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let config = Config {
            port: i32::from(listener.local_addr().unwrap().port()) * 10 + 7,
            connect_timeout: 0.02,
            ..Config::default()
        };
        let session = Session::connect(&config).unwrap();
        let (server, _) = listener.accept().unwrap();
        drop(server);
        drop(session);
    }

    fn push_peer(response: Vec<u8>) -> (Session, thread::JoinHandle<Reply>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let config = Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            ..Config::default()
        };
        let worker = thread::spawn(move || {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e)
                        if e.kind() == io::ErrorKind::WouldBlock
                            && std::time::Instant::now() < deadline =>
                    {
                        thread::sleep(std::time::Duration::from_millis(1));
                    }
                    Err(e) => panic!("owned PUSH peer accept: {e}"),
                }
            };
            // Winsock inherits the listener mode. This peer uses blocking
            // framed I/O and the finite timeouts configured below.
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            stream
                .set_write_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            let command =
                resp::read_reply(&mut BufReader::new(stream.try_clone().unwrap())).unwrap();
            stream.write_all(&response).unwrap();
            command
        });
        let session = Session::connect(&config).unwrap();
        session
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        (session, worker)
    }

    // Pinned hiredis.c redisContextInit default redisPushAutoFree and
    // redisNextInBandReplyFromReader/redisHandledPushReply (1035–1063).
    #[test]
    fn command_discards_default_push_before_in_band_reply() {
        let mut response = b">1\r\n+notice\r\n".repeat(1025);
        response.extend_from_slice(b"+OK\r\n");
        let (mut session, worker) = push_peer(response);
        let result = session.command(&[b"PING".to_vec()]);
        assert_eq!(
            worker.join().unwrap(),
            Reply::Array(vec![Reply::Bulk(b"PING".to_vec())])
        );
        assert_eq!(result.unwrap(), Reply::Simple(b"OK".to_vec()));
    }

    #[test]
    fn command_push_handler_observes_raw_sequence_and_returns_in_band() {
        use std::sync::{Arc, Mutex};
        let (mut session, worker) =
            push_peer(b">2\r\n+notice\r\n$2\r\n\xff\0\r\n>1\r\n:2\r\n+OK\r\n".to_vec());
        let captured = Arc::new(Mutex::new(Vec::new()));
        let capture = Arc::clone(&captured);
        session.set_push_handler(move |reply| capture.lock().unwrap().push(reply.clone()));
        assert_eq!(
            session.command(&[b"PING".to_vec()]).unwrap(),
            Reply::Simple(b"OK".to_vec())
        );
        assert_eq!(
            *captured.lock().unwrap(),
            vec![
                Reply::Push(vec![
                    Reply::Simple(b"notice".to_vec()),
                    Reply::Bulk(vec![0xff, 0])
                ]),
                Reply::Push(vec![Reply::Integer(2)]),
            ]
        );
        assert_eq!(
            worker.join().unwrap(),
            Reply::Array(vec![Reply::Bulk(b"PING".to_vec())])
        );
    }

    #[test]
    fn read_stays_raw_and_does_not_invoke_command_push_handler() {
        use std::sync::{Arc, Mutex};
        let (mut session, worker) = push_peer(b">1\r\n+notice\r\n+OK\r\n".to_vec());
        let captured = Arc::new(Mutex::new(Vec::new()));
        let capture = Arc::clone(&captured);
        session.set_push_handler(move |reply| capture.lock().unwrap().push(reply.clone()));
        session.send(&[b"PING".to_vec()]).unwrap();
        assert_eq!(
            session.read().unwrap(),
            Reply::Push(vec![Reply::Simple(b"notice".to_vec())])
        );
        assert_eq!(session.read().unwrap(), Reply::Simple(b"OK".to_vec()));
        assert!(captured.lock().unwrap().is_empty());
        assert_eq!(
            worker.join().unwrap(),
            Reply::Array(vec![Reply::Bulk(b"PING".to_vec())])
        );
    }

    #[cfg(target_os = "linux")]
    struct UnixFixture(std::path::PathBuf);
    #[cfg(target_os = "linux")]
    impl UnixFixture {
        fn new() -> Self {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "rcli-unix-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    #[cfg(target_os = "linux")]
    impl Drop for UnixFixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    #[test]
    fn unix_timeout_uses_timeval_then_ceil_milliseconds() {
        for (seconds, expected) in [
            (0.0, -1),
            (0.0000009, -1),
            (0.000001, 1),
            (0.02, 20),
            (0.020001, 21),
            (0.999999, 1000),
            (2147483.648, i32::MAX),
        ] {
            assert_eq!(
                connect_timeout_millis(seconds).unwrap(),
                expected,
                "{seconds}"
            );
        }
        assert_eq!(
            connect_timeout_millis(1e16).unwrap_err().to_string(),
            "Invalid timeout specified"
        );
    }

    #[cfg(unix)]
    #[test]
    fn unix_pinned_x86_out_of_range_timeout_uses_int_max() {
        // C casts are undefined by the language; this regression records the
        // pinned x86 binary's observed MIN conversion, not portable C behavior.
        for seconds in [f64::INFINITY, 1e100] {
            assert_eq!(connect_timeout_millis(seconds).unwrap(), i32::MAX);
        }
    }

    // Pinned hiredis net.c redisContextConnectUnix: full sockaddr size and
    // nonblocking connect, not Rust's pathname-length address constructor.
    #[cfg(target_os = "linux")]
    #[test]
    fn unix_empty_full_sockaddr_reports_connection_refused() {
        let config = Config {
            socket_bytes: Some(Vec::new()),
            ..Config::default()
        };
        assert_eq!(
            Session::connect(&config).err().unwrap().raw_os_error(),
            Some(libc::ECONNREFUSED)
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unix_truncates_long_raw_path_and_restores_blocking() {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        use std::os::unix::net::UnixListener;
        let root = UnixFixture::new();
        let mut path = root.0.as_os_str().as_bytes().to_vec();
        path.push(b'/');
        path.resize(107, 0xff);
        let listener = UnixListener::bind(std::ffi::OsString::from_vec(path.clone())).unwrap();
        path.extend_from_slice(b"ignored");
        let config = Config {
            socket_bytes: Some(path),
            connect_timeout: 0.02,
            ..Config::default()
        };
        let mut session = Session::connect(&config).unwrap();
        listener.set_nonblocking(true).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        server
            .set_read_timeout(Some(std::time::Duration::from_secs(1)))
            .unwrap();
        session.write_raw(b"PING").unwrap();
        let mut bytes = [0; 4];
        server.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"PING");
        // SAFETY: the connected Session owns this valid socket descriptor.
        let flags = unsafe { libc::fcntl(session.raw_fd(), libc::F_GETFL) };
        assert!(flags >= 0);
        assert_eq!(flags & libc::O_NONBLOCK, 0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unix_full_backlog_eagain_is_immediate_even_with_timeout() {
        use std::os::fd::AsRawFd;
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::net::UnixListener;
        let root = UnixFixture::new();
        let path = root.0.join("peer");
        let listener = UnixListener::bind(&path).unwrap();
        // SAFETY: listener owns a live Unix socket; shrinking backlog is valid.
        assert_eq!(unsafe { libc::listen(listener.as_raw_fd(), 1) }, 0);
        let first = UnixStream::connect(&path).unwrap();
        let second = UnixStream::connect(&path).unwrap();
        let config = Config {
            socket_bytes: Some(path.as_os_str().as_bytes().to_vec()),
            connect_timeout: 0.02,
            ..Config::default()
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let result = Session::connect(&config)
                .err()
                .and_then(|e| e.raw_os_error());
            let _ = tx.send(result);
        });
        let result = rx.recv_timeout(std::time::Duration::from_secs(1));
        // Release all owned sockets even when testing a blocking regression.
        drop(listener);
        drop(first);
        drop(second);
        worker.join().unwrap();
        assert_eq!(result.unwrap(), Some(libc::EAGAIN));
    }

    #[test]
    fn command_after_eof_keeps_context_error_without_writing_again() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let config = Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            ..Config::default()
        };
        let worker = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            resp::read_reply(&mut reader).unwrap();
            stream.shutdown(std::net::Shutdown::Write).unwrap();
            let mut trailing = Vec::new();
            reader.read_to_end(&mut trailing).unwrap();
            trailing
        });
        let mut session = Session::connect(&config).unwrap();
        assert_eq!(
            session.command(&[b"PING".to_vec()]).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert_eq!(
            session.command(&[b"AGAIN".to_vec()]).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        drop(session);
        assert!(worker.join().unwrap().is_empty());
    }

    #[test]
    fn disconnect_closes_socket_and_discards_buffered_replies() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let config = Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            ..Config::default()
        };
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            resp::read_reply(&mut reader).unwrap();
            stream.write_all(b"+OK\r\n+PENDING\r\n").unwrap();
            let mut byte = [0];
            stream.read(&mut byte).unwrap()
        });
        let mut session = Session::connect(&config).unwrap();
        assert_eq!(
            session.command(&[b"PING".to_vec()]).unwrap(),
            Reply::Simple(b"OK".to_vec())
        );
        session.disconnect();
        assert_eq!(
            session.read().unwrap_err().kind(),
            io::ErrorKind::NotConnected
        );
        assert_eq!(worker.join().unwrap(), 0);
    }

    #[test]
    fn connect_timeout_uses_libc_diagnostic_capitalization() {
        // Native C oracle 48986331368: ETIMEDOUT=60 on Darwin, with this
        // exact strerror text. Other targets retain their existing assertion.
        #[cfg(target_os = "macos")]
        let expected = "Operation timed out";
        #[cfg(not(target_os = "macos"))]
        let expected = "Connection timed out";
        assert_eq!(
            error_text(&io::Error::from(io::ErrorKind::TimedOut)),
            expected
        );
    }
    #[cfg(windows)]
    #[test]
    fn blocking_socket_timeout_stays_fatal_after_the_peer_resumes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut session = Session::connect(&Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            ..Config::default()
        })
        .unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        session
            .set_read_timeout(Some(std::time::Duration::from_millis(20)))
            .unwrap();
        let error = session.read().unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(
            session.last_error().unwrap().raw_os_error(),
            error.raw_os_error()
        );
        peer.write_all(b"+OK\r\n").unwrap();
        assert_eq!(
            session.read().unwrap_err().raw_os_error(),
            error.raw_os_error()
        );
    }
    #[test]
    fn tcp_timeout_uses_source_microsecond_truncation_and_millisecond_rounding() {
        assert_eq!(tcp_timeout_duration(0.0000009).unwrap(), None);
        assert_eq!(
            tcp_timeout_duration(0.020001).unwrap(),
            Some(std::time::Duration::from_millis(21))
        );
        assert_eq!(
            tcp_timeout_duration(1e16).unwrap_err().to_string(),
            "Invalid timeout specified"
        );
        // The pinned x86 cast policy must also avoid a Rust Duration panic.
        assert_eq!(
            tcp_timeout_duration(1e100).unwrap(),
            Some(std::time::Duration::from_millis(i32::MAX as u64))
        );
    }
    #[test]
    fn invalid_tcp_timeout_is_reported_before_invalid_host_resolution() {
        let config = Config {
            host: "bad host".into(),
            host_bytes: b"bad host".to_vec(),
            connect_timeout: 1e16,
            ..Config::default()
        };
        assert_eq!(
            connect_tcp(&config).unwrap_err().to_string(),
            "Invalid timeout specified"
        );
    }
    #[test]
    fn resolver_diagnostics_omit_rust_context_prefix() {
        let error =
            io::Error::other("failed to lookup address information: Name or service not known");
        assert_eq!(error_text(&error), "Name or service not known");
    }
    #[test]
    fn persistent_connection_preserves_binary_commands_and_buffered_replies() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let config = Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            ..Config::default()
        };
        let worker = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(stream);
            assert_eq!(
                resp::read_reply(&mut reader).unwrap(),
                Reply::Array(vec![
                    Reply::Bulk(b"ECHO".to_vec()),
                    Reply::Bulk(b"a\0\xff".to_vec())
                ])
            );
            reader
                .get_mut()
                .write_all(b"$3\r\na\0\xff\r\n+NEXT\r\n")
                .unwrap();
        });
        let mut session = Session::connect(&config).unwrap();
        assert_eq!(
            session
                .command(&[b"ECHO".to_vec(), b"a\0\xff".to_vec()])
                .unwrap(),
            Reply::Bulk(b"a\0\xff".to_vec())
        );
        assert_eq!(session.read().unwrap(), Reply::Simple(b"NEXT".to_vec()));
        worker.join().unwrap();
    }

    #[test]
    fn failed_database_selection_remains_pending_after_authentication() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let config = Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            ..Config::default()
        };
        let worker = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(stream);
            let mut commands = Vec::new();
            for response in [
                b"-NOAUTH Authentication required.\r\n".as_slice(),
                b"+OK\r\n",
                b"+OK\r\n",
            ] {
                commands.push(resp::read_reply(&mut reader).unwrap());
                reader.get_mut().write_all(response).unwrap();
            }
            commands
        });
        let mut session = Session::connect(&config).unwrap();
        assert!(matches!(
            session.select_database(1).unwrap(),
            Some(Reply::Error(_))
        ));
        assert_eq!(session.selected_db, 0);
        session
            .command(&[b"AUTH".to_vec(), b"pw".to_vec()])
            .unwrap();
        assert_eq!(
            session.select_database(1).unwrap(),
            Some(Reply::Simple(b"OK".to_vec()))
        );
        assert!(session.select_database(1).unwrap().is_none());
        assert_eq!(
            worker.join().unwrap(),
            vec![
                Reply::Array(vec![
                    Reply::Bulk(b"SELECT".to_vec()),
                    Reply::Bulk(b"1".to_vec())
                ]),
                Reply::Array(vec![
                    Reply::Bulk(b"AUTH".to_vec()),
                    Reply::Bulk(b"pw".to_vec())
                ]),
                Reply::Array(vec![
                    Reply::Bulk(b"SELECT".to_vec()),
                    Reply::Bulk(b"1".to_vec())
                ])
            ]
        );
    }

    #[test]
    fn interrupted_partial_reply_is_retained_for_the_next_read() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let config = Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            ..Config::default()
        };
        let (sent_tx, sent_rx) = std::sync::mpsc::channel();
        let (resume_tx, resume_rx) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.write_all(b"$5\r\nhe").unwrap();
            sent_tx.send(()).unwrap();
            resume_rx
                .recv_timeout(std::time::Duration::from_secs(3))
                .unwrap();
            stream.write_all(b"llo\r\n").unwrap();
        });
        let mut session = Session::connect(&config).unwrap();
        sent_rx
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap();
        #[cfg(windows)]
        session.set_nonblocking(true).unwrap();
        #[cfg(not(windows))]
        session
            .set_read_timeout(Some(std::time::Duration::from_millis(20)))
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            assert!(matches!(
                session.read().unwrap_err().kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ));
            if !session.pending.is_empty() {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(session.pending, b"$5\r\nhe");
        resume_tx.send(()).unwrap();
        #[cfg(windows)]
        session.set_nonblocking(false).unwrap();
        session
            .set_read_timeout(Some(std::time::Duration::from_secs(3)))
            .unwrap();
        assert_eq!(session.read().unwrap(), Reply::Bulk(b"hello".to_vec()));
        worker.join().unwrap();
    }

    #[test]
    fn closed_connection_matches_hiredis_diagnostic() {
        assert_eq!(
            error_text(&io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "failed to fill whole buffer"
            )),
            "Server closed the connection"
        );
    }
}

#[cfg(all(test, windows))]
mod windows_pipe_port_regressions {
    use super::*;
    use std::os::windows::io::AsRawSocket;

    #[test]
    fn pipe_socket_accessor_borrows_the_live_tcp_socket() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut session = Session::connect(&Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            connect_timeout: 0.5,
            ..Config::default()
        })
        .unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let expected = match &session.stream {
            Transport::Tcp(stream) => stream.as_raw_socket(),
            _ => unreachable!(),
        };
        assert_eq!(session.raw_socket(), expected);
        session.send(&[b"PING".to_vec()]).unwrap();
        let mut bytes = [0; 14];
        peer.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"*1\r\n$4\r\nPING\r\n");
    }
    #[test]
    fn disconnect_plain_delivers_eof_while_session_is_alive_and_is_idempotent() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut session = Session::connect(&Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            connect_timeout: 0.5,
            ..Config::default()
        })
        .unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(std::time::Duration::from_millis(100)))
            .unwrap();
        // Observe EOF before any process exit or Session drop.
        session.disconnect_plain();
        assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
        assert!(matches!(session.stream, Transport::Closed));
        assert!(session.disconnect_plain());
        assert!(matches!(session.stream, Transport::Closed));
    }
    #[cfg(feature = "tls")]
    #[test]
    fn pipe_exit_closes_inner_socket_while_outer_tls_object_stays_alive() {
        use openssl::ssl::{Ssl, SslContextBuilder, SslMethod, SslStream};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut session = Session::connect(&Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            connect_timeout: 0.5,
            ..Config::default()
        })
        .unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(std::time::Duration::from_millis(100)))
            .unwrap();
        let context = SslContextBuilder::new(SslMethod::tls_client())
            .unwrap()
            .build();
        let inner = std::mem::replace(&mut session.stream, Transport::Closed);
        // A real OpenSSL SslStream/owned TCP, deliberately before handshake:
        // lifecycle assertion only; the external MemoryBIO fixture tests TLS.
        let wrapper = SslStream::new(Ssl::new(&context).unwrap(), inner).unwrap();
        let ssl_address = wrapper.ssl() as *const _;
        session.stream = Transport::Tls(Box::new(wrapper));
        assert!(!session.disconnect_plain());
        session.close_pipe_exit_socket();
        assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
        let Transport::Tls(wrapper) = &session.stream else {
            panic!("outer TLS dropped")
        };
        assert_eq!(wrapper.ssl() as *const _, ssl_address);
        assert!(matches!(wrapper.get_ref(), Transport::Closed));
        assert!(session.close_pipe_exit_socket());
        assert!(matches!(session.stream, Transport::Tls(_)));
    }
}
