//! JZero AST - Abstract Syntax Tree definitions
//!
//! This crate defines the core data structures representing parsed Java code.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Source location span
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn merge(self, other: Self) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}

/// Primitive types supported in Phase 1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrimitiveType {
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
    Boolean,
    Char,
}

impl fmt::Display for PrimitiveType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Byte => write!(f, "byte"),
            Self::Short => write!(f, "short"),
            Self::Int => write!(f, "int"),
            Self::Long => write!(f, "long"),
            Self::Float => write!(f, "float"),
            Self::Double => write!(f, "double"),
            Self::Boolean => write!(f, "boolean"),
            Self::Char => write!(f, "char"),
        }
    }
}

/// Formal type parameter on a class or method (`T extends Serializable`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeParam {
    pub name: String,
    pub bounds: Vec<Type>,
    pub span: Span,
}

/// Type representation
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Type {
    Primitive(PrimitiveType),
    String,
    Array(Box<Type>),
    Class(String),
    Void,
    Option(Box<Type>),
    Result(Box<Type>, Box<Type>),
    /// Type parameter reference in generic scope (`T`).
    Generic {
        name: String,
        bounds: Vec<Type>,
    },
    /// Instantiated generic (`List<String>`).
    Parameterized {
        base: Box<Type>,
        args: Vec<Type>,
    },
    /// Wildcard (`?`, `? extends X`, `? super X`) — type-check only.
    Wildcard {
        bound: Option<Box<Type>>,
        is_super: bool,
    },
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Primitive(p) => write!(f, "{p}"),
            Self::String => write!(f, "String"),
            Self::Array(inner) => write!(f, "{inner}[]"),
            Self::Class(name) => write!(f, "{name}"),
            Self::Void => write!(f, "void"),
            Self::Option(inner) => write!(f, "Option<{inner}>"),
            Self::Result(ok, err) => write!(f, "Result<{ok}, {err}>"),
            Self::Generic { name, bounds } => {
                write!(f, "{name}")?;
                if !bounds.is_empty() {
                    write!(
                        f,
                        " extends {}",
                        bounds
                            .iter()
                            .map(|b| b.to_string())
                            .collect::<Vec<_>>()
                            .join(" & ")
                    )?;
                }
                Ok(())
            }
            Self::Parameterized { base, args } => {
                write!(
                    f,
                    "{}<{}>",
                    base,
                    args.iter()
                        .map(|a| a.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
            Self::Wildcard { bound, is_super } => match (bound.as_deref(), is_super) {
                (None, _) => write!(f, "?"),
                (Some(b), false) => write!(f, "? extends {b}"),
                (Some(b), true) => write!(f, "? super {b}"),
            },
        }
    }
}

/// Literal values
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Literal {
    Int(i64),
    Float(f64),
    Boolean(bool),
    Char(char),
    String(String),
    Null,
}

/// Binary operators
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Neq,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    BitAnd,
    BitOr,
    Shl,
}

/// Unary operators
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnOp {
    Neg,
    Not,
}

/// Expressions
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ExprKind {
    Literal(Literal),
    Variable(String),
    BinaryOp {
        left: Box<Expr>,
        op: BinOp,
        right: Box<Expr>,
    },
    UnaryOp {
        op: UnOp,
        operand: Box<Expr>,
    },
    MethodCall {
        object: Option<Box<Expr>>,
        method: String,
        type_args: Vec<Type>,
        args: Vec<Expr>,
    },
    /// `new Box<String>(...)` — validated in Phase B.1; lowering deferred.
    InstanceNew {
        class_type: Type,
        args: Vec<Expr>,
    },
    FieldAccess {
        object: Box<Expr>,
        field: String,
    },
    ArrayAccess {
        array: Box<Expr>,
        index: Box<Expr>,
    },
    ArrayInit {
        element_type: Type,
        elements: Vec<Expr>,
    },
    /// `new int[length]` — zero-filled arena/stack array (Phase 3).
    ArrayNew {
        element_type: Type,
        length: Box<Expr>,
    },
    Cast {
        target_type: Type,
        expr: Box<Expr>,
    },
}

/// Statements
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StmtKind {
    Expr(Expr),
    Let {
        name: String,
        type_ann: Option<Type>,
        initializer: Expr,
    },
    Assignment {
        target: Expr,
        value: Expr,
    },
    Return(Option<Expr>),
    If {
        condition: Expr,
        then_branch: Block,
        else_branch: Option<Block>,
    },
    While {
        condition: Expr,
        body: Block,
    },
    For {
        init: Box<Stmt>,
        condition: Expr,
        update: Box<Stmt>,
        body: Block,
    },
    Break,
    Continue,
    Block(Block),
}

/// Block of statements
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

/// Function parameter
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub annotations: Vec<Annotation>,
    pub name: String,
    pub type_ann: Type,
    pub span: Span,
}

/// Function definition
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Function {
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub return_type: Type,
    pub body: Block,
    pub is_static: bool,
    pub annotations: Vec<Annotation>,
    pub span: Span,
}

/// Class field
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub is_static: bool,
    pub name: String,
    pub type_ann: Type,
    pub span: Span,
}

/// Annotation
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Annotation {
    pub name: String,
    pub args: Vec<Expr>,
    pub span: Span,
}

/// Class definition
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Class {
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub fields: Vec<Field>,
    pub methods: Vec<Function>,
    pub parent: Option<String>,
    pub annotations: Vec<Annotation>,
    pub span: Span,
}

/// Top-level program
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub classes: Vec<Class>,
    pub functions: Vec<Function>,
}

impl Program {
    /// Locates `public static void main(String[] args)` in the first class (bootstrap subset).
    pub fn main_method(&self) -> Option<&Function> {
        let class = self.classes.first()?;
        class.methods.iter().find(|m| {
            m.is_static
                && m.name == "main"
                && m.return_type == Type::Void
                && m.params.len() == 1
                && m.params[0].type_ann == Type::Array(Box::new(Type::String))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_span_display() {
        let span = Span::new(10, 20);
        assert_eq!(span.to_string(), "10..20");
    }

    #[test]
    fn test_primitive_type_display() {
        assert_eq!(PrimitiveType::Int.to_string(), "int");
        assert_eq!(PrimitiveType::Boolean.to_string(), "boolean");
    }

    #[test]
    fn test_type_display() {
        let arr = Type::Array(Box::new(Type::Primitive(PrimitiveType::Int)));
        assert_eq!(arr.to_string(), "int[]");
    }

    #[test]
    fn generic_and_parameterized_display() {
        let serializable = Type::Class("Serializable".to_string());
        let t = Type::Generic {
            name: "T".to_string(),
            bounds: vec![serializable],
        };
        assert_eq!(t.to_string(), "T extends Serializable");

        let parameterized = Type::Parameterized {
            base: Box::new(Type::Class("Box".to_string())),
            args: vec![Type::String],
        };
        assert_eq!(parameterized.to_string(), "Box<String>");
    }

    #[test]
    fn wildcard_display() {
        let w = Type::Wildcard {
            bound: Some(Box::new(Type::Class("Number".to_string()))),
            is_super: false,
        };
        assert_eq!(w.to_string(), "? extends Number");
        assert_eq!(
            Type::Wildcard {
                bound: None,
                is_super: false,
            }
            .to_string(),
            "?"
        );
    }
}
