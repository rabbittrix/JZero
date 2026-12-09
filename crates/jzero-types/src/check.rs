//! Phase 1b type checking for the CONTRACT Java subset.

use jzero_ast::*;
use std::collections::HashMap;
use thiserror::Error;

const ALLOWED_ANNOTATIONS: &[&str] = &["JZeroService", "ZeroCopy", "ArenaScope"];

#[derive(Debug, Error)]
pub enum TypeError {
    #[error("program must define exactly one public class in Phase 1b")]
    ClassCount,

    #[error("class name must match single-class program rules: {0}")]
    ClassName(String),

    #[error("program must define public static void main(String[] args)")]
    MissingMain,

    #[error("forbidden null literal in Phase 1 (use explicit types / Option later)")]
    NullLiteral,

    #[error("unsupported type `{name}` on annotation `@{ann}`")]
    BadAnnotation { ann: String, name: String },

    #[error("unknown annotation `@{0}` (allowed: @JZeroService, @ZeroCopy, @ArenaScope)")]
    UnknownAnnotation(String),

    #[error("unknown variable `{name}`")]
    UnknownVariable { name: String },

    #[error("unknown method `{name}`")]
    UnknownMethod { name: String },

    #[error("unknown field `{field}` on type {ty}")]
    UnknownField { field: String, ty: String },
    #[error("type mismatch: expected {expected}, found {found}")]
    TypeMismatch { expected: String, found: String },

    #[error("method `{name}` argument {index}: expected {expected}, found {found}")]
    BadArg {
        name: String,
        index: usize,
        expected: String,
        found: String,
    },

    #[error("array index must be int, found {0}")]
    BadIndex(String),

    #[error("array element count mismatch: declared {declared}, found {found}")]
    ArrayInitLen { declared: usize, found: usize },

    #[error("break outside of loop")]
    BreakOutsideLoop,

    #[error("continue outside of loop")]
    ContinueOutsideLoop,

    #[error("return type mismatch: expected {expected}, found {found}")]
    ReturnMismatch { expected: String, found: String },

    #[error("void function must not return a value")]
    ReturnInVoid,

    #[error("non-void function must return a value on all paths (simplified check failed)")]
    MissingReturn,

    #[error("only System.out.println(string literal|int) is supported in Phase 1b")]
    UnsupportedPrintln,

    #[error("unsupported expression in Phase 1b")]
    UnsupportedExpr,

    #[error("instance methods on classes are not supported in Phase 1b (use static)")]
    InstanceMethod,

    #[error("method overloading is not supported: {0}")]
    OverloadedMethod(String),

    #[error("@ZeroCopy is only allowed on int[] parameters")]
    ZeroCopyParam,

    #[error(
        "@ZeroCopy on parameters requires an explicit annotation per parameter, not on the method"
    )]
    ZeroCopyOnMethod,

    #[error("returning arrays is not supported in Phase 2 (value escapes arena scope)")]
    ArrayEscape,

    #[error(
        "passing an array to `{method}` parameter {index} requires `@ZeroCopy` on that parameter"
    )]
    ArrayPassedWithoutZeroCopy { method: String, index: usize },

    #[error("`JZeroBuffers.bindFromAddress` requires an `@ArenaScope` method")]
    BindFromAddressRequiresArena,

    #[error("`new int[length]` requires an `@ArenaScope` method")]
    ArrayNewRequiresArena,
}

/// Type-checked program ready for lowering/codegen.
///
/// Do not `derive(Eq)` here: `jzero_ast::Program` cannot implement `Eq` because the AST
/// includes `f64` literals (`Literal::Float`), and `f64` is not `Eq`.
#[derive(Debug, Clone)]
pub struct CheckedProgram {
    pub program: Program,
    pub memory: crate::memory::MemoryPlan,
}

impl PartialEq for CheckedProgram {
    fn eq(&self, other: &Self) -> bool {
        self.program == other.program && self.memory == other.memory
    }
}

struct MethodSig {
    params: Vec<Type>,
    return_type: Type,
    is_static: bool,
    zero_copy_params: Vec<usize>,
}

struct ClassEnv {
    methods: HashMap<String, MethodSig>,
}

struct CheckContext<'a> {
    env: &'a ClassEnv,
    arena_scoped: bool,
}

const JZERO_BUFFERS: &str = "JZeroBuffers";
const JZERO_SIMD: &str = "JZeroSimd";

/// Options for `type_check_with_options` (Phase 5 library / object-only hosts).
#[derive(Clone, Copy, Debug)]
pub struct TypeCheckOptions {
    /// When false, a `main` method is not required (AOT symbols linked into Rust hosts).
    pub require_main: bool,
}

impl Default for TypeCheckOptions {
    fn default() -> Self {
        Self { require_main: true }
    }
}

pub fn type_check(program: Program) -> Result<CheckedProgram, TypeError> {
    type_check_with_options(program, TypeCheckOptions::default())
}

pub fn type_check_with_options(
    program: Program,
    options: TypeCheckOptions,
) -> Result<CheckedProgram, TypeError> {
    if program.classes.len() != 1 {
        return Err(TypeError::ClassCount);
    }
    let class = &program.classes[0];
    validate_annotations(&class.annotations)?;

    let mut methods = HashMap::new();
    for m in &class.methods {
        if methods.contains_key(&m.name) {
            return Err(TypeError::OverloadedMethod(m.name.clone()));
        }
        let zero_copy_params = m
            .params
            .iter()
            .enumerate()
            .filter(|(_, p)| p.annotations.iter().any(|a| a.name == "ZeroCopy"))
            .map(|(i, _)| i)
            .collect();
        methods.insert(
            m.name.clone(),
            MethodSig {
                params: m.params.iter().map(|p| p.type_ann.clone()).collect(),
                return_type: m.return_type.clone(),
                is_static: m.is_static,
                zero_copy_params,
            },
        );
    }

    if options.require_main && program.main_method().is_none() {
        return Err(TypeError::MissingMain);
    }

    let env = ClassEnv { methods };

    for m in &class.methods {
        if !m.is_static && m.name != "main" {
            return Err(TypeError::InstanceMethod);
        }
        validate_annotations(&m.annotations)?;
        let arena_scoped = m.annotations.iter().any(|a| a.name == "ArenaScope");
        let ctx = CheckContext {
            env: &env,
            arena_scoped,
        };
        check_function(&ctx, m)?;
    }

    if !program.functions.is_empty() {
        return Err(TypeError::UnsupportedExpr);
    }

    let memory = crate::memory::plan_memory(&program);
    Ok(CheckedProgram { program, memory })
}

fn validate_annotations(anns: &[Annotation]) -> Result<(), TypeError> {
    for a in anns {
        if !ALLOWED_ANNOTATIONS.contains(&a.name.as_str()) {
            return Err(TypeError::UnknownAnnotation(a.name.clone()));
        }
        if !a.args.is_empty() {
            return Err(TypeError::BadAnnotation {
                ann: a.name.clone(),
                name: "arguments".to_string(),
            });
        }
    }
    Ok(())
}

fn check_function(ctx: &CheckContext<'_>, f: &Function) -> Result<(), TypeError> {
    validate_phase2_memory(f)?;
    let mut locals = HashMap::new();
    for p in &f.params {
        validate_annotations(&p.annotations)?;
        locals.insert(p.name.clone(), p.type_ann.clone());
    }
    check_block(ctx, &mut locals, &f.body, &f.return_type, 0)?;
    Ok(())
}

fn validate_phase2_memory(f: &Function) -> Result<(), TypeError> {
    if f.annotations.iter().any(|a| a.name == "ZeroCopy") {
        return Err(TypeError::ZeroCopyOnMethod);
    }
    if matches!(f.return_type, Type::Array(_)) {
        return Err(TypeError::ArrayEscape);
    }
    for p in &f.params {
        if !p.annotations.iter().any(|a| a.name == "ZeroCopy") {
            continue;
        }
        let Type::Array(inner) = &p.type_ann else {
            return Err(TypeError::ZeroCopyParam);
        };
        if !matches!(**inner, Type::Primitive(PrimitiveType::Int)) {
            return Err(TypeError::ZeroCopyParam);
        }
    }
    Ok(())
}

fn check_block(
    ctx: &CheckContext<'_>,
    locals: &mut HashMap<String, Type>,
    block: &Block,
    return_ty: &Type,
    loop_depth: u32,
) -> Result<(), TypeError> {
    for stmt in &block.stmts {
        check_stmt(ctx, locals, stmt, return_ty, loop_depth)?;
    }
    Ok(())
}

fn check_stmt(
    ctx: &CheckContext<'_>,
    locals: &mut HashMap<String, Type>,
    stmt: &Stmt,
    return_ty: &Type,
    loop_depth: u32,
) -> Result<(), TypeError> {
    match &stmt.kind {
        StmtKind::Let {
            name,
            type_ann,
            initializer,
        } => {
            let init_ty = check_expr_type(initializer, locals, ctx)?;
            let resolved = type_ann.clone().unwrap_or(init_ty.clone());
            if !types_compatible(&resolved, &init_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: resolved.to_string(),
                    found: init_ty.to_string(),
                });
            }
            locals.insert(name.clone(), resolved);
        }
        StmtKind::Assignment { target, value } => {
            let target_ty = check_lvalue(target, locals, ctx)?;
            let val_ty = check_expr_type(value, locals, ctx)?;
            if !types_compatible(&target_ty, &val_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: target_ty.to_string(),
                    found: val_ty.to_string(),
                });
            }
        }
        StmtKind::Expr(expr) => {
            let _ = check_expr_type(expr, locals, ctx)?;
        }
        StmtKind::Return(expr) => match (expr, return_ty) {
            (None, Type::Void) => {}
            (Some(_), Type::Void) => return Err(TypeError::ReturnInVoid),
            (None, ret) => {
                return Err(TypeError::ReturnMismatch {
                    expected: ret.to_string(),
                    found: "void".to_string(),
                });
            }
            (Some(e), ret) => {
                let got = check_expr_type(e, locals, ctx)?;
                if !types_compatible(ret, &got) {
                    return Err(TypeError::ReturnMismatch {
                        expected: ret.to_string(),
                        found: got.to_string(),
                    });
                }
            }
        },
        StmtKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            let cond_ty = check_expr_type(condition, locals, ctx)?;
            if !is_boolean(&cond_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: "boolean".to_string(),
                    found: cond_ty.to_string(),
                });
            }
            check_block(ctx, locals, then_branch, return_ty, loop_depth)?;
            if let Some(else_b) = else_branch {
                check_block(ctx, locals, else_b, return_ty, loop_depth)?;
            }
        }
        StmtKind::While { condition, body } => {
            let cond_ty = check_expr_type(condition, locals, ctx)?;
            if !is_boolean(&cond_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: "boolean".to_string(),
                    found: cond_ty.to_string(),
                });
            }
            check_block(ctx, locals, body, return_ty, loop_depth + 1)?;
        }
        StmtKind::For {
            init,
            condition,
            update,
            body,
        } => {
            check_stmt(ctx, locals, init, return_ty, loop_depth)?;
            let cond_ty = check_expr_type(condition, locals, ctx)?;
            if !is_boolean(&cond_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: "boolean".to_string(),
                    found: cond_ty.to_string(),
                });
            }
            check_block(ctx, locals, body, return_ty, loop_depth + 1)?;
            check_stmt(ctx, locals, update, return_ty, loop_depth)?;
        }
        StmtKind::Break => {
            if loop_depth == 0 {
                return Err(TypeError::BreakOutsideLoop);
            }
        }
        StmtKind::Continue => {
            if loop_depth == 0 {
                return Err(TypeError::ContinueOutsideLoop);
            }
        }
        StmtKind::Block(inner) => {
            check_block(ctx, locals, inner, return_ty, loop_depth)?;
        }
    }
    Ok(())
}

fn check_lvalue(
    expr: &Expr,
    locals: &HashMap<String, Type>,
    ctx: &CheckContext<'_>,
) -> Result<Type, TypeError> {
    match &expr.kind {
        ExprKind::Variable(name) => locals
            .get(name)
            .cloned()
            .ok_or_else(|| TypeError::UnknownVariable { name: name.clone() }),
        ExprKind::ArrayAccess { array, index } => {
            let idx_ty = check_expr_type(index, locals, ctx)?;
            if idx_ty != Type::Primitive(PrimitiveType::Int) {
                return Err(TypeError::BadIndex(idx_ty.to_string()));
            }
            let arr_ty = check_expr_type(array, locals, ctx)?;
            match arr_ty {
                Type::Array(inner) => Ok(*inner),
                other => Err(TypeError::TypeMismatch {
                    expected: "array".to_string(),
                    found: other.to_string(),
                }),
            }
        }
        _ => Err(TypeError::UnsupportedExpr),
    }
}

fn check_expr_type(
    expr: &Expr,
    locals: &HashMap<String, Type>,
    ctx: &CheckContext<'_>,
) -> Result<Type, TypeError> {
    match &expr.kind {
        ExprKind::Literal(Literal::Null) => Err(TypeError::NullLiteral),
        ExprKind::Literal(lit) => Ok(literal_type(lit)),
        ExprKind::Variable(name) => locals
            .get(name)
            .cloned()
            .ok_or_else(|| TypeError::UnknownVariable { name: name.clone() }),
        ExprKind::BinaryOp { left, op, right } => {
            let l = check_expr_type(left, locals, ctx)?;
            let r = check_expr_type(right, locals, ctx)?;
            match op {
                BinOp::And | BinOp::Or => {
                    if is_boolean(&l) && is_boolean(&r) {
                        Ok(Type::Primitive(PrimitiveType::Boolean))
                    } else {
                        Err(TypeError::TypeMismatch {
                            expected: "boolean".to_string(),
                            found: format!("{l} and {r}"),
                        })
                    }
                }
                BinOp::Eq | BinOp::Neq | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                    if types_compatible(&l, &r) {
                        Ok(Type::Primitive(PrimitiveType::Boolean))
                    } else {
                        Err(TypeError::TypeMismatch {
                            expected: l.to_string(),
                            found: r.to_string(),
                        })
                    }
                }
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                    if is_numeric(&l) && is_numeric(&r) && l == r {
                        Ok(l)
                    } else {
                        Err(TypeError::TypeMismatch {
                            expected: "same numeric type".to_string(),
                            found: format!("{l} vs {r}"),
                        })
                    }
                }
            }
        }
        ExprKind::UnaryOp { op, operand } => {
            let o = check_expr_type(operand, locals, ctx)?;
            match op {
                UnOp::Neg => {
                    if is_numeric(&o) {
                        Ok(o)
                    } else {
                        Err(TypeError::TypeMismatch {
                            expected: "numeric".to_string(),
                            found: o.to_string(),
                        })
                    }
                }
                UnOp::Not => {
                    if is_boolean(&o) {
                        Ok(Type::Primitive(PrimitiveType::Boolean))
                    } else {
                        Err(TypeError::TypeMismatch {
                            expected: "boolean".to_string(),
                            found: o.to_string(),
                        })
                    }
                }
            }
        }
        ExprKind::MethodCall {
            object,
            method,
            args,
        } => {
            if let Some(obj) = object.as_ref() {
                if is_system_out(obj) && method == "println" {
                    return check_println(args, locals, ctx);
                }
                if let ExprKind::Variable(class) = &obj.kind {
                    if class == JZERO_BUFFERS {
                        return check_jzero_buffers(method, args, locals, ctx);
                    }
                    if class == JZERO_SIMD {
                        return check_jzero_simd(method, args, locals, ctx);
                    }
                }
                return Err(TypeError::UnsupportedPrintln);
            }
            let sig = ctx
                .env
                .methods
                .get(method)
                .ok_or_else(|| TypeError::UnknownMethod {
                    name: method.clone(),
                })?;
            if !sig.is_static {
                return Err(TypeError::InstanceMethod);
            }
            if sig.params.len() != args.len() {
                return Err(TypeError::BadArg {
                    name: method.clone(),
                    index: 0,
                    expected: sig.params.len().to_string(),
                    found: args.len().to_string(),
                });
            }
            for (i, (p, arg)) in sig.params.iter().zip(args.iter()).enumerate() {
                let got = check_expr_type(arg, locals, ctx)?;
                if !types_compatible(p, &got) {
                    return Err(TypeError::BadArg {
                        name: method.clone(),
                        index: i,
                        expected: p.to_string(),
                        found: got.to_string(),
                    });
                }
                if matches!(got, Type::Array(_)) && !sig.zero_copy_params.contains(&i) {
                    return Err(TypeError::ArrayPassedWithoutZeroCopy {
                        method: method.clone(),
                        index: i,
                    });
                }
            }
            Ok(sig.return_type.clone())
        }
        ExprKind::FieldAccess { object, field } => {
            let obj_ty = check_expr_type(object, locals, ctx)?;
            if let Type::Array(_) = obj_ty {
                if field == "length" {
                    return Ok(Type::Primitive(PrimitiveType::Int));
                }
            }
            Err(TypeError::UnknownField {
                field: field.clone(),
                ty: obj_ty.to_string(),
            })
        }
        ExprKind::ArrayAccess { array, index } => {
            let idx_ty = check_expr_type(index, locals, ctx)?;
            if idx_ty != Type::Primitive(PrimitiveType::Int) {
                return Err(TypeError::BadIndex(idx_ty.to_string()));
            }
            let arr_ty = check_expr_type(array, locals, ctx)?;
            match arr_ty {
                Type::Array(inner) => Ok(*inner),
                other => Err(TypeError::TypeMismatch {
                    expected: "array".to_string(),
                    found: other.to_string(),
                }),
            }
        }
        ExprKind::ArrayInit {
            element_type,
            elements,
        } => {
            let elem = array_element_type(element_type);
            for e in elements {
                let t = check_expr_type(e, locals, ctx)?;
                if !types_compatible(&elem, &t) {
                    return Err(TypeError::TypeMismatch {
                        expected: elem.to_string(),
                        found: t.to_string(),
                    });
                }
            }
            Ok(Type::Array(Box::new(elem)))
        }
        ExprKind::ArrayNew {
            element_type,
            length,
        } => {
            if !ctx.arena_scoped {
                return Err(TypeError::ArrayNewRequiresArena);
            }
            let len_ty = check_expr_type(length, locals, ctx)?;
            if len_ty != Type::Primitive(PrimitiveType::Int) {
                return Err(TypeError::TypeMismatch {
                    expected: "int".to_string(),
                    found: len_ty.to_string(),
                });
            }
            let elem = array_element_type(element_type);
            if elem != Type::Primitive(PrimitiveType::Int) {
                return Err(TypeError::TypeMismatch {
                    expected: "int[]".to_string(),
                    found: format!("{}[]", elem),
                });
            }
            Ok(Type::Array(Box::new(elem)))
        }
        ExprKind::Cast { .. } => Err(TypeError::UnsupportedExpr),
    }
}

fn check_jzero_simd(
    method: &str,
    args: &[Expr],
    locals: &HashMap<String, Type>,
    ctx: &CheckContext<'_>,
) -> Result<Type, TypeError> {
    let _ = ctx;
    match method {
        "vectorSum" => {
            if args.len() != 1 {
                return Err(TypeError::BadArg {
                    name: format!("{JZERO_SIMD}.vectorSum"),
                    index: 0,
                    expected: "1".to_string(),
                    found: args.len().to_string(),
                });
            }
            let arg_ty = check_expr_type(&args[0], locals, ctx)?;
            let Type::Array(ref inner) = arg_ty else {
                return Err(TypeError::TypeMismatch {
                    expected: "int[]".to_string(),
                    found: arg_ty.to_string(),
                });
            };
            if !matches!(inner.as_ref(), Type::Primitive(PrimitiveType::Int)) {
                return Err(TypeError::TypeMismatch {
                    expected: "int[]".to_string(),
                    found: arg_ty.to_string(),
                });
            }
            Ok(Type::Primitive(PrimitiveType::Int))
        }
        _ => Err(TypeError::UnknownMethod {
            name: format!("{JZERO_SIMD}.{method}"),
        }),
    }
}

fn array_element_type(ty: &Type) -> Type {
    match ty {
        Type::Array(inner) => *inner.clone(),
        other => other.clone(),
    }
}

fn check_jzero_buffers(
    method: &str,
    args: &[Expr],
    locals: &HashMap<String, Type>,
    ctx: &CheckContext<'_>,
) -> Result<Type, TypeError> {
    match method {
        "addressOfElements" => {
            if args.len() != 1 {
                return Err(TypeError::BadArg {
                    name: format!("{JZERO_BUFFERS}.addressOfElements"),
                    index: 0,
                    expected: "1".to_string(),
                    found: args.len().to_string(),
                });
            }
            let arg_ty = check_expr_type(&args[0], locals, ctx)?;
            let Type::Array(ref inner) = arg_ty else {
                return Err(TypeError::TypeMismatch {
                    expected: "int[]".to_string(),
                    found: arg_ty.to_string(),
                });
            };
            if !matches!(inner.as_ref(), Type::Primitive(PrimitiveType::Int)) {
                return Err(TypeError::TypeMismatch {
                    expected: "int[]".to_string(),
                    found: arg_ty.to_string(),
                });
            }
            Ok(Type::Primitive(PrimitiveType::Int))
        }
        "bindFromAddress" => {
            if !ctx.arena_scoped {
                return Err(TypeError::BindFromAddressRequiresArena);
            }
            if args.len() != 2 {
                return Err(TypeError::BadArg {
                    name: format!("{JZERO_BUFFERS}.bindFromAddress"),
                    index: 0,
                    expected: "2".to_string(),
                    found: args.len().to_string(),
                });
            }
            for (i, arg) in args.iter().enumerate() {
                let ty = check_expr_type(arg, locals, ctx)?;
                let ok = if i == 0 {
                    matches!(
                        ty,
                        Type::Primitive(PrimitiveType::Int) | Type::Primitive(PrimitiveType::Long)
                    )
                } else {
                    matches!(ty, Type::Primitive(PrimitiveType::Int))
                };
                if !ok {
                    return Err(TypeError::BadArg {
                        name: format!("{JZERO_BUFFERS}.bindFromAddress"),
                        index: i,
                        expected: if i == 0 {
                            "int|long".to_string()
                        } else {
                            "int".to_string()
                        },
                        found: ty.to_string(),
                    });
                }
            }
            Ok(Type::Array(Box::new(Type::Primitive(PrimitiveType::Int))))
        }
        _ => Err(TypeError::UnknownMethod {
            name: format!("{JZERO_BUFFERS}.{method}"),
        }),
    }
}

fn check_println(
    args: &[Expr],
    locals: &HashMap<String, Type>,
    ctx: &CheckContext<'_>,
) -> Result<Type, TypeError> {
    if args.len() != 1 {
        return Err(TypeError::UnsupportedPrintln);
    }
    let t = check_expr_type(&args[0], locals, ctx)?;
    match t {
        Type::String => Ok(Type::Void),
        Type::Primitive(PrimitiveType::Int) => Ok(Type::Void),
        _ => Err(TypeError::UnsupportedPrintln),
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

fn literal_type(lit: &Literal) -> Type {
    match lit {
        Literal::Int(_) => Type::Primitive(PrimitiveType::Int),
        Literal::Float(_) => Type::Primitive(PrimitiveType::Double),
        Literal::Boolean(_) => Type::Primitive(PrimitiveType::Boolean),
        Literal::Char(_) => Type::Primitive(PrimitiveType::Char),
        Literal::String(_) => Type::String,
        Literal::Null => Type::Class("null".to_string()),
    }
}

fn is_boolean(ty: &Type) -> bool {
    matches!(ty, Type::Primitive(PrimitiveType::Boolean))
}

fn is_numeric(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Primitive(
            PrimitiveType::Int
                | PrimitiveType::Long
                | PrimitiveType::Byte
                | PrimitiveType::Short
                | PrimitiveType::Float
                | PrimitiveType::Double
                | PrimitiveType::Char
        )
    )
}

fn types_compatible(expected: &Type, found: &Type) -> bool {
    if expected == found {
        return true;
    }
    // int fits in long, etc. — keep strict equality for Phase 1b except int/long same family
    matches!(
        (expected, found),
        (
            Type::Primitive(PrimitiveType::Long),
            Type::Primitive(PrimitiveType::Int)
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jzero_parser::parse_source;

    #[test]
    fn hello_still_checks() {
        let src = r#"
public class HelloWorld {
    public static void main(String[] args) {
        System.out.println("Hello, JZero compiler!");
    }
}
"#;
        let program = parse_source(src).unwrap();
        type_check(program).unwrap();
    }

    #[test]
    fn array_arg_requires_zero_copy_param() {
        let src = r#"
public class Bad {
  public static void main(String[] args) {
    int[] a = new int[] { 1 };
    log(a);
  }
  public static void log(int[] buf) {
  }
}
"#;
        let program = parse_source(src).unwrap();
        let err = type_check(program).unwrap_err();
        assert!(matches!(err, TypeError::ArrayPassedWithoutZeroCopy { .. }));
    }
}
