use criterion::{Criterion, black_box, criterion_group, criterion_main};
use jzero_ir::{BasicBlock, Function, Inst, Module, Terminator};
use jzero_optimizer::OptPipeline;

fn sample_module() -> Module {
    Module {
        name: "Bench".into(),
        functions: vec![Function {
            name: "main".into(),
            params: vec![],
            view_metadata: vec![],
            value_types: vec![],
            blocks: vec![BasicBlock {
                name: "entry".into(),
                insts: vec![Inst::Nop],
                terminator: Terminator::PrintlnStr {
                    value: "bench".into(),
                },
            }],
        }],
    }
}

fn bench_phase1_pipeline(c: &mut Criterion) {
    let pipeline = OptPipeline::phase1();
    c.bench_function("opt_pipeline_phase1", |b| {
        b.iter(|| pipeline.run(black_box(sample_module())));
    });
}

criterion_group!(benches, bench_phase1_pipeline);
criterion_main!(benches);
