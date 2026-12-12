//! Defined assertions from the pinned C CLI, preserving libc diagnostics.
use std::ffi::CStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Assertion {
    pub(crate) expression: &'static CStr,
    pub(crate) file: &'static CStr,
    pub(crate) line: u32,
    pub(crate) function: &'static CStr,
}

/// Invoke the source's intentional assertion failure; never flush Rust buffers.
pub(crate) fn fail(assertion: Assertion) -> ! {
    #[cfg(target_os = "linux")]
    {
        unsafe extern "C" {
            fn __assert_fail(
                assertion: *const libc::c_char,
                file: *const libc::c_char,
                line: libc::c_uint,
                function: *const libc::c_char,
            ) -> !;
        }
        // SAFETY: all strings are static, NUL-terminated CStr values; libc
        // owns reporting and the defined abort path, and never returns.
        unsafe {
            __assert_fail(
                assertion.expression.as_ptr(),
                assertion.file.as_ptr(),
                assertion.line,
                assertion.function.as_ptr(),
            )
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = assertion;
        // Non-Linux diagnostics remain unvalidated; preserve termination only.
        std::process::abort()
    }
}
