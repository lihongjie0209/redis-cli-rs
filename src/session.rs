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
        let stream: Box<dyn Stream> =
            Box::new(TcpStream::connect((config.host.as_str(), config.port))?);
        Ok(Self {
            stream: BufReader::new(stream),
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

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
