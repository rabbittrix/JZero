//! Criterion throughput for Kafka extract scan (JVM-style vs JZero-notrap).

use bumpalo::Bump;
use criterion::{Criterion, black_box, criterion_group, criterion_main};
use jzero_benchmarks::kafka_extract::{
    PAYLOAD_BYTES, alloc_payload_in_arena, scan_jvm_style, scan_jzero_notrap,
};

fn bench_jvm_style(c: &mut Criterion) {
    let arena = Bump::new();
    let payload = alloc_payload_in_arena(&arena);
    c.bench_function("kafka_extract_jvm_style_checked", |b| {
        b.iter(|| scan_jvm_style(black_box(payload)))
    });
}

fn bench_notrap(c: &mut Criterion) {
    let arena = Bump::new();
    let payload = alloc_payload_in_arena(&arena);
    c.bench_function("kafka_extract_jzero_notrap", |b| {
        b.iter(|| scan_jzero_notrap(black_box(payload)))
    });
}

fn bench_payload_size_sanity(c: &mut Criterion) {
    c.bench_function("kafka_extract_payload_bytes", |b| {
        b.iter(|| black_box(PAYLOAD_BYTES))
    });
}

criterion_group!(
    benches,
    bench_jvm_style,
    bench_notrap,
    bench_payload_size_sanity
);
criterion_main!(benches);
