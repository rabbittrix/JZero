use object::{Object, ObjectSymbol};
use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let repo = manifest.join("../../..");
    let java = manifest.join("../java/IngestScoring.java");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    #[cfg(windows)]
    let obj = out_dir.join("ingest_scoring.obj");
    #[cfg(not(windows))]
    let obj = out_dir.join("ingest_scoring.o");

    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let status = Command::new(&cargo)
        .current_dir(&repo)
        .args([
            "run",
            "-p",
            "jzero-aot-cli",
            "--release",
            "--",
            "compile",
            java.to_str().expect("java path utf8"),
            "--library",
            "--object",
            obj.to_str().expect("obj path utf8"),
            "--opt",
            "none",
            "-o",
            out_dir.join("_unused_exe").to_str().expect("dummy out utf8"),
        ])
        .status()
        .expect("spawn jzero compile for IngestScoring");

    if !status.success() {
        panic!(
            "jzero compile failed for {}; set CARGO_MANIFEST_DIR and build from a full JZero checkout",
            java.display()
        );
    }

    let obj_bytes = std::fs::read(&obj).expect("read ingest_scoring object");
    let obj_file = object::File::parse(&*obj_bytes).expect("parse object");
    let mut names = Vec::new();
    for sym in obj_file.symbols() {
        if let Ok(name) = sym.name() {
            if name.contains("IngestScoring") {
                names.push(name.to_string());
            }
        }
    }
    if !names.iter().any(|n| n == "IngestScoring_runGolden") {
        panic!(
            "object {} exports {:?}, missing IngestScoring_runGolden",
            obj.display(),
            names
        );
    }

    println!("cargo:rerun-if-changed={}", java.display());

    println!("cargo:rustc-link-arg={}", obj.display());
}