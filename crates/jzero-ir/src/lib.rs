//! SSA-style intermediate representation for the JZero compiler (Phase 1 subset).

use jzero_ast::Program;
use jzero_types::{main_println_literal, CheckedProgram};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub name: String,
    pub functions: Vec<Function>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub blocks: Vec<BasicBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicBlock {
    pub name: String,
    pub insts: Vec<Inst>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inst {
    Nop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Terminator {
    PrintlnStr { value: String },
    Return,
}

#[derive(Debug, Error)]
pub enum IrError {
    #[error("lowering failed: {0}")]
    Lowering(String),
}

pub fn lower(typed: CheckedProgram) -> Result<Module, IrError> {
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
        terminator: Terminator::PrintlnStr {
            value: message,
        },
    };
    Ok(Module {
        name: class,
        functions: vec![Function {
            name: "main".to_string(),
            blocks: vec![entry],
        }],
    })
}

pub fn lower_checked(program: Program, typed: CheckedProgram) -> Result<Module, IrError> {
    let _ = &program;
    lower(typed)
}