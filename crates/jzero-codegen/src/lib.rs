//! JZero Codegen - Native code generation using Cranelift
//!
//! Compiles AST or lowered IR to native object code.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types as clif_types;
use cranelift_codegen::ir::{AbiParam, Function, InstBuilder, UserFuncName};
use cranelift_codegen::isa::OwnedTargetIsa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::Context as ClifContext;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataDescription, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use jzero_ast::{
    BinOp, Block, Expr, ExprKind, Function as AstFunction, Literal, PrimitiveType, Program, Stmt,
    StmtKind, Type,
};
use jzero_ir::{Module as IrModule, Terminator};
use jzero_optimizer::OptPipeline;
use std::path::Path;
use std::process::Command;
use target_lexicon::Triple;
use thiserror::Error;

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
    triple: Triple,
}

impl CodeGenerator {
    pub fn new() -> Result<Self> {
        Ok(Self {
            triple: Triple::host(),
        })
    }

    /// Emit a relocatable object file from a typed `Program` AST.
    pub fn compile_program(&self, program: &Program, output_path: impl AsRef<Path>) -> Result<()> {
        let isa = build_isa(&self.triple)?;
        let builder = ObjectBuilder::new(isa, "jzero_program", cranelift_module::default_libcall_names())
            .map_err(|e| compile_err(e.to_string()))?;
        let mut module = ObjectModule::new(builder);

        let mut symbol_id = 0usize;

        for function in &program.functions {
            self.compile_function(&mut module, function, &mut symbol_id)?;
        }

        for class in &program.classes {
            for method in &class.methods {
                self.compile_function(&mut module, method, &mut symbol_id)?;
            }
        }

        let product = module.finish();
        let bytes = product
            .emit()
            .map_err(|e| CodegenError::Linking(e.to_string()))?;
        std::fs::write(output_path, bytes)?;
        Ok(())
    }

    fn compile_function(
        &self,
        module: &mut ObjectModule,
        function: &AstFunction,
        symbol_id: &mut usize,
    ) -> Result<()> {
        let is_c_main = function.name == "main"
            && function.is_static
            && function.return_type == Type::Void;

        let mut sig = module.make_signature();
        if is_c_main {
            sig.returns.push(AbiParam::new(clif_types::I32));
        } else {
            for param in &function.params {
                let param_type = self.type_to_clif_type(&param.type_ann);
                sig.params.push(AbiParam::new(param_type));
            }
            if function.return_type != Type::Void {
                let return_type = self.type_to_clif_type(&function.return_type);
                sig.returns.push(AbiParam::new(return_type));
            }
        }

        let export_name = if is_c_main {
            "main"
        } else {
            &function.name
        };

        let func_id = module
            .declare_function(export_name, Linkage::Export, &sig)
            .map_err(|e| compile_err(e.to_string()))?;

        let mut ctx = ClifContext::new();
        ctx.func = Function::with_name_signature(
            UserFuncName::user(0, func_id.as_u32()),
            sig.clone(),
        );

        let mut func_ctx = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut ctx.func, &mut func_ctx);

        let entry_block = builder.create_block();
        builder.append_block_params_for_function_params(entry_block);
        builder.switch_to_block(entry_block);

        let mut emitted_return = false;
        self.compile_block(
            &mut builder,
            module,
            &function.body,
            symbol_id,
            &mut emitted_return,
        )?;

        if is_c_main {
            if !emitted_return {
                let zero = builder.ins().iconst(clif_types::I32, 0);
                builder.ins().return_(&[zero]);
            }
        } else if function.return_type == Type::Void && !emitted_return {
            builder.ins().return_(&[]);
        }

        builder.seal_all_blocks();
        builder.finalize();

        module
            .define_function(func_id, &mut ctx)
            .map_err(|e| compile_err(e.to_string()))?;

        *symbol_id += 1;
        Ok(())
    }

    fn compile_block(
        &self,
        builder: &mut FunctionBuilder,
        module: &mut ObjectModule,
        block: &Block,
        symbol_id: &mut usize,
        emitted_return: &mut bool,
    ) -> Result<()> {
        for stmt in &block.stmts {
            self.compile_statement(
                builder,
                module,
                stmt,
                symbol_id,
                emitted_return,
            )?;
            if *emitted_return {
                break;
            }
        }
        Ok(())
    }

    fn compile_statement(
        &self,
        builder: &mut FunctionBuilder,
        module: &mut ObjectModule,
        stmt: &Stmt,
        symbol_id: &mut usize,
        emitted_return: &mut bool,
    ) -> Result<()> {
        match &stmt.kind {
            StmtKind::Expr(expr) => {
                self.compile_expression(builder, module, expr, symbol_id)?;
            }
            StmtKind::Return(expr) => {
                if let Some(expr) = expr {
                    let value = self.compile_expression(builder, module, expr, symbol_id)?;
                    builder.ins().return_(&[value]);
                } else {
                    builder.ins().return_(&[]);
                }
                *emitted_return = true;
            }
            StmtKind::Let {
                name: _,
                type_ann: _,
                initializer,
            } => {
                let _value = self.compile_expression(builder, module, initializer, symbol_id)?;
            }
            StmtKind::Assignment { target, value } => {
                let _value = self.compile_expression(builder, module, value, symbol_id)?;
                let _ = target;
            }
            StmtKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let cond_val = self.compile_expression(builder, module, condition, symbol_id)?;
                let cond = self.as_i1(builder, cond_val);

                let then_block = builder.create_block();
                let else_block = builder.create_block();
                let merge_block = builder.create_block();

                builder.ins().brif(cond, then_block, &[], else_block, &[]);

                builder.switch_to_block(then_block);
                let mut then_returned = false;
                self.compile_block(
                    builder,
                    module,
                    then_branch,
                    symbol_id,
                    &mut then_returned,
                )?;
                if !then_returned {
                    builder.ins().jump(merge_block, &[]);
                }

                builder.switch_to_block(else_block);
                let mut else_returned = false;
                if let Some(else_branch) = else_branch {
                    self.compile_block(
                        builder,
                        module,
                        else_branch,
                        symbol_id,
                        &mut else_returned,
                    )?;
                }
                if !else_returned {
                    builder.ins().jump(merge_block, &[]);
                }

                builder.switch_to_block(merge_block);
            }
            StmtKind::While { condition, body } => {
                let header_block = builder.create_block();
                let body_block = builder.create_block();
                let exit_block = builder.create_block();

                builder.ins().jump(header_block, &[]);

                builder.switch_to_block(header_block);
                let cond_val = self.compile_expression(builder, module, condition, symbol_id)?;
                let cond = self.as_i1(builder, cond_val);
                builder.ins().brif(cond, body_block, &[], exit_block, &[]);

                builder.switch_to_block(body_block);
                let mut body_returned = false;
                self.compile_block(builder, module, body, symbol_id, &mut body_returned)?;
                if !body_returned {
                    builder.ins().jump(header_block, &[]);
                }

                builder.switch_to_block(exit_block);
            }
            _ => {}
        }
        Ok(())
    }

    fn compile_expression(
        &self,
        builder: &mut FunctionBuilder,
        module: &mut ObjectModule,
        expr: &Expr,
        symbol_id: &mut usize,
    ) -> Result<cranelift_codegen::ir::Value> {
        match &expr.kind {
            ExprKind::Literal(literal) => match literal {
                Literal::Int(val) => Ok(builder.ins().iconst(clif_types::I64, *val)),
                Literal::Float(val) => Ok(builder.ins().f64const(*val)),
                Literal::Boolean(val) => Ok(builder.ins().iconst(clif_types::I8, i64::from(*val))),
                _ => Err(compile_err("Unsupported literal type".to_string())),
            },
            ExprKind::BinaryOp { left, op, right } => {
                let left_val = self.compile_expression(builder, module, left, symbol_id)?;
                let right_val = self.compile_expression(builder, module, right, symbol_id)?;

                let result = match op {
                    BinOp::Add => builder.ins().iadd(left_val, right_val),
                    BinOp::Sub => builder.ins().isub(left_val, right_val),
                    BinOp::Mul => builder.ins().imul(left_val, right_val),
                    BinOp::Div => builder.ins().sdiv(left_val, right_val),
                    BinOp::Eq => {
                        let cmp = builder.ins().icmp(IntCC::Equal, left_val, right_val);
                        builder.ins().uextend(clif_types::I8, cmp)
                    }
                    BinOp::Neq => {
                        let cmp = builder.ins().icmp(IntCC::NotEqual, left_val, right_val);
                        builder.ins().uextend(clif_types::I8, cmp)
                    }
                    BinOp::Lt => {
                        let cmp = builder.ins().icmp(IntCC::SignedLessThan, left_val, right_val);
                        builder.ins().uextend(clif_types::I8, cmp)
                    }
                    BinOp::Gt => {
                        let cmp = builder
                            .ins()
                            .icmp(IntCC::SignedGreaterThan, left_val, right_val);
                        builder.ins().uextend(clif_types::I8, cmp)
                    }
                    other => {
                        return Err(compile_err(format!(
                            "Unsupported binary operator: {other:?}"
                        )));
                    }
                };

                Ok(result)
            }
            ExprKind::MethodCall { object, method, args } => {
                if method == "println"
                    && let Some(msg) = println_string_arg(args)
                {
                    self.emit_puts(builder, module, &msg, symbol_id)?;
                    return Ok(builder.ins().iconst(clif_types::I8, 0));
                }
                let _ = (object, args);
                Err(compile_err(format!("Method calls not implemented: {method}")))
            }
            ExprKind::Variable(name) => {
                Err(compile_err(format!("Variable loading not implemented: {name}")))
            }
            _ => Err(compile_err("Unsupported expression type".to_string())),
        }
    }

    fn emit_puts(
        &self,
        builder: &mut FunctionBuilder,
        module: &mut ObjectModule,
        message: &str,
        symbol_id: &mut usize,
    ) -> Result<()> {
        let ptr_ty = module.target_config().pointer_type();

        let mut puts_sig = module.make_signature();
        puts_sig.params.push(AbiParam::new(ptr_ty));
        puts_sig.returns.push(AbiParam::new(clif_types::I32));
        let puts_id = module
            .declare_function("puts", Linkage::Import, &puts_sig)
            .map_err(|e| compile_err(e.to_string()))?;

        let data_name = format!("println_str_{symbol_id}");
        let data_id = module
            .declare_data(&data_name, Linkage::Local, false, false)
            .map_err(|e| compile_err(e.to_string()))?;

        let mut body = message.to_string();
        body.push('\n');
        body.push('\0');
        let mut data_desc = DataDescription::new();
        data_desc.define(body.into_bytes().into_boxed_slice());
        module
            .define_data(data_id, &data_desc)
            .map_err(|e| compile_err(e.to_string()))?;

        let global = module.declare_data_in_func(data_id, &mut builder.func);
        let ptr = builder.ins().global_value(ptr_ty, global);
        let puts_ref = module.declare_func_in_func(puts_id, &mut builder.func);
        builder.ins().call(puts_ref, &[ptr]);
        *symbol_id += 1;
        Ok(())
    }

    fn as_i1(
        &self,
        builder: &mut FunctionBuilder,
        value: cranelift_codegen::ir::Value,
    ) -> cranelift_codegen::ir::Value {
        let ty = builder.func.dfg.value_type(value);
        if ty == clif_types::I8 {
            value
        } else {
            let zero = builder.ins().iconst(ty, 0);
            let cmp = builder.ins().icmp(IntCC::NotEqual, value, zero);
            builder.ins().uextend(clif_types::I8, cmp)
        }
    }

    fn type_to_clif_type(&self, ty: &Type) -> cranelift_codegen::ir::Type {
        match ty {
            Type::Primitive(PrimitiveType::Int) | Type::Primitive(PrimitiveType::Long) => {
                clif_types::I64
            }
            Type::Primitive(PrimitiveType::Byte)
            | Type::Primitive(PrimitiveType::Short)
            | Type::Primitive(PrimitiveType::Boolean)
            | Type::Primitive(PrimitiveType::Char) => clif_types::I8,
            Type::Primitive(PrimitiveType::Float) => clif_types::F32,
            Type::Primitive(PrimitiveType::Double) => clif_types::F64,
            Type::String | Type::Array(_) | Type::Class(_) => clif_types::I64,
            Type::Void => clif_types::I32,
            _ => clif_types::I64,
        }
    }
}

fn println_string_arg(args: &[Expr]) -> Option<String> {
    if args.len() != 1 {
        return None;
    }
    let ExprKind::Literal(Literal::String(msg)) = &args[0].kind else {
        return None;
    };
    Some(msg.clone())
}

// --- IR pipeline (bootstrap Hello World) ---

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

fn build_isa(triple: &Triple) -> Result<OwnedTargetIsa> {
    let mut flag_builder = settings::builder();
    flag_builder
        .set("is_pic", "false")
        .map_err(|e| compile_err(format!("set is_pic: {e}")))?;
    flag_builder
        .set("use_colocated_libcalls", "false")
        .map_err(|e| compile_err(format!("set use_colocated_libcalls: {e}")))?;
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
    let isa = build_isa(&opts.triple)?;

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
        let puts_ref = module.declare_func_in_func(puts_id, &mut builder.func);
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
        Terminator::Return => Err(CodegenError::NoPrintln),
    }
}

/// Link an object file into an executable using a host linker (`clang`, `cc`, or `link`).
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
        let out_arg = format!("/OUT:{output_str}");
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
        if try_link(&[lld_str.as_str(), &object_str, "-o", &output_str]) {
            return Ok(());
        }
    }

    Err(CodegenError::NoLinker {
        path: object.display().to_string(),
    })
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
        .ok_or_else(|| CodegenError::NonUtf8Path(path.display().to_string()))
}

/// Optimize IR, emit an object file, and link a native executable.
pub fn compile_and_link(ir: &IrModule, output: &Path) -> Result<()> {
    let ir = OptPipeline::phase1().run(ir.clone());
    let suffix = if cfg!(windows) { ".obj" } else { ".o" };
    let tmp = tempfile::Builder::new()
        .suffix(suffix)
        .tempfile_in(output.parent().unwrap_or(Path::new(".")))?;
    compile_to_object(&ir, tmp.path(), &CodegenOptions::default())?;
    link_executable(tmp.path(), output)
}

/// Compile a `Program` AST to an object file, then link (AST path; supports `println` bootstrap).
pub fn compile_program_and_link(program: &Program, output: &Path) -> Result<()> {
    let suffix = if cfg!(windows) { ".obj" } else { ".o" };
    let tmp = tempfile::Builder::new()
        .suffix(suffix)
        .tempfile_in(output.parent().unwrap_or(Path::new(".")))?;
    CodeGenerator::new()?.compile_program(program, tmp.path())?;
    link_executable(tmp.path(), output)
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
        let dir = tempfile::tempdir().expect("tempdir");
        let obj = dir.path().join("hello.obj");
        CodeGenerator::new()
            .expect("codegen")
            .compile_program(&program, &obj)
            .expect("emit object");
        assert!(obj.metadata().unwrap().len() > 0);
    }
}