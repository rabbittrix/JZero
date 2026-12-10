//! JZero vs JVM benchmark workloads (Phase D.3 / D.3.1).

pub mod harness;
pub mod kafka_extract;
pub mod workloads;

pub use harness::{
    BenchResult, LatencyPercentiles, SAMPLES, SEED, WARMUP, bench_full, bench_micro,
};
pub use kafka_extract::{
    EXTRACT_OPS, JVM_BOUNDS_CHECKS_PER_OP, PAYLOAD_BYTES, alloc_payload_in_arena,
    extract_order_id_jvm_style, extract_order_id_notrap, scan_jvm_style, scan_jzero_notrap,
};
