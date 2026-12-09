use jzero_codegen::{CodegenOptions, compile_program_and_link_with};
use jzero_parser::parse_source;
use jzero_types::type_check;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn compile_phase3_sum_bench() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/phase3-demo/Phase3SumBench.java");
    let source = std::fs::read_to_string(&path).expect("read demo source");
    let program = parse_source(&source).expect("parse");
    let checked = type_check(program).expect("types");

    let dir = tempfile::tempdir().expect("tempdir");
    #[cfg(windows)]
    let out = dir.path().join("phase3.exe");
    #[cfg(not(windows))]
    let out = dir.path().join("phase3");

    compile_program_and_link_with(&checked, &out, &CodegenOptions::phase3())
        .expect("compile and link");

    let output = Command::new(&out).output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Phase 3 simd ok"), "stdout: {stdout}");
}
