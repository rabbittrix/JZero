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

pub use http::{listen_once, write_response, RequestLine};
pub use io::{backend_name, IOCP_ENABLED, IO_URING_ENABLED};
pub use jzero_arena::Arena;
pub use payload::I32PayloadView;
pub use aot_link::{action_for_score, score_i32_words, score_wire_bytes, ActionFn, ScoreFn};
pub use view::jzero_bind_i32_payload;
pub use parking_lot::Mutex;

/// Runtime ABI version linked into object metadata (future use).
pub const RUNTIME_ABI: u32 = 2;

pub use hot_reload::{HotReloadError, HotReloadSlot};
pub use observability::{CompileTraceEvent, MetricsRegistry, MetricsSnapshot, GLOBAL_METRICS};