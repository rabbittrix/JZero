use jzero_codegen::{CodeGenerator, CodegenOptions, compile_program_and_link};
use jzero_parser::parse_source;
use jzero_runtime::{RequestLine, backend_name};
use jzero_types::{TypeCheckOptions, type_check, type_check_with_options};
use std::path::PathBuf;

const MAGIC: i32 = 0x4A5A3031;

#[test]
fn phase5_runtime_http_payload_io() {
    let line = RequestLine::parse("GET /health HTTP/1.1").expect("parse");
    assert_eq!(line.path, "/health");
    assert!(!backend_name().is_empty());

    let wire = {
        let mut buf = [0u8; 20];
        for (i, v) in [MAGIC, 42, 275_000, 3, 1].iter().enumerate() {
            buf[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        buf
    };
    assert!(jzero_runtime::I32PayloadView::from_wire_bytes(&wire).is_some());
}

#[test]
fn compile_ingest_scoring_library_object() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/kafka-consumer/java/IngestScoring.java");
    let source = std::fs::read_to_string(&path).expect("read IngestScoring");
    let program = parse_source(&source).expect("parse");
    let checked = type_check_with_options(
        program,
        TypeCheckOptions {
            require_main: false,
        },
    )
    .expect("types");

    let dir = tempfile::tempdir().expect("tempdir");
    #[cfg(windows)]
    let obj = dir.path().join("ingest_scoring.obj");
    #[cfg(not(windows))]
    let obj = dir.path().join("ingest_scoring.o");

    CodeGenerator::with_options(CodegenOptions::phase3())
        .expect("isa")
        .compile_program(&checked, &obj)
        .expect("object");

    assert!(obj.exists());
    assert!(obj.metadata().unwrap().len() > 0);
}

#[test]
fn ingest_hotpath_golden_still_matches_contract() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/kafka-consumer/java/IngestHotPath.java");
    let source = std::fs::read_to_string(&path).expect("read");
    let program = parse_source(&source).expect("parse");
    let checked = type_check(program).expect("types");

    let dir = tempfile::tempdir().expect("tempdir");
    #[cfg(windows)]
    let out = dir.path().join("ingest.exe");
    #[cfg(not(windows))]
    let out = dir.path().join("ingest");

    compile_program_and_link(&checked, &out).expect("compile and link");
    let output = std::process::Command::new(&out).output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("IngestHotPath native golden ok"),
        "stdout: {stdout}"
    );
}
