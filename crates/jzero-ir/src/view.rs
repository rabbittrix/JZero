//! Direct View IR (Phase C.1) — host-owned buffers with memory facts.

use jzero_ast::{PrimitiveType, Type};
use serde::{Deserialize, Serialize};

pub type ValueId = u32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AliasingProof {
    NoAlias,
    Unknown,
}

/// Who owns the bytes backing a view (arena array vs network/Kafka host).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OwnerType {
    /// `@ZeroCopy` slice over a caller-owned or arena array (in-process).
    ArenaArray,
    /// TCP/socket or generic host I/O buffer.
    HostNetwork,
    /// Kafka (or similar broker) record payload view.
    KafkaPayload,
}

/// Carried on IR functions: proves a view's bounds and alias class at compile time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewMetadata {
    pub owner_type: OwnerType,
    pub owner_id: u32,
    pub max_bounds: u64,
    pub aliasing: AliasingProof,
    pub lifetime_scope: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IrType {
    I32,
    I64,
    View { element_type: Type, mutable: bool },
}

impl IrType {
    pub fn element_size_bytes(&self) -> u32 {
        match self {
            IrType::I32 => 4,
            IrType::I64 => 8,
            IrType::View { element_type, .. } => match element_type {
                Type::Primitive(PrimitiveType::Byte) | Type::Primitive(PrimitiveType::Boolean) => 1,
                Type::Primitive(PrimitiveType::Int) => 4,
                Type::Primitive(PrimitiveType::Long) => 8,
                _ => 4,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Inst {
    Nop,
    ConstI32 {
        dest: ValueId,
        value: i32,
    },
    AddI32 {
        dest: ValueId,
        left: ValueId,
        right: ValueId,
    },
    MulI32 {
        dest: ValueId,
        left: ValueId,
        right: ValueId,
    },
    /// `dest = left < right`
    LtI32 {
        dest: ValueId,
        left: ValueId,
        right: ValueId,
    },
    LeI32 {
        dest: ValueId,
        left: ValueId,
        right: ValueId,
    },
    AndI32 {
        dest: ValueId,
        left: ValueId,
        right: ValueId,
    },
    ShlI32 {
        dest: ValueId,
        left: ValueId,
        right: ValueId,
    },
    OrI32 {
        dest: ValueId,
        left: ValueId,
        right: ValueId,
    },
    /// SSA name for a function parameter.
    BindParam {
        dest: ValueId,
        param_index: usize,
    },
    /// Bind `@ZeroCopy` array parameter to a View value (ptr + length from header).
    ViewFromParam {
        dest: ValueId,
        param_index: usize,
        element_type: Type,
        mutable: bool,
        metadata_index: usize,
    },
    ViewLength {
        dest: ValueId,
        view: ValueId,
    },
    ViewLoad {
        dest: ValueId,
        view: ValueId,
        index: ValueId,
        unchecked: bool,
    },
    UncheckedViewLoad {
        dest: ValueId,
        view: ValueId,
        index: ValueId,
    },
    ViewStore {
        view: ValueId,
        index: ValueId,
        value: ValueId,
        unchecked: bool,
    },
    UncheckedViewStore {
        view: ValueId,
        index: ValueId,
        value: ValueId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terminator {
    Jump {
        target: String,
    },
    BranchIf {
        cond: ValueId,
        then_block: String,
        else_block: String,
    },
    Return {
        /// SSA value to return, when known at lower time (otherwise codegen uses `0`).
        value: Option<ValueId>,
    },
    PrintlnStr {
        value: String,
    },
}
