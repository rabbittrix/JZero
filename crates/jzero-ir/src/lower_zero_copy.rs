//! Lower `@ZeroCopy` scale kernels to View IR (no array copies).

use crate::view::{AliasingProof, Inst, IrType, OwnerType, Terminator, ValueId, ViewMetadata};
use crate::{BasicBlock, Function, IrError, Module};
use jzero_ast::{Function as AstFunction, Program, Type};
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

pub(crate) fn find_scale_method(program: &Program) -> Option<(&str, &AstFunction)> {
    let class = program.classes.first()?;
    for m in &class.methods {
        if m.name == "scale" && m.is_static && m.params.len() == 2 {
            return Some((class.name.as_str(), m));
        }
    }
    None
}

fn array_elem(ty: &Type) -> Option<Type> {
    match ty {
        Type::Array(inner) => Some(*inner.clone()),
        _ => None,
    }
}

fn is_zero_copy_param(typed: &CheckedProgram, class: &str, method: &str, index: usize) -> bool {
    let key = format!("{class}_{method}");
    typed
        .memory
        .methods
        .get(&key)
        .is_some_and(|m| m.zero_copy_params.contains(&index))
}

/// Lower `ScaleKernel.scale(@ZeroCopy int[]|byte[] buffer, int factor)` into View IR.
pub fn lower_zero_copy_kernel(typed: &CheckedProgram) -> Result<Module, IrError> {
    let program = &typed.program;
    let (class_name, method) =
        find_scale_method(program).ok_or_else(|| IrError::Lowering("no scale kernel".into()))?;

    let buffer_ty = method.params[0].type_ann.clone();
    let elem =
        array_elem(&buffer_ty).ok_or_else(|| IrError::Lowering("param 0 not array".into()))?;

    if !is_zero_copy_param(typed, class_name, "scale", 0) {
        return Err(IrError::Lowering("scale buffer must be @ZeroCopy".into()));
    }

    let view_meta = ViewMetadata {
        owner_type: OwnerType::ArenaArray,
        owner_id: 1,
        max_bounds: u64::MAX,
        aliasing: AliasingProof::NoAlias,
        lifetime_scope: "call".to_string(),
    };

    let mut ctx = LowerCtx { next_value: 0 };
    let v_view = ctx.fresh();
    let v_len = ctx.fresh();
    let v_i = ctx.fresh();
    let v_factor = ctx.fresh();
    let v_one = ctx.fresh();
    let v_cmp = ctx.fresh();
    let v_loaded = ctx.fresh();
    let v_prod = ctx.fresh();

    let entry = BasicBlock {
        name: "entry".to_string(),
        insts: vec![
            Inst::ViewFromParam {
                dest: v_view,
                param_index: 0,
                element_type: elem.clone(),
                mutable: true,
                metadata_index: 0,
            },
            Inst::ViewLength {
                dest: v_len,
                view: v_view,
            },
            Inst::BindParam {
                dest: v_factor,
                param_index: 1,
            },
            Inst::ConstI32 {
                dest: v_i,
                value: 0,
            },
            Inst::ConstI32 {
                dest: v_one,
                value: 1,
            },
        ],
        terminator: Terminator::Jump {
            target: "loop_head".to_string(),
        },
    };

    let loop_head = BasicBlock {
        name: "loop_head".to_string(),
        insts: vec![Inst::LtI32 {
            dest: v_cmp,
            left: v_i,
            right: v_len,
        }],
        terminator: Terminator::BranchIf {
            cond: v_cmp,
            then_block: "loop_body".to_string(),
            else_block: "exit".to_string(),
        },
    };

    let loop_body = BasicBlock {
        name: "loop_body".to_string(),
        insts: vec![
            Inst::ViewLoad {
                dest: v_loaded,
                view: v_view,
                index: v_i,
                unchecked: false,
            },
            Inst::MulI32 {
                dest: v_prod,
                left: v_loaded,
                right: v_factor,
            },
            Inst::ViewStore {
                view: v_view,
                index: v_i,
                value: v_prod,
                unchecked: false,
            },
            Inst::AddI32 {
                dest: v_i,
                left: v_i,
                right: v_one,
            },
        ],
        terminator: Terminator::Jump {
            target: "loop_head".to_string(),
        },
    };

    let exit = BasicBlock {
        name: "exit".to_string(),
        insts: vec![],
        terminator: Terminator::Return { value: None },
    };

    let func = Function {
        name: format!("{class_name}_scale"),
        params: vec![
            (
                "buffer".to_string(),
                IrType::View {
                    element_type: elem,
                    mutable: true,
                },
            ),
            ("factor".to_string(), IrType::I32),
        ],
        view_metadata: vec![view_meta],
        value_types: vec![
            (
                v_view,
                IrType::View {
                    element_type: array_elem(&buffer_ty).unwrap(),
                    mutable: true,
                },
            ),
            (v_len, IrType::I32),
            (v_i, IrType::I32),
            (v_factor, IrType::I32),
            (v_one, IrType::I32),
            (v_cmp, IrType::I32),
            (v_loaded, IrType::I32),
            (v_prod, IrType::I32),
        ],
        blocks: vec![entry, loop_head, loop_body, exit],
    };

    Ok(Module {
        name: class_name.to_string(),
        functions: vec![func],
    })
}
