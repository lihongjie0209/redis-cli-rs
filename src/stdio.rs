//! The CLI uses libc FILE buffering and ignores printf/fwrite failures.
//!
//! Keep raw terminal editing and replication payload writes on their file
//! descriptors. These streams are for the upstream's stdio output paths.
use std::fmt;
use std::io::{self, IsTerminal, Write};

#[derive(Clone, Copy)]
enum Channel {
    Out,
    Err,
}

#[derive(Clone, Copy)]
pub struct Output(Channel);

pub fn stdout() -> Output {
    Output(Channel::Out)
}
pub fn stderr() -> Output {
    Output(Channel::Err)
}

impl Output {
    pub fn lock(&self) -> Self {
        // libc serializes each FILE operation. The CLI emits on its main
        // thread; no Rust mutex may survive a source-compatible abort path.
        *self
    }
    pub fn is_terminal(&self) -> bool {
        match self.0 {
            Channel::Out => io::stdout().is_terminal(),
            Channel::Err => io::stderr().is_terminal(),
        }
    }
    #[cfg(target_os = "linux")]
    fn file(&self) -> *mut libc::FILE {
        unsafe extern "C" {
            #[link_name = "stdout"]
            static C_STDOUT: *mut libc::FILE;
            #[link_name = "stderr"]
            static C_STDERR: *mut libc::FILE;
        }
        // SAFETY: libc initializes these process-global FILE objects before
        // Rust startup and owns them through process termination.
        unsafe {
            match self.0 {
                Channel::Out => C_STDOUT,
                Channel::Err => C_STDERR,
            }
        }
    }
}
impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        #[cfg(target_os = "linux")]
        {
            // SAFETY: the slice is readable for its length and libc owns the
            // live FILE. It handles buffering, locking, errno and SIGPIPE.
            unsafe { libc::fwrite(bytes.as_ptr().cast(), 1, bytes.len(), self.file()) };
        }
        #[cfg(not(target_os = "linux"))]
        match self.0 {
            Channel::Out => {
                let _ = io::stdout().write_all(bytes);
            }
            Channel::Err => {
                let _ = io::stderr().write_all(bytes);
            }
        }
        // Source printf/fwrite return values are ignored on these paths.
        // Raw payload writers, which check short writes, do not use Output.
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            // SAFETY: this is a libc-owned process FILE; upstream ignores the
            // fflush result, including inherited-SIGPIPE-ignore write errors.
            unsafe { libc::fflush(self.file()) };
        }
        #[cfg(not(target_os = "linux"))]
        match self.0 {
            Channel::Out => {
                let _ = io::stdout().flush();
            }
            Channel::Err => {
                let _ = io::stderr().flush();
            }
        }
        Ok(())
    }
}

#[doc(hidden)]
pub fn print(args: fmt::Arguments<'_>, newline: bool) {
    let mut out = stdout();
    let _ = out.write_fmt(args);
    if newline {
        let _ = out.write_all(b"\n");
    }
}
#[doc(hidden)]
pub fn eprint(args: fmt::Arguments<'_>, newline: bool) {
    let mut out = stderr();
    let _ = out.write_fmt(args);
    if newline {
        let _ = out.write_all(b"\n");
    }
}

#[macro_export]
macro_rules! cli_print {
    ($($args:tt)*) => { $crate::stdio::print(format_args!($($args)*), false) };
}
#[macro_export]
macro_rules! cli_println {
    () => { $crate::stdio::print(format_args!(""), true) };
    ($($args:tt)*) => { $crate::stdio::print(format_args!($($args)*), true) };
}
#[macro_export]
macro_rules! cli_eprint {
    ($($args:tt)*) => { $crate::stdio::eprint(format_args!($($args)*), false) };
}
#[macro_export]
macro_rules! cli_eprintln {
    () => { $crate::stdio::eprint(format_args!(""), true) };
    ($($args:tt)*) => { $crate::stdio::eprint(format_args!($($args)*), true) };
}
