//! M:N scheduler for the JZero compiler — Phase 5 placeholder.

pub use jzero_arena::Arena;
pub use jzero_runtime::{Mutex, RUNTIME_ABI};
pub use parking_lot::RwLock;

#[derive(Debug, Default)]
pub struct Scheduler {
    workers: usize,
}

impl Scheduler {
    pub fn new(workers: usize) -> Self {
        Self { workers }
    }

    pub fn worker_count(&self) -> usize {
        self.workers
    }
}
