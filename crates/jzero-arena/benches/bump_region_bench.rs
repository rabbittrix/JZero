use criterion::{BenchmarkId, Criterion, black_box, criterion_group, criterion_main};
use jzero_arena::BumpRegion;

fn bench_bump_vs_vec(c: &mut Criterion) {
    let mut group = c.benchmark_group("phase2_alloc");
    let allocs = 256usize;
    let elem_size = 4;
    let words = 8usize;

    group.bench_with_input(BenchmarkId::new("bump_region", allocs), &allocs, |b, &n| {
        b.iter(|| {
            let mut slab = vec![0u8; 256 * 1024];
            let mut region = BumpRegion::new(&mut slab);
            for _ in 0..n {
                black_box(region.alloc_array(elem_size, words));
            }
        });
    });

    group.bench_with_input(BenchmarkId::new("vec_push", allocs), &allocs, |b, &n| {
        b.iter(|| {
            let mut v = Vec::with_capacity(n);
            for i in 0..n {
                v.push(vec![i as i32; words]);
            }
            black_box(v);
        });
    });
    group.finish();
}

criterion_group!(benches, bench_bump_vs_vec);
criterion_main!(benches);
