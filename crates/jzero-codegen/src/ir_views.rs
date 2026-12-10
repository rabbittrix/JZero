//! Lower View IR to Cranelift (Phase C.1 zero-copy kernel path).

use crate::{CodegenOptions, Result, build_isa, compile_err};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types as clif_types;
use cranelift_codegen::ir::{AbiParam, Function, InstBuilder, MemFlags, TrapCode, UserFuncName};
use cranelift_codegen::isa::CallConv;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use hashbrown::HashMap;
use jzero_arena::ARRAY_HEADER_BYTES;
use jzero_ast::PrimitiveType;
use jzero_ir::{
    BasicBlock, Function as IrFunction, Inst, IrType, Module as IrModule, Terminator, ValueId,
};

const HEADER_SIZE: i64 = ARRAY_HEADER_BYTES as i64;

struct ViewCodegen<'a> {
    builder: FunctionBuilder<'a>,
    values: HashMap<ValueId, cranelift_codegen::ir::Value>,
    views: HashMap<ValueId, (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value, i64, cranelift_codegen::ir::Type)>,
}

impl<'a> ViewCodegen<'a> {
    fn val(&self, id: ValueId) -> cranelift_codegen::ir::Value {
        *self
            .values
            .get(&id)
            .unwrap_or_else(|| panic!("missing value {id}"))
    }

    fn elem_clif(element: &jzero_ast::Type) -> cranelift_codegen::ir::Type {
        match element {
            jzero_ast::Type::Primitive(PrimitiveType::Byte) => clif_types::I8,
            jzero_ast::Type::Primitive(PrimitiveType::Int) => clif_types::I32,
            jzero_ast::Type::Primitive(PrimitiveType::Long) => clif_types::I64,
            _ => clif_types::I32,
        }
    }

    fn emit_bounds_check(
        &mut self,
        index: cranelift_codegen::ir::Value,
        len: cranelift_codegen::ir::Value,
    ) {
        let block_ok = self.builder.create_block();
        let block_trap = self.builder.create_block();
        let idx64 = self.builder.ins().sextend(clif_types::I64, index);
        let in_bounds = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedLessThan, idx64, len);
        self.builder
            .ins()
            .brif(in_bounds, block_ok, &[], block_trap, &[]);
        self.builder.switch_to_block(block_trap);
        self.builder.ins().trap(TrapCode::INTEGER_OVERFLOW);
        self.builder.seal_block(block_trap);
        self.builder.switch_to_block(block_ok);
        self.builder.seal_block(block_ok);
    }

    fn emit_view_load(
        &mut self,
        dest: ValueId,
        view: ValueId,
        index: ValueId,
        unchecked: bool,
    ) {
        let (base, len, elem_size, elem_clif) = self.views[&view];
        let index_v = self.val(index);
        if !unchecked {
            self.emit_bounds_check(index_v, len);
        }
        let idx64 = self.builder.ins().sextend(clif_types::I64, index_v);
        let elem_size_v = self.builder.ins().iconst(clif_types::I64, elem_size);
        let offset = self.builder.ins().imul(idx64, elem_size_v);
        let header = self.builder.ins().iconst(clif_types::I64, HEADER_SIZE);
        let data_base = self.builder.ins().iadd(base, header);
        let addr = self.builder.ins().iadd(data_base, offset);
        let loaded = self
            .builder
            .ins()
            .load(elem_clif, MemFlags::trusted(), addr, 0);
        let widened = if elem_clif == clif_types::I8 {
            self.builder.ins().uextend(clif_types::I32, loaded)
        } else if elem_clif == clif_types::I32 {
            loaded
        } else {
            self.builder.ins().ireduce(clif_types::I32, loaded)
        };
        self.values.insert(dest, widened);
    }

    fn emit_view_store(
        &mut self,
        view: ValueId,
        index: ValueId,
        value: ValueId,
        unchecked: bool,
    ) {
        let (base, len, elem_size, elem_clif) = self.views[&view];
        let index_v = self.val(index);
        if !unchecked {
            self.emit_bounds_check(index_v, len);
        }
        let idx64 = self.builder.ins().sextend(clif_types::I64, index_v);
        let elem_size_v = self.builder.ins().iconst(clif_types::I64, elem_size);
        let offset = self.builder.ins().imul(idx64, elem_size_v);
        let header = self.builder.ins().iconst(clif_types::I64, HEADER_SIZE);
        let data_base = self.builder.ins().iadd(base, header);
        let addr = self.builder.ins().iadd(data_base, offset);
        let store_val = self.val(value);
        let narrowed = if elem_clif == clif_types::I8 {
            self.builder.ins().ireduce(clif_types::I8, store_val)
        } else if elem_clif == clif_types::I32 {
            store_val
        } else {
            self.builder.ins().sextend(elem_clif, store_val)
        };
        self.builder
            .ins()
            .store(MemFlags::trusted(), narrowed, addr, 0);
    }

    fn emit_inst(
        &mut self,
        inst: &Inst,
        param_ptr: cranelift_codegen::ir::Value,
        param_factor: cranelift_codegen::ir::Value,
    ) {
        match inst {
            Inst::Nop => {}
            Inst::BindParam { dest, param_index } => {
                let v = if *param_index == 1 {
                    param_factor
                } else {
                    param_ptr
                };
                self.values.insert(*dest, v);
            }
            Inst::ViewFromParam {
                dest,
                element_type,
                ..
            } => {
                let elem_clif = Self::elem_clif(element_type);
                let elem_size = IrType::View {
                    element_type: element_type.clone(),
                    mutable: true,
                }
                .element_size_bytes() as i64;
                let len = self
                    .builder
                    .ins()
                    .load(clif_types::I64, MemFlags::trusted(), param_ptr, 0);
                self.views
                    .insert(*dest, (param_ptr, len, elem_size, elem_clif));
                self.values.insert(*dest, param_ptr);
            }
            Inst::ViewLength { dest, view } => {
                let (_, len, _, _) = self.views[view];
                let as_i32 = self.builder.ins().ireduce(clif_types::I32, len);
                self.values.insert(*dest, as_i32);
            }
            Inst::ConstI32 { dest, value } => {
                let v = self.builder.ins().iconst(clif_types::I32, *value as i64);
                self.values.insert(*dest, v);
            }
            Inst::AddI32 { dest, left, right } => {
                let l = self.val(*left);
                let r = self.val(*right);
                let v = self.builder.ins().iadd(l, r);
                self.values.insert(*dest, v);
            }
            Inst::MulI32 { dest, left, right } => {
                let l = self.val(*left);
                let r = self.val(*right);
                let v = self.builder.ins().imul(l, r);
                self.values.insert(*dest, v);
            }
            Inst::LtI32 { dest, left, right } => {
                let l = self.val(*left);
                let r = self.val(*right);
                let v = self
                    .builder
                    .ins()
                    .icmp(IntCC::SignedLessThan, l, r);
                self.values.insert(*dest, v);
            }
            Inst::LeI32 { dest, left, right } => {
                let l = self.val(*left);
                let r = self.val(*right);
                let v = self
                    .builder
                    .ins()
                    .icmp(IntCC::SignedLessThanOrEqual, l, r);
                self.values.insert(*dest, v);
            }
            Inst::AndI32 { dest, left, right } => {
                let l = self.val(*left);
                let r = self.val(*right);
                let v = self.builder.ins().band(l, r);
                self.values.insert(*dest, v);
            }
            Inst::ShlI32 { dest, left, right } => {
                let l = self.val(*left);
                let r = self.val(*right);
                let v = self.builder.ins().ishl(l, r);
                self.values.insert(*dest, v);
            }
            Inst::OrI32 { dest, left, right } => {
                let l = self.val(*left);
                let r = self.val(*right);
                let v = self.builder.ins().bor(l, r);
                self.values.insert(*dest, v);
            }
            Inst::ViewLoad {
                dest,
                view,
                index,
                unchecked,
                ..
            } => self.emit_view_load(*dest, *view, *index, *unchecked),
            Inst::UncheckedViewLoad {
                dest,
                view,
                index,
            } => self.emit_view_load(*dest, *view, *index, true),
            Inst::ViewStore {
                view,
                index,
                value,
                unchecked,
                ..
            } => self.emit_view_store(*view, *index, *value, *unchecked),
            Inst::UncheckedViewStore {
                view,
                index,
                value,
            } => self.emit_view_store(*view, *index, *value, true),
        }
    }

    fn emit_block(
        &mut self,
        block: &BasicBlock,
        blocks: &HashMap<String, cranelift_codegen::ir::Block>,
        param_ptr: cranelift_codegen::ir::Value,
        param_factor: cranelift_codegen::ir::Value,
    ) {
        let clif_block = blocks[&block.name];
        self.builder.switch_to_block(clif_block);
        for inst in &block.insts {
            self.emit_inst(inst, param_ptr, param_factor);
        }
        match &block.terminator {
            Terminator::Jump { target } => {
                self.builder.ins().jump(blocks[target], &[]);
            }
            Terminator::BranchIf {
                cond,
                then_block,
                else_block,
            } => {
                let c = self.val(*cond);
                self.builder.ins().brif(
                    c,
                    blocks[then_block],
                    &[],
                    blocks[else_block],
                    &[],
                );
            }
            Terminator::Return { value } => {
                let ret = value
                    .and_then(|id| self.values.get(&id).copied())
                    .unwrap_or_else(|| self.builder.ins().iconst(clif_types::I32, 0));
                self.builder.ins().return_(&[ret]);
            }
            Terminator::PrintlnStr { .. } => panic!("view kernel cannot println"),
        }
    }
}

fn build_clif_function(func: &IrFunction) -> Function {
    let mut sig = cranelift_codegen::ir::Signature::new(CallConv::SystemV);
    sig.params.push(AbiParam::new(clif_types::I64));
    sig.params.push(AbiParam::new(clif_types::I32));
    sig.returns.push(AbiParam::new(clif_types::I32));

    let mut clif = Function::with_name_signature(UserFuncName::testcase(func.name.as_str()), sig);

    let mut fn_ctx = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut clif, &mut fn_ctx);
    let entry = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    let param_ptr = builder.block_params(entry)[0];
    let param_factor = builder.block_params(entry)[1];

    let mut block_map = HashMap::new();
    block_map.insert("entry".to_string(), entry);
    for b in &func.blocks {
        if b.name != "entry" {
            block_map.insert(b.name.clone(), builder.create_block());
        }
    }

    let mut vgen = ViewCodegen {
        builder,
        values: HashMap::new(),
        views: HashMap::new(),
    };

    for b in &func.blocks {
        vgen.emit_block(b, &block_map, param_ptr, param_factor);
   }

    vgen.builder.seal_all_blocks();
    vgen.builder.finalize();
    clif
}

/// Compile the first view-kernel IR function and return Cranelift CLIF text (for tests).
pub fn compile_ir_views_clif_text(ir: &IrModule, opts: &CodegenOptions) -> Result<String> {
    let _isa = build_isa(&opts.triple, opts)?;
    let func = ir
        .functions
        .iter()
        .find(|f| !f.view_metadata.is_empty())
        .ok_or_else(|| compile_err("no view IR function"))?;
    let clif = build_clif_function(func);
    Ok(clif.to_string())
}

/// Count `trap` instructions in the `body` block region of kafka-style kernels.
pub fn count_kafka_body_traps(clif: &str) -> usize {
    let mut in_body = false;
    let mut count = 0usize;
    for line in clif.lines() {
        if line.contains("block body") {
            in_body = true;
            continue;
        }
        if in_body && line.starts_with("block ") && !line.contains("body") {
            break;
        }
        if in_body && line.contains("trap") {
            count += 1;
        }
    }
    count
}

/// Count `brif` in loop_body CLIF region (heuristic: lines after `block loop_body`).
pub fn count_loop_body_brif(clif: &str) -> usize {
    let mut in_body = false;
    let mut count = 0usize;
    for line in clif.lines() {
        if line.contains("block loop_body") {
            in_body = true;
            continue;
        }
        if in_body && line.starts_with("block ") && !line.contains("loop_body") {
            break;
        }
        if in_body && line.contains("brif") {
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_brif_helper() {
        let s = "block loop_body:\n    brif v1, block1, block2\nblock exit:\n";
        assert_eq!(count_loop_body_brif(s), 1);
    }
}