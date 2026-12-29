//! The C library's own ways with memory. It keeps what the program is done with, for the next time, in pools for each thread: after a ride
//! that was more than 100 MB, for nothing.

/// Large pieces come from the system one by one from now on, and go back to it as soon as they are free.
pub fn sparing() {
    // SAFETY: it only changes how `malloc` works from here on, and may be called at any time.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[allow(unsafe_code)]
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 128 << 10);
    }
}

/// Gives back what is free now. Windows does that by itself.
pub fn give_back() {
    // SAFETY: it only touches memory that is free, and locks what it has to.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[allow(unsafe_code)]
    unsafe {
        libc::malloc_trim(0);
    }
}
