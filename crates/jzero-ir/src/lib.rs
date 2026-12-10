//! SSA-style intermediate representation for the JZero compiler.

pub(crate) mod lower_kafka_kernel;
pub(crate) mod lower_zero_copy;
pub mod view;

use jzero_ast::Program;
use jzero_types::{CheckedProgram, main_println_literal};
use lower_kafka_kernel::lower_kafka_extract_order_id;
use lower_zero_copy::lower_zero_copy_kernel;
use thiserror::Error;
pub use view::{
    AliasingProof, Inst, IrType, OwnerType, Terminator, ValueId, ViewMetadata,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub name: String,
    pub functions: Vec<Function>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: Vec<(String, IrType)>,
    pub view_metadata: Vec<ViewMetadata>,
    /// Types for SSA temporaries (ValueId → type).
    pub value_types: Vec<(ValueId, IrType)>,
    pub blocks: Vec<BasicBlock>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BasicBlock {
    pub name: String,
    pub insts: Vec<Inst>,
    pub terminator: Terminator,
}

#[derive(Debug, Error)]
pub enum IrError {
    #[error("lowering failed: {0}")]
    Lowering(String),
}

pub fn lower(typed: CheckedProgram) -> Result<Module, IrError> {
    if lower_kafka_kernel::find_extract_order_id(&typed.program).is_some() {
        return lower_kafka_extract_order_id(&typed);
    }
    if lower_zero_copy::find_scale_method(&typed.program).is_some() {
        return lower_zero_copy_kernel(&typed);
    }
    let message = main_println_literal(&typed.program)
        .ok_or_else(|| IrError::Lowering("main is not bootstrap println".into()))?;
    let class = typed
        .program
        .classes
        .first()
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "module".to_string());
    let entry = BasicBlock {
        name: "entry".to_string(),
        insts: vec![Inst::Nop],
        terminator: Terminator::PrintlnStr { value: message },
    };
    Ok(Module {
        name: class,
        functions: vec![Function {
            name: "main".to_string(),
            params: vec![],
            view_metadata: vec![],
            value_types: vec![],
            blocks: vec![entry],
        }],
    })
}

pub fn lower_checked(program: Program, typed: CheckedProgram) -> Result<Module, IrError> {
    let _ = program;
    lower(typed)
}

pub fn lower_zero_copy(typed: &CheckedProgram) -> Result<Module, IrError> {
    lower_zero_copy_kernel(typed)
}

pub fn lower_kafka_kernel(typed: &CheckedProgram) -> Result<Module, IrError> {
    lower_kafka_extract_order_id(typed)
}

/// True if the module uses View IR (not bootstrap println).
pub fn module_uses_views(module: &Module) -> bool {
    module.functions.iter().any(|f| {
        f.blocks
            .iter()
            .flat_map(|b| &b.insts)
            .any(|i| matches!(i, Inst::ViewLoad { .. } | Inst::ViewStore { .. }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bootstrap_lowering_still_works() {
        let src = r#"
public class HelloWorld {
    public static void main(String[] args) {
        System.out.println("Hello, JZero compiler!");
    }
}
"#;
        let program = jzero_parser::parse_source(src).unwrap();
        let typed = jzero_types::type_check(program).unwrap();
        let ir = lower(typed).unwrap();
        assert!(!module_uses_views(&ir));
    }
}