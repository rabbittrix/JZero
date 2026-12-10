use criterion::{Criterion, black_box, criterion_group, criterion_main};
use jzero_codegen::{CodegenOptions, compile_to_object};
use jzero_ir::{BasicBlock, Function, Inst, Module, Terminator};
use std::path::Path;

fn sample_ir() -> Module {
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

fn bench_compile_object(c: &mut Criterion) {
    let dir = tempfile::tempdir().expect("tempdir");
    let object = dir.path().join("bench.o");
    let ir = sample_ir();
    let opts = CodegenOptions::default();

    c.bench_function("compile_to_object", |b| {
        b.iter(|| {
            compile_to_object(
                black_box(&ir),
                black_box(Path::new(&object)),
                black_box(&opts),
            )
            .expect("codegen")
        });
    });
}

criterion_group!(benches, bench_compile_object);
criterion_main!(benches);
