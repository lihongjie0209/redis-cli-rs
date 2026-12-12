//! Preserve exec-time SIGPIPE policy before Rust's runtime changes it.
#[cfg(unix)]
mod unix {
    use std::sync::atomic::{AtomicBool, Ordering};
    static INHERITED_IGNORE: AtomicBool = AtomicBool::new(false);
    extern "C" fn capture() {
        let mut action = std::mem::MaybeUninit::<libc::sigaction>::uninit();
        // SAFETY: constructors run after libc initialization and before Rust
        // startup; sigaction initializes action on success. No allocation occurs.
        unsafe {
            if libc::sigaction(libc::SIGPIPE, std::ptr::null(), action.as_mut_ptr()) == 0 {
                INHERITED_IGNORE.store(
                    action.assume_init().sa_sigaction == libc::SIG_IGN,
                    Ordering::Relaxed,
                );
            }
        }
    }
    #[used]
    #[cfg_attr(
        target_vendor = "apple",
        unsafe(link_section = "__DATA,__mod_init_func")
    )]
    #[cfg_attr(not(target_vendor = "apple"), unsafe(link_section = ".init_array"))]
    static CAPTURE: extern "C" fn() = capture;
    pub fn restore() {
        // SAFETY: install only the inherited default/ignore policy.
        unsafe {
            libc::signal(
                libc::SIGPIPE,
                if INHERITED_IGNORE.load(Ordering::Relaxed) {
                    libc::SIG_IGN
                } else {
                    libc::SIG_DFL
                },
            );
        }
    }
}
pub fn restore_inherited_sigpipe() {
    #[cfg(unix)]
    unix::restore();
}
