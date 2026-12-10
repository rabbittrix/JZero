//! AST → Cranelift emission for Phase 1b.

use crate::simd;
use crate::{CodegenError, CodegenOptions, Result, build_isa, compile_err};
use cranelift_codegen::ir::Block as ClifBlock;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types as clif_types;
use cranelift_codegen::ir::{
    AbiParam, Function, InstBuilder, MemFlags, StackSlotData, StackSlotKind, UserFuncName,
};
use cranelift_codegen::isa::OwnedTargetIsa;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use hashbrown::HashMap;
use jzero_arena::{ARENA_SCOPE_BYTES, ARRAY_HEADER_BYTES};
use jzero_ast::{
    BinOp, Block as AstBlock, Expr, ExprKind, Function as AstFunction, Literal, PrimitiveType,
    Program, Stmt, StmtKind, Type, UnOp,
};
use jzero_types::MemoryPlan;
use std::path::Path;

const ARRAY_HEADER_I32: i32 = ARRAY_HEADER_BYTES as i32;

struct ArrayStorage {
    ptr: Variable,
    elem_clif: cranelift_codegen::ir::Type,
    elem_size: u32,
}

enum LocalSlot {
    Scalar(Variable),
    Array(ArrayStorage),
}

struct LoopLabels {
    exit: ClifBlock,
    continue_target: ClifBlock,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    None,
    Returned,
    Abrupt,
}

struct Emit<'a, 'b> {
    builder: FunctionBuilder<'a>,
    module: &'b mut ObjectModule,
    symbol_id: &'b mut usize,
    class_name: Option<&'b str>,
    locals: HashMap<String, LocalSlot>,
    loops: Vec<LoopLabels>,
    func_ids: &'b HashMap<String, cranelift_module::FuncId>,
    next_var: u32,
    /// When set, `new int[]` allocations bump within this slab (`@ArenaScope`).
    arena_base: Option<cranelift_codegen::ir::Value>,
    enable_simd: bool,
}

pub fn compile_program_ast(
    program: &Program,
    memory: &MemoryPlan,
    output_path: &Path,
    options: &CodegenOptions,
) -> Result<()> {
    let owned_isa = build_isa(&options.triple, options)?;
    let builder = ObjectBuilder::new(
        owned_isa.clone(),
        "jzero_program",
        cranelift_module::default_libcall_names(),
    )
    .map_err(|e| compile_err(e.to_string()))?;
    let mut module = ObjectModule::new(builder);

    let class_name = program.classes.first().map(|c| c.name.as_str());
    let mut methods: Vec<&AstFunction> = Vec::new();
    for f in &program.functions {
        methods.push(f);
    }
    if let Some(class) = program.classes.first() {
        for m in &class.methods {
            methods.push(m);
        }
    }

    let mut symbol_id = 0usize;
    let mut func_ids = HashMap::new();
    let emitter = AstEmitter;

    for function in &methods {
        let link = emitter.link_name(class_name, function);
        let func_id = emitter.declare_function(&mut module, function, &link)?;
        func_ids.insert(link, func_id);
    }

    for function in methods {
        emitter.define_function(
            &mut module,
            function,
            class_name,
            &func_ids,
            memory,
            &mut symbol_id,
            &owned_isa,
            options,
        )?;
    }

    let product = module.finish();
    let bytes = product
        .emit()
        .map_err(|e| CodegenError::Linking(e.to_string()))?;
    std::fs::write(output_path, bytes)?;
    Ok(())
}

/// Exported `ClassName_method` symbols for dylib link / hot reload hosts.
pub fn exported_method_symbols(program: &Program) -> Vec<String> {
    let emitter = AstEmitter;
    let mut names = Vec::new();
    for class in &program.classes {
        let class_name = class.name.as_str();
        for method in &class.methods {
            let link = emitter.link_name(Some(class_name), method);
            if link != "main" {
                names.push(link);
            }
        }
    }
    names
}

struct AstEmitter;

impl AstEmitter {
    fn link_name(&self, class_name: Option<&str>, function: &AstFunction) -> String {
        let is_c_main =
            function.name == "main" && function.is_static && function.return_type == Type::Void;
        if is_c_main {
            return "main".to_string();
        }
        match class_name {
            Some(c) => format!("{c}_{}", function.name),
            None => function.name.clone(),
        }
    }

    fn declare_function(
        &self,
        module: &mut ObjectModule,
        function: &AstFunction,
        link: &str,
    ) -> Result<cranelift_module::FuncId> {
        let is_c_main = link == "main";
        let mut sig = module.make_signature();
        if is_c_main {
            sig.returns.push(AbiParam::new(clif_types::I32));
        } else {
            for param in &function.params {
                sig.params
                    .push(AbiParam::new(type_to_clif(&param.type_ann)));
            }
            if function.return_type != Type::Void {
                sig.returns
                    .push(AbiParam::new(type_to_clif(&function.return_type)));
            }
        }
        module
            .declare_function(link, Linkage::Export, &sig)
            .map_err(|e| compile_err(e.to_string()))
    }

    #[allow(clippy::too_many_arguments)]
    fn define_function(
        &self,
        module: &mut ObjectModule,
        function: &AstFunction,
        class_name: Option<&str>,
        func_ids: &HashMap<String, cranelift_module::FuncId>,
        memory: &MemoryPlan,
        symbol_id: &mut usize,
        isa: &OwnedTargetIsa,
        options: &CodegenOptions,
    ) -> Result<()> {
        let link = self.link_name(class_name, function);
        let method_mem = memory.methods.get(&link);
        let arena_scoped = method_mem.is_some_and(|m| m.arena_scoped);
        let func_id = func_ids
            .get(&link)
            .copied()
            .ok_or_else(|| compile_err(format!("missing func id for {link}")))?;

        let is_c_main = link == "main";
        let mut sig = module.make_signature();
        if is_c_main {
            sig.returns.push(AbiParam::new(clif_types::I32));
        } else {
            for param in &function.params {
                sig.params
                    .push(AbiParam::new(type_to_clif(&param.type_ann)));
            }
            if function.return_type != Type::Void {
                sig.returns
                    .push(AbiParam::new(type_to_clif(&function.return_type)));
            }
        }

        let mut ctx = cranelift_codegen::Context::new();
        ctx.func =
            Function::with_name_signature(UserFuncName::user(0, func_id.as_u32()), sig.clone());

        let mut func_ctx = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut ctx.func, &mut func_ctx);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);

        let mut locals = HashMap::new();
        let mut next_var = 0u32;
        if !is_c_main {
            for (i, param) in function.params.iter().enumerate() {
                let val = builder.block_params(entry)[i];
                if let Type::Array(elem) = &param.type_ann {
                    bind_array_param(
                        &mut builder,
                        &mut locals,
                        &param.name,
                        val,
                        elem.as_ref(),
                        &mut next_var,
                    )?;
                } else {
                    bind_local(
                        &mut builder,
                        &mut locals,
                        &param.name,
                        &param.type_ann,
                        val,
                        &mut next_var,
                    )?;
                }
            }
        }

        let mut arena_base = None;
        if arena_scoped {
            let slot = builder.create_sized_stack_slot(StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                ARENA_SCOPE_BYTES as u32,
                3,
            ));
            let ptr_ty = module.target_config().pointer_type();
            let base = builder.ins().stack_addr(ptr_ty, slot, 0);
            let start = builder
                .ins()
                .iconst(clif_types::I64, i64::from(ARRAY_HEADER_I32));
            builder.ins().store(MemFlags::trusted(), start, base, 0);
            arena_base = Some(base);
        }

        let enable_simd = options.simd && simd::target_supports_i32x4_simd(&options.triple);
        let mut emit = Emit {
            builder,
            module,
            symbol_id,
            class_name,
            locals,
            loops: Vec::new(),
            func_ids,
            next_var,
            arena_base,
            enable_simd,
        };

        let flow = emit.compile_ast_block(&function.body)?;

        if is_c_main {
            if flow != Control::Returned {
                let zero = emit.builder.ins().iconst(clif_types::I32, 0);
                emit.builder.ins().return_(&[zero]);
            }
        } else if function.return_type == Type::Void && flow != Control::Returned {
            emit.builder.ins().return_(&[]);
        }

        emit.builder.seal_all_blocks();
        emit.builder.finalize();

        if options.opt_level != crate::OptLevel::None {
            use cranelift_codegen::control::ControlPlane;
            let mut ctrl = ControlPlane::default();
            ctx.optimize(isa.as_ref(), &mut ctrl)
                .map_err(|e| compile_err(format!("cranelift optimize: {e}")))?;
        }

        module
            .define_function(func_id, &mut ctx)
            .map_err(|e| compile_err(e.to_string()))?;
        Ok(())
    }
}

impl<'a, 'b> Emit<'a, 'b> {
    fn alloc_var(&mut self, ty: cranelift_codegen::ir::Type) -> Variable {
        let var = Variable::from_u32(self.next_var);
        self.next_var += 1;
        self.builder.declare_var(var, ty);
        var
    }

    fn compile_ast_block(&mut self, block: &AstBlock) -> Result<Control> {
        let mut flow = Control::None;
        for stmt in &block.stmts {
            flow = self.compile_stmt(stmt)?;
            if flow != Control::None {
                break;
            }
        }
        Ok(flow)
    }

    fn compile_stmt(&mut self, stmt: &Stmt) -> Result<Control> {
        match &stmt.kind {
            StmtKind::Let {
                name,
                type_ann,
                initializer,
            } => {
                if let ExprKind::ArrayNew {
                    element_type,
                    length,
                } = &initializer.kind
                {
                    let elem_ty = array_element_type(element_type);
                    let elem_clif = array_elem_to_clif(&elem_ty);
                    let elem_size = clif_type_size(elem_clif);
                    let ptr_ty = self.module.target_config().pointer_type();
                    let len_v = self.compile_expr(length)?;
                    let base = if let Some(arena_base) = self.arena_base {
                        self.bump_alloc_array_dyn(arena_base, elem_size, len_v)?
                    } else {
                        return Err(compile_err("new int[n] requires @ArenaScope in Phase 3"));
                    };
                    self.builder
                        .ins()
                        .store(MemFlags::trusted(), len_v, base, 0);
                    self.zero_array_elements(elem_clif, base, len_v)?;
                    let ptr_var = self.alloc_var(ptr_ty);
                    self.builder.def_var(ptr_var, base);
                    self.locals.insert(
                        name.clone(),
                        LocalSlot::Array(ArrayStorage {
                            ptr: ptr_var,
                            elem_clif,
                            elem_size,
                        }),
                    );
                    let _ = type_ann;
                } else if let ExprKind::ArrayInit {
                    element_type,
                    elements,
                } = &initializer.kind
                {
                    let elem_ty = array_element_type(element_type);
                    let elem_clif = array_elem_to_clif(&elem_ty);
                    let elem_size = clif_type_size(elem_clif);
                    let ptr_ty = self.module.target_config().pointer_type();
                    let base = if let Some(arena_base) = self.arena_base {
                        self.bump_alloc_array(arena_base, elem_size, elements.len())?
                    } else {
                        let (slot, _, _) = self.alloc_array_storage(&elem_ty, elements.len())?;
                        self.builder.ins().stack_addr(ptr_ty, slot, 0)
                    };
                    let len_v = self
                        .builder
                        .ins()
                        .iconst(clif_types::I64, elements.len() as i64);
                    self.builder
                        .ins()
                        .store(MemFlags::trusted(), len_v, base, 0);
                    for (i, el) in elements.iter().enumerate() {
                        let val = self.compile_expr(el)?;
                        let stored = self.narrow_for_array_store(val, elem_clif);
                        let offset = ARRAY_HEADER_I32 + (i as i32) * elem_size as i32;
                        let addr = self.builder.ins().iadd_imm(base, i64::from(offset));
                        self.builder
                            .ins()
                            .store(MemFlags::trusted(), stored, addr, 0);
                    }
                    let ptr_var = self.alloc_var(ptr_ty);
                    self.builder.def_var(ptr_var, base);
                    self.locals.insert(
                        name.clone(),
                        LocalSlot::Array(ArrayStorage {
                            ptr: ptr_var,
                            elem_clif,
                            elem_size,
                        }),
                    );
                    let _ = type_ann;
                } else {
                    let val = self.compile_expr(initializer)?;
                    if let Some(Type::Array(elem)) = type_ann {
                        let elem_ty = array_element_type(elem);
                        let elem_clif = array_elem_to_clif(&elem_ty);
                        let elem_size = clif_type_size(elem_clif);
                        let ptr_ty = self.module.target_config().pointer_type();
                        let ptr_var = self.alloc_var(ptr_ty);
                        self.builder.def_var(ptr_var, val);
                        self.locals.insert(
                            name.clone(),
                            LocalSlot::Array(ArrayStorage {
                                ptr: ptr_var,
                                elem_clif,
                                elem_size,
                            }),
                        );
                    } else {
                        let ty = type_ann
                            .clone()
                            .unwrap_or(Type::Primitive(PrimitiveType::Int));
                        bind_local(
                            &mut self.builder,
                            &mut self.locals,
                            name,
                            &ty,
                            val,
                            &mut self.next_var,
                        )?;
                    }
                }
            }
            StmtKind::Assignment { target, value } => {
                let val = self.compile_expr(value)?;
                self.assign_target(target, val)?;
            }
            StmtKind::Expr(expr) => {
                let _ = self.compile_expr(expr)?;
            }
            StmtKind::Return(expr) => {
                if let Some(expr) = expr {
                    let val = self.compile_expr(expr)?;
                    self.builder.ins().return_(&[val]);
                } else {
                    self.builder.ins().return_(&[]);
                }
                return Ok(Control::Returned);
            }
            StmtKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let cond_val = self.compile_expr(condition)?;
                let cond = self.as_i1(cond_val);
                let then_block = self.builder.create_block();
                let else_block = self.builder.create_block();
                let merge = self.builder.create_block();
                self.builder
                    .ins()
                    .brif(cond, then_block, &[], else_block, &[]);

                self.builder.switch_to_block(then_block);
                let t_ret = self.compile_ast_block(then_branch)?;
                if t_ret == Control::None {
                    self.builder.ins().jump(merge, &[]);
                }

                self.builder.switch_to_block(else_block);
                let e_ret = if let Some(else_b) = else_branch {
                    self.compile_ast_block(else_b)?
                } else {
                    Control::None
                };
                if e_ret == Control::None {
                    self.builder.ins().jump(merge, &[]);
                }

                self.builder.switch_to_block(merge);
            }
            StmtKind::While { condition, body } => {
                let header = self.builder.create_block();
                let body_block = self.builder.create_block();
                let exit = self.builder.create_block();
                self.builder.ins().jump(header, &[]);
                self.builder.switch_to_block(header);
                let cond_val = self.compile_expr(condition)?;
                let cond = self.as_i1(cond_val);
                self.builder.ins().brif(cond, body_block, &[], exit, &[]);
                self.loops.push(LoopLabels {
                    exit,
                    continue_target: header,
                });
                self.builder.switch_to_block(body_block);
                let b_ret = self.compile_ast_block(body)?;
                if b_ret == Control::None {
                    self.builder.ins().jump(header, &[]);
                }
                self.loops.pop();
                self.builder.switch_to_block(exit);
            }
            StmtKind::For {
                init,
                condition,
                update,
                body,
            } => {
                let init_flow = self.compile_stmt(init)?;
                if init_flow != Control::None {
                    return Ok(init_flow);
                }
                let header = self.builder.create_block();
                let body_block = self.builder.create_block();
                let update_block = self.builder.create_block();
                let exit = self.builder.create_block();
                self.builder.ins().jump(header, &[]);

                self.builder.switch_to_block(header);
                let cond_val = self.compile_expr(condition)?;
                let cond = self.as_i1(cond_val);
                self.builder.ins().brif(cond, body_block, &[], exit, &[]);

                self.loops.push(LoopLabels {
                    exit,
                    continue_target: update_block,
                });
                self.builder.switch_to_block(body_block);
                let b_ret = self.compile_ast_block(body)?;
                if b_ret == Control::None {
                    self.builder.ins().jump(update_block, &[]);
                }

                self.builder.switch_to_block(update_block);
                let u_ret = self.compile_stmt(update)?;
                if u_ret == Control::None {
                    self.builder.ins().jump(header, &[]);
                }
                self.loops.pop();
                self.builder.switch_to_block(exit);
            }
            StmtKind::Break => {
                let exit = self
                    .loops
                    .last()
                    .ok_or_else(|| compile_err("break outside loop"))?
                    .exit;
                self.builder.ins().jump(exit, &[]);
                return Ok(Control::Abrupt);
            }
            StmtKind::Continue => {
                let target = self
                    .loops
                    .last()
                    .ok_or_else(|| compile_err("continue outside loop"))?
                    .continue_target;
                self.builder.ins().jump(target, &[]);
                return Ok(Control::Abrupt);
            }
            StmtKind::Block(inner) => return self.compile_ast_block(inner),
        }
        Ok(Control::None)
    }

    fn assign_target(&mut self, target: &Expr, value: cranelift_codegen::ir::Value) -> Result<()> {
        match &target.kind {
            ExprKind::Variable(name) => {
                let slot = self
                    .locals
                    .get(name)
                    .ok_or_else(|| compile_err(format!("unknown variable {name}")))?;
                match slot {
                    LocalSlot::Scalar(var) => {
                        self.builder.def_var(*var, value);
                    }
                    LocalSlot::Array(_) => {
                        return Err(compile_err("cannot assign whole array variable"));
                    }
                }
            }
            ExprKind::ArrayAccess { array, index } => {
                let (base, storage) = self.resolve_array(array)?;
                let idx = self.compile_expr(index)?;
                let len = self
                    .builder
                    .ins()
                    .load(clif_types::I64, MemFlags::trusted(), base, 0);
                self.bounds_check(idx, len)?;
                let offset = self
                    .builder
                    .ins()
                    .imul_imm(idx, i64::from(storage.elem_size));
                let addr = self
                    .builder
                    .ins()
                    .iadd_imm(base, i64::from(ARRAY_HEADER_I32));
                let addr = self.builder.ins().iadd(addr, offset);
                let stored = self.narrow_for_array_store(value, storage.elem_clif);
                self.builder
                    .ins()
                    .store(MemFlags::trusted(), stored, addr, 0);
            }
            _ => return Err(compile_err("invalid assignment target")),
        }
        Ok(())
    }

    fn compile_expr(&mut self, expr: &Expr) -> Result<cranelift_codegen::ir::Value> {
        match &expr.kind {
            ExprKind::Literal(lit) => match lit {
                Literal::Int(v) => Ok(self.builder.ins().iconst(clif_types::I64, *v)),
                Literal::Boolean(v) => Ok(self.builder.ins().iconst(clif_types::I8, i64::from(*v))),
                Literal::String(_) => Err(compile_err("string literal only in println")),
                _ => Err(compile_err("unsupported literal")),
            },
            ExprKind::Variable(name) => {
                let slot = self
                    .locals
                    .get(name)
                    .ok_or_else(|| compile_err(format!("unknown {name}")))?;
                match slot {
                    LocalSlot::Scalar(var) => Ok(self.builder.use_var(*var)),
                    LocalSlot::Array(storage) => Ok(self.builder.use_var(storage.ptr)),
                }
            }
            ExprKind::BinaryOp { left, op, right } => {
                let l = self.compile_expr(left)?;
                let r = self.compile_expr(right)?;
                Ok(match op {
                    BinOp::Add => self.builder.ins().iadd(l, r),
                    BinOp::Sub => self.builder.ins().isub(l, r),
                    BinOp::Mul => self.builder.ins().imul(l, r),
                    BinOp::Div => self.builder.ins().sdiv(l, r),
                    BinOp::Mod => self.builder.ins().srem(l, r),
                    BinOp::Eq => self.bool_cmp(IntCC::Equal, l, r),
                    BinOp::Neq => self.bool_cmp(IntCC::NotEqual, l, r),
                    BinOp::Lt => self.bool_cmp(IntCC::SignedLessThan, l, r),
                    BinOp::Gt => self.bool_cmp(IntCC::SignedGreaterThan, l, r),
                    BinOp::Le => self.bool_cmp(IntCC::SignedLessThanOrEqual, l, r),
                    BinOp::Ge => self.bool_cmp(IntCC::SignedGreaterThanOrEqual, l, r),
                    BinOp::And => self.builder.ins().band(l, r),
                    BinOp::Or => self.builder.ins().bor(l, r),
                    BinOp::BitAnd => self.builder.ins().band(l, r),
                    BinOp::BitOr => self.builder.ins().bor(l, r),
                    BinOp::Shl => self.builder.ins().ishl(l, r),
                })
            }
            ExprKind::UnaryOp { op, operand } => {
                let o = self.compile_expr(operand)?;
                Ok(match op {
                    UnOp::Neg => self.builder.ins().ineg(o),
                    UnOp::Not => {
                        let one = self.builder.ins().iconst(clif_types::I8, 1);
                        self.builder.ins().bxor(o, one)
                    }
                })
            }
            ExprKind::MethodCall {
                object,
                method,
                type_args: _,
                args,
            } => {
                if let Some(obj) = object.as_ref() {
                    if let ExprKind::Variable(class) = &obj.kind {
                        if class == "JZeroBuffers" {
                            return self.emit_jzero_buffers(method, args);
                        }
                        if class == "JZeroSimd" {
                            return self.emit_jzero_simd(method, args);
                        }
                    }
                    if method == "println" {
                        return self.emit_println(obj, args);
                    }
                    return Err(compile_err("only System.out.println supported"));
                }
                let class = self
                    .class_name
                    .ok_or_else(|| compile_err("static call without class context"))?;
                let link = format!("{class}_{method}");
                let func_id = self
                    .func_ids
                    .get(&link)
                    .copied()
                    .ok_or_else(|| compile_err(format!("unknown method {method}")))?;
                let mut arg_vals = Vec::new();
                for a in args {
                    arg_vals.push(self.compile_expr(a)?);
                }
                let ref_func = self.module.declare_func_in_func(func_id, self.builder.func);
                let results = self.builder.ins().call(ref_func, &arg_vals);
                let ret = self.builder.inst_results(results);
                if ret.is_empty() {
                    Ok(self.builder.ins().iconst(clif_types::I64, 0))
                } else {
                    Ok(ret[0])
                }
            }
            ExprKind::FieldAccess { object, field } => {
                if field == "length" {
                    let (base, _) = self.resolve_array(object)?;
                    return Ok(self.builder.ins().load(
                        clif_types::I64,
                        MemFlags::trusted(),
                        base,
                        0,
                    ));
                }
                Err(compile_err("unknown field access"))
            }
            ExprKind::ArrayAccess { array, index } => {
                let (base, storage) = self.resolve_array(array)?;
                let idx = self.compile_expr(index)?;
                let len = self
                    .builder
                    .ins()
                    .load(clif_types::I64, MemFlags::trusted(), base, 0);
                self.bounds_check(idx, len)?;
                let offset = self
                    .builder
                    .ins()
                    .imul_imm(idx, i64::from(storage.elem_size));
                let addr = self
                    .builder
                    .ins()
                    .iadd_imm(base, i64::from(ARRAY_HEADER_I32));
                let addr = self.builder.ins().iadd(addr, offset);
                let loaded =
                    self.builder
                        .ins()
                        .load(storage.elem_clif, MemFlags::trusted(), addr, 0);
                Ok(self.widen_array_element(loaded, storage.elem_clif))
            }
            ExprKind::ArrayInit { .. } | ExprKind::ArrayNew { .. } => {
                Err(compile_err("array allocation only in let initializer"))
            }
            ExprKind::Cast { .. } => Err(compile_err("casts not supported")),
            ExprKind::InstanceNew { .. } => Err(compile_err("instance construction not supported")),
        }
    }

    fn emit_println(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<cranelift_codegen::ir::Value> {
        if !is_system_out(object) {
            return Err(compile_err("only System.out.println"));
        }
        if args.len() != 1 {
            return Err(compile_err("println argc"));
        }
        match &args[0].kind {
            ExprKind::Literal(Literal::String(msg)) => {
                self.emit_puts(msg)?;
            }
            _ => {
                let val = self.compile_expr(&args[0])?;
                self.emit_printf_int(val)?;
            }
        }
        Ok(self.builder.ins().iconst(clif_types::I8, 0))
    }

    fn emit_puts(&mut self, message: &str) -> Result<()> {
        let ptr_ty = self.module.target_config().pointer_type();
        let mut puts_sig = self.module.make_signature();
        puts_sig.params.push(AbiParam::new(ptr_ty));
        puts_sig.returns.push(AbiParam::new(clif_types::I32));
        let puts_id = self
            .module
            .declare_function("puts", Linkage::Import, &puts_sig)
            .map_err(|e| compile_err(e.to_string()))?;

        let data_name = format!("println_str_{}", *self.symbol_id);
        let data_id = self
            .module
            .declare_data(&data_name, Linkage::Local, false, false)
            .map_err(|e| compile_err(e.to_string()))?;

        let mut body = message.to_string();
        body.push('\n');
        body.push('\0');
        let mut data_desc = cranelift_module::DataDescription::new();
        data_desc.define(body.into_bytes().into_boxed_slice());
        self.module
            .define_data(data_id, &data_desc)
            .map_err(|e| compile_err(e.to_string()))?;

        let global = self.module.declare_data_in_func(data_id, self.builder.func);
        let ptr = self.builder.ins().global_value(ptr_ty, global);
        let puts_ref = self.module.declare_func_in_func(puts_id, self.builder.func);
        self.builder.ins().call(puts_ref, &[ptr]);
        *self.symbol_id += 1;
        Ok(())
    }

    fn emit_printf_int(&mut self, value: cranelift_codegen::ir::Value) -> Result<()> {
        let ptr_ty = self.module.target_config().pointer_type();
        let mut sig = self.module.make_signature();
        sig.params.push(AbiParam::new(ptr_ty));
        sig.params.push(AbiParam::new(clif_types::I64));
        sig.returns.push(AbiParam::new(clif_types::I32));
        let printf_id = self
            .module
            .declare_function("printf", Linkage::Import, &sig)
            .map_err(|e| compile_err(e.to_string()))?;

        let data_name = format!("printf_fmt_{}", *self.symbol_id);
        let data_id = self
            .module
            .declare_data(&data_name, Linkage::Local, false, false)
            .map_err(|e| compile_err(e.to_string()))?;
        let mut data_desc = cranelift_module::DataDescription::new();
        data_desc.define(b"%d\n\0".to_vec().into_boxed_slice());
        self.module
            .define_data(data_id, &data_desc)
            .map_err(|e| compile_err(e.to_string()))?;

        let global = self.module.declare_data_in_func(data_id, self.builder.func);
        let fmt = self.builder.ins().global_value(ptr_ty, global);
        let printf_ref = self
            .module
            .declare_func_in_func(printf_id, self.builder.func);
        self.builder.ins().call(printf_ref, &[fmt, value]);
        *self.symbol_id += 1;
        Ok(())
    }

    fn resolve_array(
        &mut self,
        array: &Expr,
    ) -> Result<(cranelift_codegen::ir::Value, ArrayStorage)> {
        match &array.kind {
            ExprKind::Variable(name) => {
                let slot = self
                    .locals
                    .get(name)
                    .ok_or_else(|| compile_err(format!("unknown array {name}")))?;
                let LocalSlot::Array(storage) = slot else {
                    return Err(compile_err("not an array"));
                };
                let base = self.builder.use_var(storage.ptr);
                Ok((
                    base,
                    ArrayStorage {
                        ptr: storage.ptr,
                        elem_clif: storage.elem_clif,
                        elem_size: storage.elem_size,
                    },
                ))
            }
            _ => Err(compile_err("array expression must be variable")),
        }
    }

    fn bounds_check(
        &mut self,
        index: cranelift_codegen::ir::Value,
        len: cranelift_codegen::ir::Value,
    ) -> Result<()> {
        let zero = self.builder.ins().iconst(clif_types::I64, 0);
        let ge_zero = self
            .builder
            .ins()
            .icmp(IntCC::SignedGreaterThanOrEqual, index, zero);
        let lt_len = self.builder.ins().icmp(IntCC::SignedLessThan, index, len);
        let ok_i8 = self.builder.ins().band(ge_zero, lt_len);
        let ok_i1 = self.as_i1(ok_i8);
        let trap_block = self.builder.create_block();
        let ok_block = self.builder.create_block();
        self.builder
            .ins()
            .brif(ok_i1, ok_block, &[], trap_block, &[]);
        self.builder.switch_to_block(trap_block);
        self.builder
            .ins()
            .trap(cranelift_codegen::ir::TrapCode::INTEGER_OVERFLOW);
        self.builder.switch_to_block(ok_block);
        Ok(())
    }

    fn emit_jzero_buffers(
        &mut self,
        method: &str,
        args: &[Expr],
    ) -> Result<cranelift_codegen::ir::Value> {
        match method {
            "addressOfElements" => self.array_data_ptr(&args[0]),
            "bindFromAddress" => {
                let arena = self
                    .arena_base
                    .ok_or_else(|| compile_err("bindFromAddress requires @ArenaScope"))?;
                let address = self.compile_expr(&args[0])?;
                let byte_len = self.compile_expr(&args[1])?;
                self.bind_from_address(arena, address, byte_len)
            }
            _ => Err(compile_err(format!("unknown JZeroBuffers.{method}"))),
        }
    }

    fn emit_jzero_simd(
        &mut self,
        method: &str,
        args: &[Expr],
    ) -> Result<cranelift_codegen::ir::Value> {
        match method {
            "vectorSum" => {
                let (base, _) = self.resolve_array(&args[0])?;
                simd::i32_array_sum(
                    &mut self.builder,
                    base,
                    self.enable_simd,
                    &mut self.next_var,
                )
            }
            _ => Err(compile_err(format!("unknown JZeroSimd.{method}"))),
        }
    }

    fn array_data_ptr(&mut self, array_expr: &Expr) -> Result<cranelift_codegen::ir::Value> {
        let (base, _) = self.resolve_array(array_expr)?;
        Ok(self
            .builder
            .ins()
            .iadd_imm(base, i64::from(ARRAY_HEADER_I32)))
    }

    fn bind_from_address(
        &mut self,
        arena_base: cranelift_codegen::ir::Value,
        address: cranelift_codegen::ir::Value,
        byte_len: cranelift_codegen::ir::Value,
    ) -> Result<cranelift_codegen::ir::Value> {
        let header = self
            .builder
            .ins()
            .iconst(clif_types::I64, i64::from(ARRAY_HEADER_I32));
        let need = self.builder.ins().iadd(header, byte_len);
        let arr_ptr = self.bump_alloc_need(arena_base, need)?;
        let four = self.builder.ins().iconst(clif_types::I64, 4);
        let word_len = self.builder.ins().udiv(byte_len, four);
        self.builder
            .ins()
            .store(MemFlags::trusted(), word_len, arr_ptr, 0);
        let dest = self
            .builder
            .ins()
            .iadd_imm(arr_ptr, i64::from(ARRAY_HEADER_I32));
        self.copy_i32_words(dest, address, word_len)?;
        Ok(arr_ptr)
    }

    fn copy_i32_words(
        &mut self,
        dest: cranelift_codegen::ir::Value,
        src: cranelift_codegen::ir::Value,
        words: cranelift_codegen::ir::Value,
    ) -> Result<()> {
        let header = self.builder.create_block();
        let body = self.builder.create_block();
        let exit = self.builder.create_block();
        let idx = self.alloc_var(clif_types::I64);
        let zero = self.builder.ins().iconst(clif_types::I64, 0);
        self.builder.def_var(idx, zero);
        self.builder.ins().jump(header, &[]);

        self.builder.switch_to_block(header);
        let i = self.builder.use_var(idx);
        let done = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedGreaterThanOrEqual, i, words);
        let done_i1 = self.as_i1(done);
        self.builder.ins().brif(done_i1, exit, &[], body, &[]);

        self.builder.switch_to_block(body);
        let i_body = self.builder.use_var(idx);
        let off = self
            .builder
            .ins()
            .imul_imm(i_body, i64::from(clif_type_size(clif_types::I32)));
        let from = self.builder.ins().iadd(src, off);
        let to = self.builder.ins().iadd(dest, off);
        let v = self
            .builder
            .ins()
            .load(clif_types::I32, MemFlags::trusted(), from, 0);
        self.builder.ins().store(MemFlags::trusted(), v, to, 0);
        let next = self.builder.ins().iadd_imm(i_body, 1);
        self.builder.def_var(idx, next);
        self.builder.ins().jump(header, &[]);

        self.builder.switch_to_block(exit);
        Ok(())
    }

    fn bump_alloc_need(
        &mut self,
        arena_base: cranelift_codegen::ir::Value,
        need: cranelift_codegen::ir::Value,
    ) -> Result<cranelift_codegen::ir::Value> {
        let off = self
            .builder
            .ins()
            .load(clif_types::I64, MemFlags::trusted(), arena_base, 0);
        let end = self.builder.ins().iadd(off, need);
        let cap = self
            .builder
            .ins()
            .iconst(clif_types::I64, ARENA_SCOPE_BYTES as i64);
        let in_bounds = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedLessThanOrEqual, end, cap);
        let ok_i1 = self.as_i1(in_bounds);
        let trap_block = self.builder.create_block();
        let ok_block = self.builder.create_block();
        self.builder
            .ins()
            .brif(ok_i1, ok_block, &[], trap_block, &[]);
        self.builder.switch_to_block(trap_block);
        self.builder
            .ins()
            .trap(cranelift_codegen::ir::TrapCode::INTEGER_OVERFLOW);
        self.builder.switch_to_block(ok_block);
        let arr_ptr = self.builder.ins().iadd(arena_base, off);
        self.builder
            .ins()
            .store(MemFlags::trusted(), end, arena_base, 0);
        Ok(arr_ptr)
    }

    fn bump_alloc_array(
        &mut self,
        arena_base: cranelift_codegen::ir::Value,
        elem_size: u32,
        len: usize,
    ) -> Result<cranelift_codegen::ir::Value> {
        let need = (ARRAY_HEADER_BYTES as u32)
            .checked_add(elem_size * len as u32)
            .ok_or_else(|| compile_err("array too large for arena"))?;
        let off = self
            .builder
            .ins()
            .load(clif_types::I64, MemFlags::trusted(), arena_base, 0);
        let need_v = self.builder.ins().iconst(clif_types::I64, i64::from(need));
        let end = self.builder.ins().iadd(off, need_v);
        let cap = self
            .builder
            .ins()
            .iconst(clif_types::I64, ARENA_SCOPE_BYTES as i64);
        let in_bounds = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedLessThanOrEqual, end, cap);
        let ok_i1 = self.as_i1(in_bounds);
        let trap_block = self.builder.create_block();
        let ok_block = self.builder.create_block();
        self.builder
            .ins()
            .brif(ok_i1, ok_block, &[], trap_block, &[]);
        self.builder.switch_to_block(trap_block);
        self.builder
            .ins()
            .trap(cranelift_codegen::ir::TrapCode::INTEGER_OVERFLOW);
        self.builder.switch_to_block(ok_block);

        let arr_ptr = self.builder.ins().iadd(arena_base, off);
        self.builder
            .ins()
            .store(MemFlags::trusted(), end, arena_base, 0);
        Ok(arr_ptr)
    }

    fn bump_alloc_array_dyn(
        &mut self,
        arena_base: cranelift_codegen::ir::Value,
        elem_size: u32,
        len: cranelift_codegen::ir::Value,
    ) -> Result<cranelift_codegen::ir::Value> {
        let header = self
            .builder
            .ins()
            .iconst(clif_types::I64, i64::from(ARRAY_HEADER_I32));
        let elem = self
            .builder
            .ins()
            .iconst(clif_types::I64, i64::from(elem_size));
        let body_bytes = self.builder.ins().imul(len, elem);
        let need = self.builder.ins().iadd(header, body_bytes);
        self.bump_alloc_need(arena_base, need)
    }

    fn zero_array_elements(
        &mut self,
        elem_clif: cranelift_codegen::ir::Type,
        base: cranelift_codegen::ir::Value,
        len: cranelift_codegen::ir::Value,
    ) -> Result<()> {
        let data = self
            .builder
            .ins()
            .iadd_imm(base, i64::from(ARRAY_HEADER_I32));
        let zero = match elem_clif {
            clif_types::I32 => self.builder.ins().iconst(clif_types::I32, 0),
            other => {
                return Err(compile_err(format!(
                    "zero-fill not implemented for CLIF type {other:?}"
                )));
            }
        };
        let header = self.builder.create_block();
        let body = self.builder.create_block();
        let exit = self.builder.create_block();
        let idx = self.alloc_var(clif_types::I64);
        let z = self.builder.ins().iconst(clif_types::I64, 0);
        self.builder.def_var(idx, z);
        self.builder.ins().jump(header, &[]);

        self.builder.switch_to_block(header);
        let i = self.builder.use_var(idx);
        let done = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedGreaterThanOrEqual, i, len);
        let done_i1 = self.as_i1(done);
        self.builder.ins().brif(done_i1, exit, &[], body, &[]);

        self.builder.switch_to_block(body);
        let i_body = self.builder.use_var(idx);
        let off = self
            .builder
            .ins()
            .imul_imm(i_body, i64::from(clif_type_size(elem_clif)));
        let addr = self.builder.ins().iadd(data, off);
        self.builder.ins().store(MemFlags::trusted(), zero, addr, 0);
        let next = self.builder.ins().iadd_imm(i_body, 1);
        self.builder.def_var(idx, next);
        self.builder.ins().jump(header, &[]);

        self.builder.switch_to_block(exit);
        Ok(())
    }

    fn alloc_array_storage(
        &mut self,
        elem_ty: &Type,
        len: usize,
    ) -> Result<(
        cranelift_codegen::ir::StackSlot,
        cranelift_codegen::ir::Type,
        u32,
    )> {
        let elem_clif = array_elem_to_clif(elem_ty);
        let elem_size = clif_type_size(elem_clif);
        let size = ARRAY_HEADER_BYTES as u32 + elem_size * len as u32;
        let slot = self.builder.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            size,
            3,
        ));
        Ok((slot, elem_clif, elem_size))
    }

    fn bool_cmp(
        &mut self,
        cc: IntCC,
        l: cranelift_codegen::ir::Value,
        r: cranelift_codegen::ir::Value,
    ) -> cranelift_codegen::ir::Value {
        self.builder.ins().icmp(cc, l, r)
    }

    fn narrow_for_array_store(
        &mut self,
        value: cranelift_codegen::ir::Value,
        elem_clif: cranelift_codegen::ir::Type,
    ) -> cranelift_codegen::ir::Value {
        if elem_clif == clif_types::I32 {
            self.builder.ins().ireduce(clif_types::I32, value)
        } else {
            value
        }
    }

    fn widen_array_element(
        &mut self,
        loaded: cranelift_codegen::ir::Value,
        elem_clif: cranelift_codegen::ir::Type,
    ) -> cranelift_codegen::ir::Value {
        if elem_clif == clif_types::I32 {
            self.builder.ins().sextend(clif_types::I64, loaded)
        } else {
            loaded
        }
    }

    fn as_i1(&mut self, value: cranelift_codegen::ir::Value) -> cranelift_codegen::ir::Value {
        let ty = self.builder.func.dfg.value_type(value);
        if ty == clif_types::I8 {
            value
        } else {
            let zero = self.builder.ins().iconst(ty, 0);
            self.builder.ins().icmp(IntCC::NotEqual, value, zero)
        }
    }
}

fn bind_array_param(
    builder: &mut FunctionBuilder,
    locals: &mut HashMap<String, LocalSlot>,
    name: &str,
    ptr: cranelift_codegen::ir::Value,
    elem: &Type,
    next_var: &mut u32,
) -> Result<()> {
    let ptr_ty = cranelift_codegen::ir::types::I64;
    let ptr_var = Variable::from_u32(*next_var);
    *next_var += 1;
    builder.declare_var(ptr_var, ptr_ty);
    builder.def_var(ptr_var, ptr);
    let elem_ty = array_element_type(elem);
    let elem_clif = array_elem_to_clif(&elem_ty);
    let elem_size = clif_type_size(elem_clif);
    locals.insert(
        name.to_string(),
        LocalSlot::Array(ArrayStorage {
            ptr: ptr_var,
            elem_clif,
            elem_size,
        }),
    );
    Ok(())
}

fn bind_local(
    builder: &mut FunctionBuilder,
    locals: &mut HashMap<String, LocalSlot>,
    name: &str,
    ty: &Type,
    value: cranelift_codegen::ir::Value,
    next_var: &mut u32,
) -> Result<()> {
    let clif_ty = type_to_clif(ty);
    let var = Variable::from_u32(*next_var);
    *next_var += 1;
    builder.declare_var(var, clif_ty);
    builder.def_var(var, value);
    locals.insert(name.to_string(), LocalSlot::Scalar(var));
    Ok(())
}

fn array_element_type(ty: &Type) -> Type {
    match ty {
        Type::Array(inner) => *inner.clone(),
        other => other.clone(),
    }
}

/// Java array elements use JVM-width layout (`int` → 4 bytes), not scalar locals (`int` → i64).
fn array_elem_to_clif(ty: &Type) -> cranelift_codegen::ir::Type {
    match ty {
        Type::Primitive(PrimitiveType::Int) => clif_types::I32,
        Type::Primitive(PrimitiveType::Long) => clif_types::I64,
        Type::Primitive(PrimitiveType::Byte) => clif_types::I8,
        Type::Primitive(PrimitiveType::Short) => clif_types::I16,
        Type::Primitive(PrimitiveType::Boolean) | Type::Primitive(PrimitiveType::Char) => {
            clif_types::I8
        }
        Type::Primitive(PrimitiveType::Float) => clif_types::F32,
        Type::Primitive(PrimitiveType::Double) => clif_types::F64,
        _ => type_to_clif(ty),
    }
}

fn type_to_clif(ty: &Type) -> cranelift_codegen::ir::Type {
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

fn clif_type_size(ty: cranelift_codegen::ir::Type) -> u32 {
    match ty {
        clif_types::I8 => 1,
        clif_types::I32 => 4,
        clif_types::I64 | clif_types::F64 => 8,
        clif_types::F32 => 4,
        _ => 8,
    }
}

fn is_system_out(expr: &Expr) -> bool {
    let ExprKind::FieldAccess { object, field } = &expr.kind else {
        return false;
    };
    if field != "out" {
        return false;
    }
    let ExprKind::Variable(system) = &object.kind else {
        return false;
    };
    system == "System"
}
