//! Lightweight metrics registry for host runtimes (Phase 8).

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Named counter stored as JSON for enterprise dashboards.
#[derive(Debug, Default)]
pub struct MetricsRegistry {
    counters: Mutex<BTreeMap<String, AtomicU64>>,
}

impl MetricsRegistry {
    pub const fn new() -> Self {
        Self {
            counters: Mutex::new(BTreeMap::new()),
        }
    }

    pub fn inc(&self, name: &str, delta: u64) {
        let mut guard = self.counters.lock();
        let entry = guard
            .entry(name.to_string())
            .or_insert_with(|| AtomicU64::new(0));
        entry.fetch_add(delta, Ordering::Relaxed);
    }

    pub fn set(&self, name: &str, value: u64) {
        let mut guard = self.counters.lock();
        let entry = guard
            .entry(name.to_string())
            .or_insert_with(|| AtomicU64::new(0));
        entry.store(value, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> MetricsSnapshot {
        let guard = self.counters.lock();
        let counters = guard
            .iter()
            .map(|(k, v)| (k.clone(), v.load(Ordering::Relaxed)))
            .collect();
        MetricsSnapshot {
            schema: "jzero/metrics/1".into(),
            counters,
        }
    }

    pub fn export_json(&self) -> String {
        serde_json::to_string(&self.snapshot()).expect("metrics json")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetricsSnapshot {
    pub schema: String,
    pub counters: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompileTraceEvent {
    pub schema: String,
    pub phase: String,
    /// Whole milliseconds (floats are not `Eq`, so traces use integers).
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
}

impl CompileTraceEvent {
    pub fn new(phase: impl Into<String>, duration_ms: u64) -> Self {
        Self {
            schema: "jzero/trace/1".into(),
            phase: phase.into(),
            duration_ms,
            class: None,
        }
    }

    pub fn with_class(mut self, class: impl Into<String>) -> Self {
        self.class = Some(class.into());
        self
    }
}

/// Process-wide metrics used by examples and hosts.
pub static GLOBAL_METRICS: MetricsRegistry = MetricsRegistry::new();
