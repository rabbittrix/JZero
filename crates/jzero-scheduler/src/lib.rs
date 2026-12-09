//! M:N scheduler for the JZero compiler — Phase 5 placeholder.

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