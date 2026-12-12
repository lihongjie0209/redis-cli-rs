//! A persistent CLI connection; commands share authentication and database state.
use crate::args::Config;
use crate::resp::{self, Reply};
use std::io::{self, BufReader, Read, Write};
use std::net::TcpStream;
#[cfg(unix)]
use std::os::unix::net::UnixStream;

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

pub struct Session {
    stream: BufReader<Box<dyn Stream>>,
}

impl Session {
    pub fn connect(config: &Config) -> io::Result<Self> {
        #[cfg(unix)]
        let stream: Box<dyn Stream> = if let Some(path) = &config.socket_bytes {
            use std::os::unix::ffi::OsStrExt;
            Box::new(UnixStream::connect(std::ffi::OsStr::from_bytes(path))?)
        } else {
            Box::new(TcpStream::connect((config.host.as_str(), config.port))?)
        };
        #[cfg(not(unix))]
        let stream: Box<dyn Stream> = Box::new(TcpStream::connect((config.host.as_str(), config.port))?);
        Ok(Self { stream: BufReader::new(stream) })
    }

    pub fn send(&mut self, args: &[Vec<u8>]) -> io::Result<()> {
        resp::write_command(self.stream.get_mut(), args)?;
        self.stream.get_mut().flush()
    }

    pub fn read(&mut self) -> io::Result<Reply> {
        resp::read_reply(&mut self.stream)
    }

    pub fn command(&mut self, args: &[Vec<u8>]) -> io::Result<Reply> {
        self.send(args)?;
        self.read()
    }
}

/// Convert OS errors into the corresponding libc message style used by hiredis.
pub fn error_text(error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::UnexpectedEof {
        return "Server closed the connection".to_owned();
    }
    let text = error.to_string();
    text.split(" (os error ").next().unwrap_or(&text).to_owned()
}
