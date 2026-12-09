//! Cranelift object-file codegen for the JZero compiler (Phase 1 programs).

use anyhow::{anyhow, Result};
use cranelift_codegen::ir::types;
use cranelift_codegen::ir::{AbiParam, InstBuilder};
use cranelift_codegen::ir::{Function, UserFuncName};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::Context as ClifContext;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataDescription, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use jzero_ir::{Module as IrModule, Terminator};
use std::path::Path;
use std::process::Command;
use target_lexicon::Triple;

pub struct CodegenOptions {
    pub triple: Triple,
}

impl Default for CodegenOptions {
    fn default() -> Self {
        Self {
            triple: Triple::host(),
        }
    }
}

/// Lower IR to an object file on disk.
pub fn compile_to_object(ir: &IrModule, path: &Path, opts: &CodegenOptions) -> Result<()> {
    let message = ir_message(ir)?;

    let mut flag_builder = settings::builder();
    flag_builder
        .set("is_pic", "false")
        .map_err(|e| anyhow!("set is_pic: {e}"))?;
    flag_builder
        .set("use_colocated_libcalls", "false")
        .map_err(|e| anyhow!("set use_colocated_libcalls: {e}"))?;
    let isa = cranelift_codegen::isa::lookup(opts.triple.clone())?
        .finish(settings::Flags::new(flag_builder))?;

    let builder = ObjectBuilder::new(isa, "jzero", cranelift_module::default_libcall_names())
        .map_err(|e| anyhow!("object builder: {e}"))?;
    let mut module = ObjectModule::new(builder);
    let ptr_ty = module.target_config().pointer_type();

    let mut puts_sig = module.make_signature();
    puts_sig.params.push(AbiParam::new(ptr_ty));
    puts_sig.returns.push(AbiParam::new(types::I32));
    let puts_id = module
        .declare_function("puts", Linkage::Import, &puts_sig)
        .map_err(|e| anyhow!("declare puts: {e}"))?;

    let mut main_sig = module.make_signature();
    main_sig.returns.push(AbiParam::new(types::I32));
    let main_id = module
        .declare_function("main", Linkage::Export, &main_sig)
        .map_err(|e| anyhow!("declare main: {e}"))?;

    let data_id = module
        .declare_data("msg", Linkage::Local, false, false)
        .map_err(|e| anyhow!("declare data: {e}"))?;

    let mut body = message;
    body.push('\n');
    body.push('\0');
    let mut data_desc = DataDescription::new();
    data_desc.define(body.into_bytes().into_boxed_slice());
    module
        .define_data(data_id, &data_desc)
        .map_err(|e| anyhow!("define_data payload: {e}"))?;

    let mut ctx = ClifContext::new();
    ctx.func = Function::with_name_signature(
        UserFuncName::user(0, main_id.as_u32()),
        main_sig,
    );
  let global = module.declare_data_in_func(data_id, &mut ctx.func);

    let mut func_ctx = FunctionBuilderContext::new();
    {
        let mut builder = FunctionBuilder::new(&mut ctx.func, &mut func_ctx);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        builder.seal_all_blocks();

        let ptr = builder.ins().global_value(ptr_ty, global);
        let puts_ref = module.declare_func_in_func(puts_id, &mut builder.func);
        builder.ins().call(puts_ref, &[ptr]);
        let zero = builder.ins().iconst(types::I32, 0);
        builder.ins().return_(&[zero]);
        builder.finalize();
    }

    module
        .define_function(main_id, &mut ctx)
        .map_err(|e| anyhow!("define_function main: {e}"))?;

    let product = module.finish();
    let blob = product
        .emit()
        .map_err(|e| anyhow!("emit object: {e}"))?;
    std::fs::write(path, blob).map_err(|e| anyhow!("write object: {e}"))?;
    Ok(())
}

fn ir_message(ir: &IrModule) -> Result<String> {
    let func = ir
        .functions
        .iter()
        .find(|f| f.name == "main")
        .ok_or_else(|| anyhow!("missing main in IR"))?;
    let block = func
        .blocks
        .first()
        .ok_or_else(|| anyhow!("main has no blocks"))?;
    match &block.terminator {
        Terminator::PrintlnStr { value } => Ok(value.clone()),
        Terminator::Return => Err(anyhow!("main must print in Phase 1")),
    }
}

/// Link an object file into an executable using a host linker (`clang` or `cc`).
pub fn link_executable(object: &Path, output: &Path) -> Result<()> {
    let output_str = path_to_string(output)?;
    let object_str = path_to_string(object)?;

    if try_link(&["clang", &object_str, "-o", &output_str]) {
        return Ok(());
    }
    if try_link(&["cc", &object_str, "-o", &output_str]) {
        return Ok(());
    }
    if cfg!(windows) {
        let out_arg = format!("/OUT:{}", output_str);
        if try_link(&["link", object_str.as_str(), out_arg.as_str(), "libcmt.lib"]) {
            return Ok(());
        }
        if try_link(&["link", object_str.as_str(), out_arg.as_str(), "msvcrt.lib"]) {
            return Ok(());
        }
        if let Some(lld) = rust_lld_path() {
            let lld_str = path_to_string(&lld)?;
            if try_link(&[
                lld_str.as_str(),
                "-flavor",
                "link",
                object_str.as_str(),
                out_arg.as_str(),
                "msvcrt.lib",
            ]) {
                return Ok(());
            }
        }
    } else if let Some(lld) = rust_lld_path() {
        let lld_str = path_to_string(&lld)?;
        if try_link(&[
            lld_str.as_str(),
            &object_str,
            "-o",
            &output_str,
        ]) {
            return Ok(());
        }
    }

    Err(anyhow!(
        "no linker found (tried clang, cc, link). Object written to {}",
        object.display()
    ))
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

fn try_link(args: &[&str]) -> bool {
    Command::new(args[0])
        .args(&args[1..])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn path_to_string(path: &Path) -> Result<String> {
    path.to_str()
        .map(|s| s.to_owned())
        .ok_or_else(|| anyhow!("non-UTF-8 path {}", path.display()))
}

pub fn compile_and_link(ir: &IrModule, output: &Path) -> Result<()> {
    let suffix = if cfg!(windows) { ".obj" } else { ".o" };
    let tmp = tempfile::Builder::new()
        .suffix(suffix)
        .tempfile_in(output.parent().unwrap_or(Path::new(".")))?;
    compile_to_object(ir, tmp.path(), &CodegenOptions::default())?;
    link_executable(tmp.path(), output)
}