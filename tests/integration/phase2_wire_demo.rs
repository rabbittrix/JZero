use jzero_codegen::compile_program_and_link;
use jzero_parser::parse_source;
use jzero_types::type_check;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn compile_phase2_wire_demo() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/phase2-demo/Phase2WireDemo.java");
    let source = std::fs::read_to_string(&path).expect("read demo source");
    let program = parse_source(&source).expect("parse");
    let checked = type_check(program).expect("types");

    let dir = tempfile::tempdir().expect("tempdir");
    #[cfg(windows)]
    let out = dir.path().join("wire.exe");
    #[cfg(not(windows))]
    let out = dir.path().join("wire");

    compile_program_and_link(&checked, &out).expect("compile and link");

    let output = Command::new(&out).output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Phase 2 wire bind ok"), "stdout: {stdout}");
}
