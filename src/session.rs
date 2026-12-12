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
            Self::Tls(stream) => stream.read(buf),
            #[cfg(unix)]
            Self::Unix(s) => s.read(buf),
        }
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

pub struct Session {
    stream: Transport,
    pending: Vec<u8>,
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
    }

    pub fn connect(config: &Config) -> io::Result<Self> {
        #[cfg(unix)]
        let stream = if let Some(path) = &config.socket_bytes {
            use std::os::unix::ffi::OsStrExt;
            Transport::Unix(UnixStream::connect(std::ffi::OsStr::from_bytes(path))?)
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
            stream,
            pending: Vec::new(),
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
    pub fn write_some(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stream.write(bytes)
    }

    pub fn write_raw(&mut self, data: &[u8]) -> io::Result<()> {
        self.stream.write_all(data)?;
        self.stream.flush()
    }

    pub fn read_raw(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.pending.is_empty() {
            let count = buf.len().min(self.pending.len());
            buf[..count].copy_from_slice(&self.pending[..count]);
            self.pending.drain(..count);
            return Ok(count);
        }
        self.stream.read(buf)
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
        resp::write_command(&mut self.stream, args)?;
        self.stream.flush()
    }

    pub fn read(&mut self) -> io::Result<Reply> {
        loop {
            let mut cursor = io::Cursor::new(self.pending.as_slice());
            match resp::read_reply(&mut cursor) {
                Ok(reply) => {
                    let consumed = cursor.position() as usize;
                    self.pending.drain(..consumed);
                    return Ok(reply);
                }
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {}
                Err(error) => return Err(error),
            }
            let mut bytes = [0; 16384];
            match self.stream.read(&mut bytes) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(count) => self.pending.extend_from_slice(&bytes[..count]),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
    }

    pub fn command(&mut self, args: &[Vec<u8>]) -> io::Result<Reply> {
        self.send(args)?;
        self.read()
    }
}

fn connect_tcp(config: &Config) -> io::Result<TcpStream> {
    use std::net::ToSocketAddrs;
    let mut last = io::Error::from(io::ErrorKind::AddrNotAvailable);
    for address in (config.host.as_str(), config.port).to_socket_addrs()? {
        // -4/-6 affect cluster hostname discovery only in the pinned CLI.
        let result = if config.connect_timeout > 0.0 && config.connect_timeout.is_finite() {
            TcpStream::connect_timeout(
                &address,
                std::time::Duration::from_secs_f64(config.connect_timeout.max(0.000001)),
            )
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
        return error_text(&io::Error::from_raw_os_error(libc::ETIMEDOUT));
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

    #[test]
    fn disconnect_closes_socket_and_discards_buffered_replies() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let config = Config {
            port: listener.local_addr().unwrap().port(),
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
        assert_eq!(
            error_text(&io::Error::from(io::ErrorKind::TimedOut)),
            "Connection timed out"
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
            port: listener.local_addr().unwrap().port(),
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
            port: listener.local_addr().unwrap().port(),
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
            port: listener.local_addr().unwrap().port(),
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
        session
            .set_read_timeout(Some(std::time::Duration::from_millis(20)))
            .unwrap();
        assert!(matches!(
            session.read().unwrap_err().kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
        ));
        resume_tx.send(()).unwrap();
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
