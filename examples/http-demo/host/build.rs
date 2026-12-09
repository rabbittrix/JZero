use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let repo = manifest.join("../../..");
    let java = manifest.join("../HealthService.java");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    #[cfg(windows)]
    let obj = out_dir.join("health_service.obj");
    #[cfg(not(windows))]
    let obj = out_dir.join("health_service.o");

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
            "-o",
            out_dir.join("_unused_exe").to_str().expect("dummy out utf8"),
        ])
        .status()
        .expect("spawn jzero compile for HealthService");

    if !status.success() {
        panic!("jzero compile failed for {}", java.display());
    }

    println!("cargo:rerun-if-changed={}", java.display());

    #[cfg(windows)]
    {
        let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
        let lib_path = out_dir.join("health_service.lib");
        let lib_out = format!("/OUT:{}", lib_path.display());
        let obj_arg = obj.to_str().expect("obj utf8");
        let lib_ok = Command::new("lib.exe")
            .args([&lib_out, obj_arg])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if lib_ok {
            println!("cargo:rustc-link-search=native={}", out_dir.display());
            println!("cargo:rustc-link-lib=static=health_service");
        } else {
            println!("cargo:rustc-link-arg={}", obj.display());
        }
    }

    #[cfg(not(windows))]
    {
        println!("cargo:rustc-link-arg={}", obj.display());
    }
}