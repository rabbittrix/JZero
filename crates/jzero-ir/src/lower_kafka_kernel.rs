//! Lower `KafkaProcessor.extractOrderId` to View IR over a host-owned payload.

use crate::view::{
    AliasingProof, Inst, IrType, OwnerType, Terminator, ValueId, ViewMetadata,
};
use crate::{BasicBlock, Function, IrError, Module};
use jzero_ast::{Function as AstFunction, PrimitiveType, Program, Type};
use jzero_types::CheckedProgram;

struct LowerCtx {
    next_value: ValueId,
}

impl LowerCtx {
    fn fresh(&mut self) -> ValueId {
        let v = self.next_value;
        self.next_value += 1;
        v
    }
}

pub(crate) fn find_extract_order_id(program: &Program) -> Option<(&str, &AstFunction)> {
    let class = program.classes.first()?;
    for m in &class.methods {
        if m.name == "extractOrderId" && m.is_static && m.params.len() == 2 {
            return Some((class.name.as_str(), m));
        }
    }
    None
}

fn is_zero_copy_param(typed: &CheckedProgram, class: &str, method: &str, index: usize) -> bool {
    let key = format!("{class}_{method}");
    typed
        .memory
        .methods
        .get(&key)
        .is_some_and(|m| m.zero_copy_params.contains(&index))
}

fn view_meta_kafka() -> ViewMetadata {
    ViewMetadata {
        owner_type: OwnerType::KafkaPayload,
        owner_id: 2,
        max_bounds: u64::MAX,
        aliasing: AliasingProof::NoAlias,
        lifetime_scope: "network_callback".to_string(),
    }
}

/// Lower host Kafka header read: four unchecked-eligible `ViewLoad`s at `offset + k`.
pub fn lower_kafka_extract_order_id(typed: &CheckedProgram) -> Result<Module, IrError> {
    let program = &typed.program;
    let (class_name, method) = find_extract_order_id(program)
        .ok_or_else(|| IrError::Lowering("no KafkaProcessor.extractOrderId".into()))?;

    let buffer_ty = method.params[0].type_ann.clone();
    let Type::Array(elem) = &buffer_ty else {
        return Err(IrError::Lowering("payload param not array".into()));
    };
    if !matches!(elem.as_ref(), Type::Primitive(PrimitiveType::Byte)) {
        return Err(IrError::Lowering("payload must be byte[]".into()));
    }
    if !is_zero_copy_param(typed, class_name, "extractOrderId", 0) {
        return Err(IrError::Lowering("payload must be @ZeroCopy".into()));
    }

    let mut ctx = LowerCtx { next_value: 0 };
    let v_view = ctx.fresh();
    let v_len = ctx.fresh();
    let v_offset = ctx.fresh();
    let v_four = ctx.fresh();
    let v_end = ctx.fresh();
    let v_proof = ctx.fresh();
    let v_i0 = ctx.fresh();
    let v_i1 = ctx.fresh();
    let v_i2 = ctx.fresh();
    let v_i3 = ctx.fresh();
    let v_c0 = ctx.fresh();
    let v_c1 = ctx.fresh();
    let v_c2 = ctx.fresh();
    let v_c3 = ctx.fresh();
    let v_mask = ctx.fresh();
    let v_b0 = ctx.fresh();
    let v_b1 = ctx.fresh();
    let v_b2 = ctx.fresh();
    let v_b3 = ctx.fresh();
    let v_s1 = ctx.fresh();
    let v_s2 = ctx.fresh();
    let v_s3 = ctx.fresh();
    let v_t1 = ctx.fresh();
    let v_t2 = ctx.fresh();
    let v_result = ctx.fresh();
    let v_k24 = ctx.fresh();
    let v_k16 = ctx.fresh();
    let v_k8 = ctx.fresh();
    let v_m0 = ctx.fresh();
    let v_m1 = ctx.fresh();
    let v_m2 = ctx.fresh();
    let v_m3 = ctx.fresh();

    let elem = Type::Primitive(PrimitiveType::Byte);
    let view_ty = IrType::View {
        element_type: elem.clone(),
        mutable: false,
    };

    let entry = BasicBlock {
        name: "entry".to_string(),
        insts: vec![
            Inst::ViewFromParam {
                dest: v_view,
                param_index: 0,
                element_type: elem.clone(),
                mutable: false,
                metadata_index: 0,
            },
            Inst::ViewLength {
                dest: v_len,
                view: v_view,
            },
            Inst::BindParam {
                dest: v_offset,
                param_index: 1,
            },
            Inst::ConstI32 {
                dest: v_four,
                value: 4,
            },
            Inst::AddI32 {
                dest: v_end,
                left: v_offset,
                right: v_four,
            },
            Inst::LeI32 {
                dest: v_proof,
                left: v_end,
                right: v_len,
            },
        ],
        terminator: Terminator::BranchIf {
            cond: v_proof,
            then_block: "body".to_string(),
            else_block: "trap".to_string(),
        },
    };

    let trap = BasicBlock {
        name: "trap".to_string(),
        insts: vec![],
        terminator: Terminator::Return { value: None },
    };

    let body = BasicBlock {
        name: "body".to_string(),
        insts: vec![
            Inst::ConstI32 {
                dest: v_c0,
                value: 0,
            },
            Inst::AddI32 {
                dest: v_i0,
                left: v_offset,
                right: v_c0,
            },
            Inst::ViewLoad {
                dest: v_b0,
                view: v_view,
                index: v_i0,
                unchecked: false,
            },
            Inst::ConstI32 {
                dest: v_c1,
                value: 1,
            },
            Inst::AddI32 {
                dest: v_i1,
                left: v_offset,
                right: v_c1,
            },
            Inst::ViewLoad {
                dest: v_b1,
                view: v_view,
                index: v_i1,
                unchecked: false,
            },
            Inst::ConstI32 {
                dest: v_c2,
                value: 2,
            },
            Inst::AddI32 {
                dest: v_i2,
                left: v_offset,
                right: v_c2,
            },
            Inst::ViewLoad {
                dest: v_b2,
                view: v_view,
                index: v_i2,
                unchecked: false,
            },
            Inst::ConstI32 {
                dest: v_c3,
                value: 3,
            },
            Inst::AddI32 {
                dest: v_i3,
                left: v_offset,
                right: v_c3,
            },
            Inst::ViewLoad {
                dest: v_b3,
                view: v_view,
                index: v_i3,
                unchecked: false,
            },
            Inst::ConstI32 {
                dest: v_mask,
                value: 0xFF,
            },
            Inst::AndI32 {
                dest: v_m0,
                left: v_b0,
                right: v_mask,
            },
            Inst::AndI32 {
                dest: v_m1,
                left: v_b1,
                right: v_mask,
            },
            Inst::AndI32 {
                dest: v_m2,
                left: v_b2,
                right: v_mask,
            },
            Inst::AndI32 {
                dest: v_m3,
                left: v_b3,
                right: v_mask,
            },
            Inst::ConstI32 {
                dest: v_k24,
                value: 24,
            },
            Inst::ShlI32 {
                dest: v_s1,
                left: v_m0,
                right: v_k24,
            },
            Inst::ConstI32 {
                dest: v_k16,
                value: 16,
            },
            Inst::ShlI32 {
                dest: v_s2,
                left: v_m1,
                right: v_k16,
            },
            Inst::ConstI32 {
                dest: v_k8,
                value: 8,
            },
            Inst::ShlI32 {
                dest: v_s3,
                left: v_m2,
                right: v_k8,
            },
            Inst::OrI32 {
                dest: v_t1,
                left: v_s1,
                right: v_s2,
            },
            Inst::OrI32 {
                dest: v_t2,
                left: v_t1,
                right: v_s3,
            },
            Inst::OrI32 {
                dest: v_result,
                left: v_t2,
                right: v_m3,
            },
        ],
        terminator: Terminator::Return {
            value: Some(v_result),
        },
    };

    let value_types = vec![
        (v_view, view_ty),
        (v_len, IrType::I32),
        (v_offset, IrType::I32),
        (v_four, IrType::I32),
        (v_end, IrType::I32),
        (v_proof, IrType::I32),
        (v_i0, IrType::I32),
        (v_i1, IrType::I32),
        (v_i2, IrType::I32),
        (v_i3, IrType::I32),
        (v_c0, IrType::I32),
        (v_c1, IrType::I32),
        (v_c2, IrType::I32),
        (v_c3, IrType::I32),
        (v_b0, IrType::I32),
        (v_b1, IrType::I32),
        (v_b2, IrType::I32),
        (v_b3, IrType::I32),
        (v_mask, IrType::I32),
        (v_s1, IrType::I32),
        (v_s2, IrType::I32),
        (v_s3, IrType::I32),
        (v_t1, IrType::I32),
        (v_t2, IrType::I32),
        (v_result, IrType::I32),
        (v_k24, IrType::I32),
        (v_k16, IrType::I32),
        (v_k8, IrType::I32),
        (v_m0, IrType::I32),
        (v_m1, IrType::I32),
        (v_m2, IrType::I32),
        (v_m3, IrType::I32),
    ];

    let func = Function {
        name: format!("{class_name}_extractOrderId"),
        params: vec![
            (
                "payload".to_string(),
                IrType::View {
                    element_type: elem,
                    mutable: false,
                },
            ),
            ("offset".to_string(), IrType::I32),
        ],
        view_metadata: vec![view_meta_kafka()],
        value_types,
        blocks: vec![entry, trap, body],
    };

    Ok(Module {
        name: class_name.to_string(),
        functions: vec![func],
    })
}