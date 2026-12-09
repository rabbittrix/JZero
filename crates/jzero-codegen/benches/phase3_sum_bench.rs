//! Reference `int[]` sum throughput (scalar vs SIMD-style chunks) for Phase 3 ROADMAP comparison.

use criterion::{Criterion, black_box, criterion_group, criterion_main};

const N: usize = 1024 * 64;

fn make_data() -> Vec<i32> {
    vec![1; N]
}

fn scalar_sum(data: &[i32]) -> i64 {
    let mut total = 0i64;
    for &v in data {
        total += i64::from(v);
    }
    total
}

fn chunked_sum(data: &[i32]) -> i64 {
    let mut total = 0i64;
    let chunks = data.chunks_exact(4);
    let tail = chunks.remainder();
    for c in chunks {
        total += i64::from(c[0]) + i64::from(c[1]) + i64::from(c[2]) + i64::from(c[3]);
    }
    for &v in tail {
        total += i64::from(v);
    }
    total
}

fn bench_scalar(c: &mut Criterion) {
    let data = make_data();
    c.bench_function("phase3_ref_scalar_sum", |b| {
        b.iter(|| scalar_sum(black_box(&data)))
    });
}

fn bench_chunked(c: &mut Criterion) {
    let data = make_data();
    c.bench_function("phase3_ref_chunked_sum", |b| {
        b.iter(|| chunked_sum(black_box(&data)))
    });
}

criterion_group!(phase3, bench_scalar, bench_chunked);
criterion_main!(phase3);
