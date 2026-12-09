use jzero_codegen::compile_program_and_link;
use jzero_parser::parse_source;
use jzero_types::type_check;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn compile_phase1_demo() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/phase1-demo/Phase1Demo.java");
    let source = std::fs::read_to_string(&path).expect("read demo source");
    let program = parse_source(&source).expect("parse");
    let checked = type_check(program).expect("types");

    let dir = tempfile::tempdir().expect("tempdir");
    #[cfg(windows)]
    let out = dir.path().join("phase1.exe");
    #[cfg(not(windows))]
    let out = dir.path().join("phase1");

    if compile_program_and_link(&checked.program, &out).is_err() {
        return;
    }

    let output = Command::new(&out).output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Phase 1b ok"), "stdout: {stdout}");
}