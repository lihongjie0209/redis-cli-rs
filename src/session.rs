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
    pub selected_db: i64,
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
            selected_db: 0,
        })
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
