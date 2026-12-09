//! Minimal runtime support for generated binaries.
//!
//! Phase 1 programs link against the platform C library (`puts` / `exit`).
//! Future phases will embed arena, scheduler, and I/O here.

#![allow(dead_code)]

/// Runtime ABI version linked into object metadata (future use).
pub const RUNTIME_ABI: u32 = 1;