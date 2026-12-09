use criterion::{Criterion, black_box, criterion_group, criterion_main};
use jzero_arena::Arena;

fn bench_alloc_u64(c: &mut Criterion) {
    c.bench_function("arena_alloc_u64", |b| {
        b.iter(|| {
            let arena = Arena::new();
            for i in 0..1024u64 {
                black_box(arena.alloc(i));
            }
        });
    });
}

criterion_group!(benches, bench_alloc_u64);
criterion_main!(benches);
