//! Minimal runtime support for binaries produced by the JZero compiler.
//!
//! Phase 1 programs link against the platform C library (`puts` / `exit`).
//! Arena allocation and sync primitives wire in via `jzero-arena` and `parking_lot`.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod aot_link;
pub mod hot_reload;
mod http;
mod io;
pub mod observability;
mod payload;
mod view;

pub use aot_link::{ActionFn, ScoreFn, action_for_score, score_i32_words, score_wire_bytes};
pub use http::{RequestLine, listen_once, write_response};
pub use io::{IO_URING_ENABLED, IOCP_ENABLED, backend_name};
pub use jzero_arena::Arena;
pub use parking_lot::Mutex;
pub use payload::I32PayloadView;
pub use view::jzero_bind_i32_payload;

/// Runtime ABI version linked into object metadata (future use).
pub const RUNTIME_ABI: u32 = 2;

pub use hot_reload::{HotReloadError, HotReloadSlot};
pub use observability::{CompileTraceEvent, GLOBAL_METRICS, MetricsRegistry, MetricsSnapshot};
