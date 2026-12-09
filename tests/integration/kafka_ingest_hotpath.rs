use jzero_codegen::compile_program_and_link;
use jzero_parser::parse_source;
use jzero_types::type_check;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn compile_kafka_ingest_hotpath() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/kafka-consumer/java/IngestHotPath.java");
    let source = std::fs::read_to_string(&path).expect("read demo source");
    let program = parse_source(&source).expect("parse");
    let checked = type_check(program).expect("types");

    let dir = tempfile::tempdir().expect("tempdir");
    #[cfg(windows)]
    let out = dir.path().join("ingest.exe");
    #[cfg(not(windows))]
    let out = dir.path().join("ingest");

    compile_program_and_link(&checked.program, &out).expect("compile and link");

    let output = Command::new(&out).output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("IngestHotPath native golden ok"),
        "stdout: {stdout}"
    );
}