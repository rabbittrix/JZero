//! Host linker flags (Phase 7 — LTO / LLVM-style PGO at link time).

use std::path::{Path, PathBuf};

/// Link-time optimization mode passed to `clang` / `link.exe` / `rust-lld`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LtoMode {
    #[default]
    None,
    Thin,
    Fat,
}

/// Profile-guided optimization at link (requires Clang for instrumentation merge on the host).
#[derive(Debug, Clone, Default)]
pub enum PgoMode {
    #[default]
    None,
    /// Emit LLVM profile bitcode hooks when linking (`-fprofile-instr-generate`).
    Instrument {
        /// Defaults to `default.profraw` next to the output binary.
        raw_profile: Option<PathBuf>,
    },
    /// Consume merged `.profdata` (`-fprofile-instr-use`).
    Use { profdata: PathBuf },
}

#[derive(Debug, Clone, Default)]
pub struct LinkOptions {
    pub lto: LtoMode,
    pub pgo: PgoMode,
}

impl LinkOptions {
    pub fn phase7_lto_thin() -> Self {
        Self {
            lto: LtoMode::Thin,
            pgo: PgoMode::None,
        }
    }
}

/// Extra flags when linking a relocatable object into a host executable.
pub fn clang_executable_link_args() -> Vec<String> {
    Vec::new()
}

/// Extra flags for `clang` / `cc` when linking JZero object files.
pub fn clang_link_extra_args(opts: &LinkOptions, output: &Path) -> Vec<String> {
    let mut args = Vec::new();
    match opts.lto {
        LtoMode::None => {}
        LtoMode::Thin => args.push("-flto=thin".into()),
        LtoMode::Fat => args.push("-flto".into()),
    }
    match &opts.pgo {
        PgoMode::None => {}
        PgoMode::Instrument { raw_profile } => {
            let path = raw_profile.clone().unwrap_or_else(|| {
                output.parent().unwrap_or(Path::new(".")).join(format!(
                    "{}.profraw",
                    output.file_stem().unwrap_or_default().to_string_lossy()
                ))
            });
            args.push(format!(
                "-fprofile-instr-generate={}",
                path.to_string_lossy()
            ));
        }
        PgoMode::Use { profdata } => {
            args.push(format!(
                "-fprofile-instr-use={}",
                profdata.to_string_lossy()
            ));
        }
    }
    args
}

/// Flags when linking a relocatable object into a shared library (Phase 8 hot reload).
pub fn clang_shared_link_args() -> Vec<String> {
    if cfg!(target_os = "macos") {
        vec!["-dynamiclib".into()]
    } else {
        vec!["-shared".into()]
    }
}

pub fn dylib_export_link_args(symbols: &[String]) -> Vec<String> {
    let mut args = Vec::new();
    for sym in symbols {
        if cfg!(windows) {
            args.push(format!("/EXPORT:{sym}"));
        } else if cfg!(target_os = "macos") {
            args.push(format!("-Wl,-exported_symbol,_${sym}"));
        } else {
            args.push(format!(
                "-Wl,--export-dynamic,-Wl,--export-dynamic-symbol,{sym}"
            ));
        }
    }
    args
}

pub(crate) fn msvc_extra_args(opts: &LinkOptions) -> Vec<String> {
    let mut args = Vec::new();
    match opts.lto {
        LtoMode::None => {}
        LtoMode::Thin | LtoMode::Fat => args.push("/LTCG".into()),
    }
    args
}
