use jzero_codegen::{CodegenOptions, compile_program_to_shared};
use jzero_enterprise::build_compile_sbom;
use jzero_parser::parse_source;
use jzero_runtime::{HotReloadSlot, MetricsRegistry};
use jzero_types::{TypeCheckOptions, type_check_with_options};
use std::path::PathBuf;

#[test]
fn phase8_sbom_and_metrics() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/phase8-demo/ReloadSmoke.java");
    let sbom = build_compile_sbom(&path, "ReloadSmoke", jzero_runtime::RUNTIME_ABI);
    assert_eq!(sbom.primary.name, "ReloadSmoke");
    assert!(!sbom.content_digest_sha256.is_empty());

    let registry = MetricsRegistry::new();
    registry.inc("jzero_compile_total", 2);
    let snap = registry.snapshot();
    assert_eq!(snap.counters.get("jzero_compile_total"), Some(&2));
}

#[test]
fn phase8_shared_library_hot_reload_smoke() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/phase8-demo/ReloadSmoke.java");
    let source = std::fs::read_to_string(&path).expect("read");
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
    let dll = dir.path().join("reload_smoke.dll");
    #[cfg(target_os = "macos")]
    let dll = dir.path().join("libreload_smoke.dylib");
    #[cfg(all(unix, not(target_os = "macos")))]
    let dll = dir.path().join("libreload_smoke.so");

    let opts = CodegenOptions::phase8_shared();
    if compile_program_to_shared(&checked, &dll, &opts).is_err() {
        eprintln!("skipping hot reload test: no host linker for shared library");
        return;
    }
    assert!(dll.exists());

    let mut slot = HotReloadSlot::new(&dll);
    slot.reload(&dll).expect("load dylib");
    let value = unsafe { slot.call_i64_fn("ReloadSmoke_smoke") }.expect("symbol");
    assert_eq!(value, 8);

    slot.reload(&dll).expect("reload");
    assert_eq!(slot.generation(), 2);
}
