//! Platform async I/O backend selection (Phase 5).

/// Name of the I/O backend compiled into this binary.
pub fn backend_name() -> &'static str {
    if cfg!(all(target_os = "linux", feature = "io_uring")) {
        "io_uring"
    } else if cfg!(windows) {
        "iocp"
    } else if cfg!(target_os = "linux") {
        "poll"
    } else {
        "blocking"
    }
}

/// True when the build enables Linux `io_uring` (`jzero-aot-runtime` feature `io_uring`).
pub const IO_URING_ENABLED: bool = cfg!(all(feature = "io_uring", target_os = "linux"));

/// True on Windows (IOCP used by the host runtime and Tokio/IOCP stacks in production paths).
pub const IOCP_ENABLED: bool = cfg!(windows);
