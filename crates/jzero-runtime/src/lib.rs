//! Minimal runtime support for binaries produced by the JZero compiler.
//!
//! Phase 1 programs link against the platform C library (`puts` / `exit`).
//! Arena allocation and sync primitives wire in via `jzero-arena` and `parking_lot`.

#![cfg_attr(not(feature = "std"), no_std)]

pub use jzero_arena::Arena;
pub use parking_lot::Mutex;

/// Runtime ABI version linked into object metadata (future use).
pub const RUNTIME_ABI: u32 = 1;

/// Linux `io_uring` integration is compiled when the `io_uring` feature is enabled.
pub const IO_URING_ENABLED: bool = cfg!(feature = "io_uring");