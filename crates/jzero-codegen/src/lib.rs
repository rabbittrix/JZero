//! JZero Codegen - Native code generation using Cranelift
//!
//! Compiles AST or lowered IR to native object code.

use cranelift_codegen::Context as ClifContext;
use cranelift_codegen::ir::types as clif_types;
use cranelift_codegen::ir::{AbiParam, Function, InstBuilder, UserFuncName};
use cranelift_codegen::isa::OwnedTargetIsa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataDescription, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
mod emit;
mod ir_views;
mod link;
mod simd;

pub use link::{
    LinkOptions, LtoMode, PgoMode, clang_link_extra_args, clang_shared_link_args,
    dylib_export_link_args,
};

use jzero_ir::{Module as IrModule, Terminator};
use jzero_optimizer::OptPipeline;
use jzero_types::CheckedProgram;
use std::path::Path;
use std::process::Command;
use target_lexicon::Triple;
use thiserror::Error;

pub use emit::exported_method_symbols;
pub use ir_views::{compile_ir_views_clif_text, count_kafka_body_traps, count_loop_body_brif};
pub use jzero_ast as ast;
pub use jzero_ir as ir;
pub use jzero_optimizer as optimizer;
pub use jzero_types;

pub type Result<T> = std::result::Result<T, CodegenError>;

#[derive(Error, Debug)]
pub enum CodegenError {
    #[error("Compilation error: {0}")]
    Compilation(String),

    #[error("Linking error: {0}")]
    Linking(String),

    #[error("missing main in IR")]
    MissingMain,

    #[error("main has no blocks")]
    MissingBlock,

    #[error("main must print in Phase 1")]
    NoPrintln,

    #[error("non-UTF-8 path: {0}")]
    NonUtf8Path(String),

    #[error("no linker found (tried clang, cc, link). Object written to {path}")]
    NoLinker { path: String },

    #[error(transparent)]
    Io(#[from] std::io::Error),
}

fn compile_err(error: impl Into<String>) -> CodegenError {
    CodegenError::Compilation(error.into())
}

/// AST-lowering code generator (Cranelift object module).
pub struct CodeGenerator {
    options: CodegenOptions,
}

impl CodeGenerator {
    pub fn new() -> Result<Self> {
        Ok(Self {
            options: CodegenOptions::phase3(),
        })
    }

    pub fn with_options(options: CodegenOptions) -> Result<Self> {
        Ok(Self {
            options: options.clone(),
        })
    }

    /// Emit a relocatable object file from a typed `Program` AST (Phase 1b).
    pub fn compile_program(
        &self,
        checked: &CheckedProgram,
        output_path: impl AsRef<Path>,
    ) -> Result<()> {
        emit::compile_program_ast(
            &checked.program,
            &checked.memory,
            output_path.as_ref(),
            &self.options,
        )
    }
}

// --- IR pipeline (bootstrap Hello World) ---

/// Cranelift codegen tuning (Phase 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptLevel {
    None,
    Speed,
}

#[derive(Clone)]
pub struct CodegenOptions {
    pub triple: Triple,
    pub opt_level: OptLevel,
    pub simd: bool,
    pub link: LinkOptions,
    /// Position-independent code (required for shared libraries / hot reload).
    pub position_independent: bool,
}

impl Default for CodegenOptions {
    fn default() -> Self {
        Self::phase3()
    }
}

impl CodegenOptions {
    pub fn phase3() -> Self {
        Self {
            triple: Triple::host(),
            opt_level: OptLevel::Speed,
            simd: simd::target_supports_i32x4_simd(&Triple::host()),
            link: LinkOptions::default(),
            // macOS PIE executables reject text relocs from non-PIC objects.
            position_independent: cfg!(target_os = "macos"),
        }
    }

    /// Phase 7 defaults: Cranelift speed + optional thin LTO at link (`link` field).
    pub fn phase7() -> Self {
        Self::phase3()
    }

    /// Phase 8 shared-library builds (PIC + host dylib link).
    pub fn phase8_shared() -> Self {
        let mut opts = Self::phase3();
        opts.position_independent = true;
        opts
    }
}

pub(crate) fn build_isa(triple: &Triple, opts: &CodegenOptions) -> Result<OwnedTargetIsa> {
    let mut flag_builder = settings::builder();
    let pic = if opts.position_independent {
        "true"
    } else {
        "false"
    };
    flag_builder
        .set("is_pic", pic)
        .map_err(|e| compile_err(format!("set is_pic: {e}")))?;
    flag_builder
        .set("use_colocated_libcalls", "false")
        .map_err(|e| compile_err(format!("set use_colocated_libcalls: {e}")))?;
    let opt = match opts.opt_level {
        OptLevel::None => "none",
        OptLevel::Speed => "speed",
    };
    flag_builder
        .set("opt_level", opt)
        .map_err(|e| compile_err(format!("set opt_level: {e}")))?;
    let flags = settings::Flags::new(flag_builder);

    let isa = if *triple == Triple::host() {
        cranelift_native::builder()
            .map_err(|e| compile_err(format!("native isa: {e}")))?
            .finish(flags)
            .map_err(|e| compile_err(format!("finish isa: {e}")))?
    } else {
        cranelift_codegen::isa::lookup(triple.clone())
            .map_err(|e| compile_err(format!("lookup isa: {e}")))?
            .finish(flags)
            .map_err(|e| compile_err(format!("finish isa: {e}")))?
    };
    Ok(isa)
}

/// Lower optimized IR to an object file on disk (bootstrap `puts` path).
pub fn compile_to_object(ir: &IrModule, path: &Path, opts: &CodegenOptions) -> Result<()> {
    let _ = tracing::debug_span!("compile_to_object", ?path).entered();
    let message = ir_message(ir)?;
    let isa = build_isa(&opts.triple, opts)?;

    let builder = ObjectBuilder::new(isa, "jzero", cranelift_module::default_libcall_names())
        .map_err(|e| compile_err(format!("object builder: {e}")))?;
    let mut module = ObjectModule::new(builder);
    let ptr_ty = module.target_config().pointer_type();

    let mut puts_sig = module.make_signature();
    puts_sig.params.push(AbiParam::new(ptr_ty));
    puts_sig.returns.push(AbiParam::new(clif_types::I32));
    let puts_id = module
        .declare_function("puts", Linkage::Import, &puts_sig)
        .map_err(|e| compile_err(format!("declare puts: {e}")))?;

    let mut main_sig = module.make_signature();
    main_sig.returns.push(AbiParam::new(clif_types::I32));
    let main_id = module
        .declare_function("main", Linkage::Export, &main_sig)
        .map_err(|e| compile_err(format!("declare main: {e}")))?;

    let data_id = module
        .declare_data("msg", Linkage::Local, false, false)
        .map_err(|e| compile_err(format!("declare data: {e}")))?;

    let mut body = message;
    body.push('\n');
    body.push('\0');
    let mut data_desc = DataDescription::new();
    data_desc.define(body.into_bytes().into_boxed_slice());
    module
        .define_data(data_id, &data_desc)
        .map_err(|e| compile_err(format!("define_data payload: {e}")))?;

    let mut ctx = ClifContext::new();
    ctx.func = Function::with_name_signature(UserFuncName::user(0, main_id.as_u32()), main_sig);
    let global = module.declare_data_in_func(data_id, &mut ctx.func);

    let mut func_ctx = FunctionBuilderContext::new();
    {
        let mut builder = FunctionBuilder::new(&mut ctx.func, &mut func_ctx);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        builder.seal_all_blocks();

        let ptr = builder.ins().global_value(ptr_ty, global);
        let puts_ref = module.declare_func_in_func(puts_id, builder.func);
        builder.ins().call(puts_ref, &[ptr]);
        let zero = builder.ins().iconst(clif_types::I32, 0);
        builder.ins().return_(&[zero]);
        builder.finalize();
    }

    module
        .define_function(main_id, &mut ctx)
        .map_err(|e| compile_err(format!("define_function main: {e}")))?;

    let product = module.finish();
    let blob = product
        .emit()
        .map_err(|e| CodegenError::Linking(e.to_string()))?;
    std::fs::write(path, blob)?;
    Ok(())
}

fn ir_message(ir: &IrModule) -> Result<String> {
    let func = ir
        .functions
        .iter()
        .find(|f| f.name == "main")
        .ok_or(CodegenError::MissingMain)?;
    let block = func.blocks.first().ok_or(CodegenError::MissingBlock)?;
    match &block.terminator {
        Terminator::PrintlnStr { value } => Ok(value.clone()),
        Terminator::Return { .. } | Terminator::Jump { .. } | Terminator::BranchIf { .. } => {
            Err(CodegenError::NoPrintln)
        }
    }
}

/// Link an object file into an executable using a host linker (`clang`, `cc`, or `link`).
pub fn link_executable(object: &Path, output: &Path) -> Result<()> {
    link_executable_with(object, output, &LinkOptions::default())
}

/// Link with Phase 7 LTO / PGO flags when the host toolchain supports them.
/// Link an object into a shared library (`.dll` / `.so` / `.dylib`).
pub fn link_shared_library_with(
    object: &Path,
    output: &Path,
    opts: &LinkOptions,
    exports: &[String],
) -> Result<()> {
    let output_str = path_to_string(output)?;
    let object_str = path_to_string(object)?;

    let mut clang_cmd = vec![
        "clang".to_string(),
        object_str.clone(),
        "-o".into(),
        output_str.clone(),
    ];
    clang_cmd.extend(link::clang_shared_link_args());
    clang_cmd.extend(link::dylib_export_link_args(exports));
    clang_cmd.extend(link::clang_link_extra_args(opts, output));

    if try_link_owned(&clang_cmd) {
        return Ok(());
    }

    let mut cc_cmd = vec![
        "cc".to_string(),
        object_str.clone(),
        "-o".into(),
        output_str.clone(),
    ];
    cc_cmd.extend(link::clang_shared_link_args());
    cc_cmd.extend(link::dylib_export_link_args(exports));
    cc_cmd.extend(link::clang_link_extra_args(opts, output));
    if try_link_owned(&cc_cmd) {
        return Ok(());
    }

    if cfg!(windows) {
        let out_arg = format!("/OUT:{output_str}");
        let mut msvc_args = vec![
            "link".to_string(),
            "/DLL".into(),
            object_str.clone(),
            out_arg.clone(),
            "msvcrt.lib".into(),
        ];
        msvc_args.extend(link::dylib_export_link_args(exports));
        msvc_args.extend(link::msvc_extra_args(opts));
        if try_link_owned(&msvc_args) {
            return Ok(());
        }
        if let Some(lld) = rust_lld_path() {
            let lld_str = path_to_string(&lld)?;
            let mut lld_args = vec![
                lld_str,
                "-flavor".into(),
                "link".into(),
                "/DLL".into(),
                object_str,
                out_arg,
                "msvcrt.lib".into(),
            ];
            lld_args.extend(link::dylib_export_link_args(exports));
            lld_args.extend(link::msvc_extra_args(opts));
            if try_link_owned(&lld_args) {
                return Ok(());
            }
        }
    }

    Err(CodegenError::NoLinker {
        path: object.display().to_string(),
    })
}

pub fn link_executable_with(object: &Path, output: &Path, opts: &LinkOptions) -> Result<()> {
    let output_str = path_to_string(output)?;
    let object_str = path_to_string(object)?;

    let mut clang_cmd = vec![
        "clang".to_string(),
        object_str.clone(),
        "-o".into(),
        output_str.clone(),
    ];
    clang_cmd.extend(link::clang_executable_link_args());
    clang_cmd.extend(link::clang_link_extra_args(opts, output));

    if try_link_owned(&clang_cmd) {
        return Ok(());
    }

    let mut cc_cmd = vec![
        "cc".to_string(),
        object_str.clone(),
        "-o".into(),
        output_str.clone(),
    ];
    cc_cmd.extend(link::clang_executable_link_args());
    cc_cmd.extend(link::clang_link_extra_args(opts, output));
    if try_link_owned(&cc_cmd) {
        return Ok(());
    }

    if cfg!(windows) {
        let out_arg = format!("/OUT:{output_str}");
        let mut msvc_args = vec![
            "link".to_string(),
            object_str.clone(),
            out_arg.clone(),
            "msvcrt.lib".into(),
        ];
        msvc_args.extend(link::msvc_extra_args(opts));
        if try_link_owned(&msvc_args) {
            return Ok(());
        }
        msvc_args[3] = "libcmt.lib".into();
        if try_link_owned(&msvc_args) {
            return Ok(());
        }
        if let Some(lld) = rust_lld_path() {
            let lld_str = path_to_string(&lld)?;
            let mut lld_args = vec![
                lld_str,
                "-flavor".into(),
                "link".into(),
                object_str.clone(),
                out_arg,
                "msvcrt.lib".into(),
            ];
            lld_args.extend(link::msvc_extra_args(opts));
            if try_link_owned(&lld_args) {
                return Ok(());
            }
        }
    } else if try_rust_lld_executable_link(&object_str, &output_str, opts, output) {
        return Ok(());
    }

    Err(CodegenError::NoLinker {
        path: object.display().to_string(),
    })
}

fn macos_lld_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        arch => arch,
    }
}

fn rust_toolchain_bin(name: &str) -> Option<std::path::PathBuf> {
    let output = Command::new("rustc")
        .args(["--print", "target-libdir"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let libdir = String::from_utf8(output.stdout).ok()?;
    let libdir = libdir.trim();
    let candidate = Path::new(libdir).join("..").join("bin").join(name);
    candidate.canonicalize().ok().filter(|p| p.exists())
}

fn try_rust_lld_executable_link(
    object_str: &str,
    output_str: &str,
    opts: &LinkOptions,
    output: &Path,
) -> bool {
    if cfg!(target_os = "macos") {
        let arch = macos_lld_arch();
        let flavors: &[&str] = if arch == "arm64" {
            &["darwinnew", "darwin"]
        } else {
            &["darwin", "darwinnew"]
        };
        if let Some(lld) = rust_lld_path() {
            let lld_str = match path_to_string(&lld) {
                Ok(s) => s,
                Err(_) => return false,
            };
            for flavor in flavors {
                let mut lld_args = vec![
                    lld_str.clone(),
                    "-flavor".into(),
                    (*flavor).into(),
                    "-arch".into(),
                    arch.into(),
                    object_str.into(),
                    "-o".into(),
                    output_str.into(),
                    "-lSystem".into(),
                ];
                lld_args.extend(link::clang_link_extra_args(opts, output));
                if try_link_owned(&lld_args) {
                    return true;
                }
            }
        }
        if let Some(ld64) = rust_toolchain_bin("ld64.lld") {
            let ld64_str = match path_to_string(&ld64) {
                Ok(s) => s,
                Err(_) => return false,
            };
            let mut lld_args = vec![
                ld64_str,
                "-arch".into(),
                arch.into(),
                object_str.into(),
                "-o".into(),
                output_str.into(),
                "-lSystem".into(),
            ];
            lld_args.extend(link::clang_link_extra_args(opts, output));
            return try_link_owned(&lld_args);
        }
        return false;
    }

    let Some(lld) = rust_lld_path() else {
        return false;
    };
    let lld_str = match path_to_string(&lld) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let mut lld_args = vec![lld_str, object_str.into(), "-o".into(), output_str.into()];
    lld_args.extend(link::clang_link_extra_args(opts, output));
    try_link_owned(&lld_args)
}

fn rust_lld_path() -> Option<std::path::PathBuf> {
    let output = Command::new("rustc")
        .args(["--print", "target-libdir"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let libdir = String::from_utf8(output.stdout).ok()?;
    let libdir = libdir.trim();
    let name = if cfg!(windows) {
        "rust-lld.exe"
    } else {
        "rust-lld"
    };
    let candidate = Path::new(libdir).join("..").join("bin").join(name);
    candidate.canonicalize().ok().filter(|p| p.exists())
}

fn try_link_owned(args: &[String]) -> bool {
    if args.is_empty() {
        return false;
    }
    Command::new(&args[0])
        .args(&args[1..])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn path_to_string(path: &Path) -> Result<String> {
    path.to_str()
        .map(|s| s.to_owned())
        .ok_or_else(|| CodegenError::NonUtf8Path(path.display().to_string()))
}

/// Optimize IR, emit an object file, and link a native executable.
pub fn compile_and_link(ir: &IrModule, output: &Path) -> Result<()> {
    compile_and_link_with(ir, output, &LinkOptions::default())
}

/// Like [`compile_and_link`] with explicit link-time options (Phase 7 LTO / PGO).
pub fn compile_and_link_with(ir: &IrModule, output: &Path, link: &LinkOptions) -> Result<()> {
    let ir = OptPipeline::phase1().run(ir.clone());
    let suffix = if cfg!(windows) { ".obj" } else { ".o" };
    let tmp = tempfile::Builder::new()
        .suffix(suffix)
        .tempfile_in(output.parent().unwrap_or(Path::new(".")))?;
    compile_to_object(&ir, tmp.path(), &CodegenOptions::default())?;
    link_executable_with(tmp.path(), output, link)
}

/// Compile a `Program` AST to an object file, then link (AST path; supports `println` bootstrap).
pub fn compile_program_and_link(checked: &CheckedProgram, output: &Path) -> Result<()> {
    compile_program_and_link_with(checked, output, &CodegenOptions::phase3())
}

/// Like [`compile_program_and_link`], with explicit [`CodegenOptions`] (Phase 3 CLI `--opt` / `--simd`).
pub fn compile_program_and_link_with(
    checked: &CheckedProgram,
    output: &Path,
    options: &CodegenOptions,
) -> Result<()> {
    let suffix = if cfg!(windows) { ".obj" } else { ".o" };
    let tmp = tempfile::Builder::new()
        .suffix(suffix)
        .tempfile_in(output.parent().unwrap_or(Path::new(".")))?;
    CodeGenerator::with_options(options.to_owned())?.compile_program(checked, tmp.path())?;
    link_executable_with(tmp.path(), output, &options.link)
}

/// Emit a shared library from a typed program (Phase 8 hot reload).
pub fn compile_program_to_shared(
    checked: &CheckedProgram,
    output: &Path,
    options: &CodegenOptions,
) -> Result<()> {
    let mut opts = options.clone();
    opts.position_independent = true;
    let exports = exported_method_symbols(&checked.program);
    let suffix = if cfg!(windows) { ".obj" } else { ".o" };
    let tmp = tempfile::Builder::new()
        .suffix(suffix)
        .tempfile_in(output.parent().unwrap_or(Path::new(".")))?;
    CodeGenerator::with_options(opts.clone())?.compile_program(checked, tmp.path())?;
    link_shared_library_with(tmp.path(), output, &opts.link, &exports)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jzero_parser::parse_source;

    #[test]
    fn test_codegen_creation() {
        let codegen = CodeGenerator::new();
        assert!(codegen.is_ok());
    }

    #[test]
    fn ast_codegen_emit_hello_object() {
        let src = r#"
public class HelloWorld {
    public static void main(String[] args) {
        System.out.println("Hello, JZero compiler!");
    }
}
"#;
        let program = parse_source(src).expect("parse");
        let checked = jzero_types::type_check(program).expect("types");
        let dir = tempfile::tempdir().expect("tempdir");
        let obj = dir.path().join("hello.obj");
        CodeGenerator::new()
            .expect("codegen")
            .compile_program(&checked, &obj)
            .expect("emit object");
        assert!(obj.metadata().unwrap().len() > 0);
    }
}
