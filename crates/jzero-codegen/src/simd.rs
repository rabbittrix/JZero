//! SIMD helpers for Phase 3 hot paths (`int[]` reductions).

use crate::Result;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types as clif_types;
use cranelift_codegen::ir::{InstBuilder, MemFlags, Value};
use cranelift_frontend::{FunctionBuilder, Variable};
use jzero_arena::ARRAY_HEADER_BYTES;

const ARRAY_HEADER_I32: i32 = ARRAY_HEADER_BYTES as i32;
const LANES_I32: i64 = 4;
/// Sum all elements of a JZero `int[]` (`base` points at the length header).
pub fn i32_array_sum(
    builder: &mut FunctionBuilder,
    base: Value,
    simd: bool,
    next_var: &mut u32,
) -> Result<Value> {
    if simd {
        i32_array_sum_simd(builder, base, next_var)
    } else {
        Ok(i32_array_sum_scalar(builder, base, next_var))
    }
}

fn as_i1(
    builder: &mut FunctionBuilder,
    value: Value,
) -> Value {
    let ty = builder.func.dfg.value_type(value);
    if ty == clif_types::I8 {
        value
    } else {
        let zero = builder.ins().iconst(ty, 0);
        builder.ins().icmp(IntCC::NotEqual, value, zero)
    }
}

fn fresh_var(next_var: &mut u32, builder: &mut FunctionBuilder, ty: cranelift_codegen::ir::Type) -> Variable {
    let var = Variable::from_u32(*next_var);
    *next_var += 1;
    builder.declare_var(var, ty);
    var
}

fn i32_array_sum_scalar(
    builder: &mut FunctionBuilder,
    base: Value,
    next_var: &mut u32,
) -> Value {
    let len = builder
        .ins()
        .load(clif_types::I64, MemFlags::trusted(), base, 0);
    let data = builder
        .ins()
        .iadd_imm(base, i64::from(ARRAY_HEADER_I32));

    let header = builder.create_block();
    let body = builder.create_block();
    let exit = builder.create_block();
    let idx = fresh_var(next_var, builder, clif_types::I64);
    let acc = fresh_var(next_var, builder, clif_types::I64);
    let zero = builder.ins().iconst(clif_types::I64, 0);
    builder.def_var(idx, zero);
    builder.def_var(acc, zero);
    builder.ins().jump(header, &[]);

    builder.switch_to_block(header);
    let i = builder.use_var(idx);
    let done = builder
        .ins()
        .icmp(IntCC::UnsignedGreaterThanOrEqual, i, len);
    let done_i1 = as_i1(builder, done);
    builder.ins().brif(done_i1, exit, &[], body, &[]);

    builder.switch_to_block(body);
    let i_body = builder.use_var(idx);
    let off = builder.ins().imul_imm(i_body, 4);
    let addr = builder.ins().iadd(data, off);
    let v = builder
        .ins()
        .load(clif_types::I32, MemFlags::trusted(), addr, 0);
    let wide = builder.ins().sextend(clif_types::I64, v);
    let prev_acc = builder.use_var(acc);
    let sum = builder.ins().iadd(prev_acc, wide);
    builder.def_var(acc, sum);
    let next = builder.ins().iadd_imm(i_body, 1);
    builder.def_var(idx, next);
    builder.ins().jump(header, &[]);

    builder.switch_to_block(exit);
    builder.use_var(acc)
}

fn i32_array_sum_simd(
    builder: &mut FunctionBuilder,
    base: Value,
    next_var: &mut u32,
) -> Result<Value> {
    let len = builder
        .ins()
        .load(clif_types::I64, MemFlags::trusted(), base, 0);
    let data = builder
        .ins()
        .iadd_imm(base, i64::from(ARRAY_HEADER_I32));

    let lanes = builder.ins().iconst(clif_types::I64, LANES_I32);
    let vec_count = builder.ins().udiv(len, lanes);
    let tail_start = builder.ins().imul(vec_count, lanes);

    let acc = fresh_var(next_var, builder, clif_types::I64);
    let zero = builder.ins().iconst(clif_types::I64, 0);
    builder.def_var(acc, zero);

    let vec_header = builder.create_block();
    let vec_body = builder.create_block();
    let vec_exit = builder.create_block();
    let vec_idx = fresh_var(next_var, builder, clif_types::I64);
    builder.def_var(vec_idx, zero);
    builder.ins().jump(vec_header, &[]);

    builder.switch_to_block(vec_header);
    let vi = builder.use_var(vec_idx);
    let vec_done = builder
        .ins()
        .icmp(IntCC::UnsignedGreaterThanOrEqual, vi, vec_count);
    let vec_done_i1 = as_i1(builder, vec_done);
    builder.ins().brif(vec_done_i1, vec_exit, &[], vec_body, &[]);

    builder.switch_to_block(vec_body);
    let vi_body = builder.use_var(vec_idx);
    let base_idx = builder.ins().imul(vi_body, lanes);
    let mut chunk_sum = zero;
    for lane in 0..4i64 {
        let idx = builder.ins().iadd_imm(base_idx, lane);
        let off = builder.ins().imul_imm(idx, 4);
        let addr = builder.ins().iadd(data, off);
        let v = builder
            .ins()
            .load(clif_types::I32, MemFlags::trusted(), addr, 0);
        let wide = builder.ins().sextend(clif_types::I64, v);
        chunk_sum = builder.ins().iadd(chunk_sum, wide);
    }
    let prev_acc = builder.use_var(acc);
    let acc_next = builder.ins().iadd(prev_acc, chunk_sum);
    builder.def_var(acc, acc_next);
    let next_vi = builder.ins().iadd_imm(vi_body, 1);
    builder.def_var(vec_idx, next_vi);
    builder.ins().jump(vec_header, &[]);

    builder.switch_to_block(vec_exit);

    let tail_header = builder.create_block();
    let tail_body = builder.create_block();
    let tail_exit = builder.create_block();
    let tail_idx = fresh_var(next_var, builder, clif_types::I64);
    builder.def_var(tail_idx, tail_start);
    builder.ins().jump(tail_header, &[]);

    builder.switch_to_block(tail_header);
    let ti = builder.use_var(tail_idx);
    let tail_done = builder
        .ins()
        .icmp(IntCC::UnsignedGreaterThanOrEqual, ti, len);
    let tail_done_i1 = as_i1(builder, tail_done);
    builder.ins().brif(tail_done_i1, tail_exit, &[], tail_body, &[]);

    builder.switch_to_block(tail_body);
    let ti_body = builder.use_var(tail_idx);
    let off = builder.ins().imul_imm(ti_body, 4);
    let addr = builder.ins().iadd(data, off);
    let v = builder
        .ins()
        .load(clif_types::I32, MemFlags::trusted(), addr, 0);
    let wide = builder.ins().sextend(clif_types::I64, v);
    let tail_prev = builder.use_var(acc);
    let acc_tail = builder.ins().iadd(tail_prev, wide);
    builder.def_var(acc, acc_tail);
    let next_ti = builder.ins().iadd_imm(ti_body, 1);
    builder.def_var(tail_idx, next_ti);
    builder.ins().jump(tail_header, &[]);

    builder.switch_to_block(tail_exit);
    Ok(builder.use_var(acc))
}

/// Target supports Cranelift `i32x4` loads used by `vectorSum`.
pub fn target_supports_i32x4_simd(triple: &target_lexicon::Triple) -> bool {
    use target_lexicon::{Architecture, Triple};
    if *triple == Triple::host() {
        return cfg!(any(target_arch = "x86_64", target_arch = "aarch64"));
    }
    matches!(
        triple.architecture,
        Architecture::X86_64 | Architecture::Aarch64(_)
    )
}