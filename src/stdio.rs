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
    #[cfg(target_os = "macos")]
    fn file(&self) -> *mut libc::FILE {
        unsafe extern "C" {
            static __stdoutp: *mut libc::FILE;
            static __stderrp: *mut libc::FILE;
        }
        // SAFETY: these public Darwin stdio pointers refer to libc-owned
        // process streams. No FILE layout or ownership is assumed here.
        unsafe {
            match self.0 {
                Channel::Out => __stdoutp,
                Channel::Err => __stderrp,
            }
        }
    }
    #[cfg(windows)]
    fn file(&self) -> *mut libc::FILE {
        windows_crt::initialize();
        // SAFETY: these standard CRT stream indices have process lifetime.
        unsafe {
            windows_crt::__acrt_iob_func(match self.0 {
                Channel::Out => 1,
                Channel::Err => 2,
            })
        }
    }
}
impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            // SAFETY: the slice is readable for its length and libc owns the
            // live FILE. It handles buffering, locking, errno and SIGPIPE.
            unsafe { libc::fwrite(bytes.as_ptr().cast(), 1, bytes.len(), self.file()) };
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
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
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            // SAFETY: this is a libc-owned process FILE; upstream ignores the
            // fflush result, including inherited-SIGPIPE-ignore write errors.
            unsafe { libc::fflush(self.file()) };
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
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

#[cfg(windows)]
mod windows_crt {
    unsafe extern "C" {
        pub(super) fn __acrt_iob_func(index: libc::c_uint) -> *mut libc::FILE;
        pub(super) fn _fileno(file: *mut libc::FILE) -> libc::c_int;
        pub(super) fn _setmode(fd: libc::c_int, mode: libc::c_int) -> libc::c_int;
    }
    pub(super) fn set_binary(file: *mut libc::FILE) {
        // SAFETY: only process-owned standard streams or an owned test FILE
        // reach here. _O_BINARY (fcntl.h) preserves the CLI's raw LF/NUL/FF.
        // Like source fwrite/fflush, descriptor-mode errors are ignored.
        unsafe { _setmode(_fileno(file), libc::O_BINARY) };
    }
    pub(super) fn initialize() {
        static INITIALIZE: std::sync::Once = std::sync::Once::new();
        INITIALIZE.call_once(|| {
            // SAFETY: the public CRT accessor returns its own FILE objects;
            // no private layout, pointer arithmetic or ownership transfer.
            unsafe {
                set_binary(__acrt_iob_func(1));
                set_binary(__acrt_iob_func(2));
            }
        });
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::windows_crt;
    unsafe extern "C" {
        fn _filelengthi64(fd: libc::c_int) -> i64;
    }
    struct TemporaryFile(*mut libc::FILE);
    impl Drop for TemporaryFile {
        fn drop(&mut self) {
            // SAFETY: the test exclusively owns this successful tmpfile.
            unsafe { libc::fclose(self.0) };
        }
    }
    #[test]
    fn binary_file_holds_bytes_until_flush_and_preserves_lf_nul_ff() {
        // SAFETY: all FILE calls use this owned temporary FILE and valid slices.
        unsafe {
            let raw = libc::tmpfile();
            assert!(!raw.is_null());
            let file = TemporaryFile(raw);
            // CRT owns the full buffer, including on assertion unwind.
            assert_eq!(
                libc::setvbuf(file.0, std::ptr::null_mut(), libc::_IOFBF, 4096),
                0
            );
            let fd = windows_crt::_fileno(file.0);
            assert!(fd >= 0);
            assert_ne!(windows_crt::_setmode(fd, libc::O_TEXT), -1); // controlled O_TEXT
            windows_crt::set_binary(file.0);
            let payload = b"\n\0\xff\r\n";
            assert_eq!(
                libc::fwrite(payload.as_ptr().cast(), 1, payload.len(), file.0),
                payload.len()
            );
            assert_eq!(_filelengthi64(fd), 0, "FILE must retain the pending bytes");
            assert_eq!(libc::fflush(file.0), 0);
            assert_eq!(_filelengthi64(fd), payload.len() as i64);
            assert_eq!(libc::fseek(file.0, 0, libc::SEEK_SET), 0);
            let mut actual = [0; 5];
            assert_eq!(
                libc::fread(actual.as_mut_ptr().cast(), 1, actual.len(), file.0),
                actual.len()
            );
            assert_eq!(&actual, payload);
            drop(file);
        }
    }
}
