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

    #[error("@ZeroCopy is only allowed on int[] or byte[] parameters")]
    ZeroCopyParam,

    #[error(
        "@ZeroCopy on parameters requires an explicit annotation per parameter, not on the method"
    )]
    ZeroCopyOnMethod,

    #[error("returning arrays is not supported in Phase 2 (value escapes arena scope)")]
    ArrayEscape,

    #[error(
        "host-owned buffer cannot escape its lifetime scope: {detail} (see CONTRACT.md § Direct views)"
    )]
    LifetimeEscapeError { detail: String },

    #[error("host-owned buffer cannot be copied into a heap array (see CONTRACT.md § Host-owned buffers)")]
    HostBufferCopyForbidden,

    #[error(
        "passing an array to `{method}` parameter {index} requires `@ZeroCopy` on that parameter"
    )]
    ArrayPassedWithoutZeroCopy { method: String, index: usize },

    #[error("`JZeroBuffers.bindFromAddress` requires an `@ArenaScope` method")]
    BindFromAddressRequiresArena,

    #[error("`new int[length]` requires an `@ArenaScope` method")]
    ArrayNewRequiresArena,

    #[error("{0}")]
    Generics(#[from] crate::generics::GenericCheckError),

    #[error("wildcard types cannot be used where a concrete layout is required")]
    WildcardLayout,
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
    type_params: Vec<TypeParam>,
    params: Vec<Type>,
    return_type: Type,
    is_static: bool,
    zero_copy_params: Vec<usize>,
}

struct ClassEnv {
    methods: HashMap<String, MethodSig>,
    static_fields: HashMap<String, Type>,
}

struct CheckContext<'a> {
    env: &'a ClassEnv,
    arena_scoped: bool,
    class_name: &'a str,
    class_generics: &'a crate::generics::GenericClassDecl,
    generic_scope: HashMap<String, TypeParam>,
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

    let class_generics = crate::generics::GenericClassDecl {
        type_params: class.type_params.clone(),
    };
    for tp in &class.type_params {
        for bound in &tp.bounds {
            ensure_layout_type(bound)?;
        }
    }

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
                type_params: m.type_params.clone(),
                params: m.params.iter().map(|p| p.type_ann.clone()).collect(),
                return_type: m.return_type.clone(),
                is_static: m.is_static,
                zero_copy_params,
            },
        );
    }

    for field in &class.fields {
        let resolved = crate::generics::resolve_in_scope(
            &field.type_ann,
            &scope_from_params(&class.type_params),
        );
        ensure_type_admitted(&class.name, &class_generics, &resolved)?;
    }

    if options.require_main && program.main_method().is_none() {
        return Err(TypeError::MissingMain);
    }

    let mut static_fields = HashMap::new();
    for field in &class.fields {
        if field.is_static {
            let resolved = crate::generics::resolve_in_scope(
                &field.type_ann,
                &scope_from_params(&class.type_params),
            );
            static_fields.insert(field.name.clone(), resolved);
        }
    }

    let env = ClassEnv {
        methods,
        static_fields,
    };

    for m in &class.methods {
        if !m.is_static && m.name != "main" {
            return Err(TypeError::InstanceMethod);
        }
        validate_annotations(&m.annotations)?;
        let arena_scoped = m.annotations.iter().any(|a| a.name == "ArenaScope");
        let mut generic_scope = scope_from_params(&class.type_params);
        for tp in &m.type_params {
            generic_scope.insert(tp.name.clone(), tp.clone());
        }
        let ctx = CheckContext {
            env: &env,
            arena_scoped,
            class_name: &class.name,
            class_generics: &class_generics,
            generic_scope,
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

fn scope_from_params(params: &[TypeParam]) -> HashMap<String, TypeParam> {
    params.iter().map(|p| (p.name.clone(), p.clone())).collect()
}

fn ensure_layout_type(ty: &Type) -> Result<(), TypeError> {
    if matches!(ty, Type::Wildcard { .. }) {
        return Err(TypeError::WildcardLayout);
    }
    Ok(())
}

fn ensure_type_admitted(
    class_name: &str,
    decl: &crate::generics::GenericClassDecl,
    ty: &Type,
) -> Result<(), TypeError> {
    if crate::generics::class_type_is_raw(class_name, ty, decl) {
        return Err(crate::generics::GenericCheckError::RawType {
            name: class_name.to_string(),
        }
        .into());
    }
    if matches!(ty, Type::Wildcard { .. }) {
        return Err(TypeError::WildcardLayout);
    }
    if let Type::Parameterized { base, args } = ty {
        if let Type::Class(name) = base.as_ref() {
            if name == class_name {
                crate::generics::validate_instantiation(decl, args)?;
            }
        }
    }
    if let Type::Array(inner) = ty {
        if crate::generics::is_generic_array_element(inner) {
            return Err(crate::generics::GenericCheckError::GenericArray.into());
        }
    }
    Ok(())
}

fn resolve_ann(ty: &Type, ctx: &CheckContext<'_>) -> Type {
    crate::generics::resolve_in_scope(ty, &ctx.generic_scope)
}

fn check_function(ctx: &CheckContext<'_>, f: &Function) -> Result<(), TypeError> {
    validate_phase2_memory(f)?;
    let mut locals = HashMap::new();
    let mut host_params = HashMap::new();
    for p in &f.params {
        validate_annotations(&p.annotations)?;
        let resolved = resolve_ann(&p.type_ann, ctx);
        ensure_type_admitted(ctx.class_name, ctx.class_generics, &resolved)?;
        let host = p.annotations.iter().any(|a| a.name == "ZeroCopy");
        if host {
            host_params.insert(p.name.clone(), true);
        }
        locals.insert(p.name.clone(), resolved);
    }
    let return_resolved = resolve_ann(&f.return_type, ctx);
    ensure_type_admitted(ctx.class_name, ctx.class_generics, &return_resolved)?;
    check_block(
        ctx,
        &mut locals,
        &mut host_params,
        &f.body,
        &return_resolved,
        0,
    )?;
    Ok(())
}

fn validate_phase2_memory(f: &Function) -> Result<(), TypeError> {
    if f.annotations.iter().any(|a| a.name == "ZeroCopy") {
        return Err(TypeError::ZeroCopyOnMethod);
    }
    for p in &f.params {
        if !p.annotations.iter().any(|a| a.name == "ZeroCopy") {
            continue;
        }
        let Type::Array(inner) = &p.type_ann else {
            return Err(TypeError::ZeroCopyParam);
        };
        let ok = matches!(
            **inner,
            Type::Primitive(PrimitiveType::Int) | Type::Primitive(PrimitiveType::Byte)
        );
        if !ok {
            return Err(TypeError::ZeroCopyParam);
        }
    }
    Ok(())
}

fn check_block(
    ctx: &CheckContext<'_>,
    locals: &mut HashMap<String, Type>,
    host_params: &mut HashMap<String, bool>,
    block: &Block,
    return_ty: &Type,
    loop_depth: u32,
) -> Result<(), TypeError> {
    for stmt in &block.stmts {
        check_stmt(
            ctx,
            locals,
            host_params,
            stmt,
            return_ty,
            loop_depth,
        )?;
    }
    Ok(())
}

fn expr_is_host_view(
    expr: &Expr,
    host_params: &HashMap<String, bool>,
) -> bool {
    matches!(
        &expr.kind,
        ExprKind::Variable(name) if host_params.get(name) == Some(&true)
    )
}

fn reject_host_copy(
    host_params: &HashMap<String, bool>,
    value: &Expr,
) -> Result<(), TypeError> {
    if expr_is_host_view(value, host_params) {
        return Err(TypeError::HostBufferCopyForbidden);
    }
    Ok(())
}

fn check_stmt(
    ctx: &CheckContext<'_>,
    locals: &mut HashMap<String, Type>,
    host_params: &mut HashMap<String, bool>,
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
            let init_ty = check_expr_type(initializer, locals, host_params, ctx)?;
            let resolved = type_ann
                .as_ref()
                .map(|t| resolve_ann(t, ctx))
                .unwrap_or(init_ty.clone());
            if type_ann.is_some() {
                ensure_type_admitted(ctx.class_name, ctx.class_generics, &resolved)?;
            }
            if !types_compatible(&resolved, &init_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: resolved.to_string(),
                    found: init_ty.to_string(),
                });
            }
            reject_host_copy(host_params, initializer)?;
            locals.insert(name.clone(), resolved);
        }
        StmtKind::Assignment { target, value } => {
            if let ExprKind::Variable(name) = &target.kind
                && ctx.env.static_fields.contains_key(name)
                && expr_is_host_view(value, host_params)
            {
                return Err(TypeError::LifetimeEscapeError {
                    detail: format!("cannot store host buffer in static field `{name}`"),
                });
            }
            let target_ty = check_lvalue(target, locals, host_params, ctx)?;
            let val_ty = check_expr_type(value, locals, host_params, ctx)?;
            if !types_compatible(&target_ty, &val_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: target_ty.to_string(),
                    found: val_ty.to_string(),
                });
            }
            reject_host_copy(host_params, value)?;
        }
        StmtKind::Expr(expr) => {
            let _ = check_expr_type(expr, locals, host_params, ctx)?;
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
                if expr_is_host_view(e, host_params) {
                    return Err(TypeError::LifetimeEscapeError {
                        detail: "cannot return a host-owned buffer from this function".into(),
                    });
                }
                let got = check_expr_type(e, locals, host_params, ctx)?;
                if matches!(got, Type::Array(_)) {
                    return Err(TypeError::ArrayEscape);
                }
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
            let cond_ty = check_expr_type(condition, locals, host_params, ctx)?;
            if !is_boolean(&cond_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: "boolean".to_string(),
                    found: cond_ty.to_string(),
                });
            }
            check_block(
                ctx,
                locals,
                host_params,
                then_branch,
                return_ty,
                loop_depth,
            )?;
            if let Some(else_b) = else_branch {
                check_block(ctx, locals, host_params, else_b, return_ty, loop_depth)?;
            }
        }
        StmtKind::While { condition, body } => {
            let cond_ty = check_expr_type(condition, locals, host_params, ctx)?;
            if !is_boolean(&cond_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: "boolean".to_string(),
                    found: cond_ty.to_string(),
                });
            }
            check_block(
                ctx,
                locals,
                host_params,
                body,
                return_ty,
                loop_depth + 1,
            )?;
        }
        StmtKind::For {
            init,
            condition,
            update,
            body,
        } => {
            check_stmt(
                ctx,
                locals,
                host_params,
                init,
                return_ty,
                loop_depth,
            )?;
            let cond_ty = check_expr_type(condition, locals, host_params, ctx)?;
            if !is_boolean(&cond_ty) {
                return Err(TypeError::TypeMismatch {
                    expected: "boolean".to_string(),
                    found: cond_ty.to_string(),
                });
            }
            check_block(
                ctx,
                locals,
                host_params,
                body,
                return_ty,
                loop_depth + 1,
            )?;
            check_stmt(
                ctx,
                locals,
                host_params,
                update,
                return_ty,
                loop_depth,
            )?;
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
            check_block(ctx, locals, host_params, inner, return_ty, loop_depth)?;
        }
    }
    Ok(())
}

fn check_lvalue(
    expr: &Expr,
    locals: &HashMap<String, Type>,
    host_params: &HashMap<String, bool>,
    ctx: &CheckContext<'_>,
) -> Result<Type, TypeError> {
    match &expr.kind {
        ExprKind::Variable(name) => locals
            .get(name)
            .cloned()
            .ok_or_else(|| TypeError::UnknownVariable { name: name.clone() }),
        ExprKind::ArrayAccess { array, index } => {
            let idx_ty = check_expr_type(index, locals, host_params, ctx)?;
            if idx_ty != Type::Primitive(PrimitiveType::Int) {
                return Err(TypeError::BadIndex(idx_ty.to_string()));
            }
            let arr_ty = check_expr_type(array, locals, host_params, ctx)?;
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
    host_params: &HashMap<String, bool>,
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
            let l = check_expr_type(left, locals, host_params, ctx)?;
            let r = check_expr_type(right, locals, host_params, ctx)?;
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
                BinOp::BitAnd | BinOp::BitOr | BinOp::Shl => {
                    if is_bitwise_int_pair(&l, &r) {
                        Ok(Type::Primitive(PrimitiveType::Int))
                    } else {
                        Err(TypeError::TypeMismatch {
                            expected: "int".to_string(),
                            found: format!("{l} vs {r}"),
                        })
                    }
                }
            }
        }
        ExprKind::UnaryOp { op, operand } => {
            let o = check_expr_type(operand, locals, host_params, ctx)?;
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
        ExprKind::InstanceNew { class_type, args } => {
            ensure_type_admitted(ctx.class_name, ctx.class_generics, class_type)?;
            if crate::generics::class_type_is_raw(ctx.class_name, class_type, ctx.class_generics) {
                return Err(crate::generics::GenericCheckError::RawType {
                    name: ctx.class_name.to_string(),
                }
                .into());
            }
            if let Type::Parameterized {
                args: type_args, ..
            } = class_type
            {
                crate::generics::validate_instantiation(ctx.class_generics, type_args)?;
            } else if ctx.class_generics.arity() > 0 {
                return Err(crate::generics::GenericCheckError::RawType {
                    name: ctx.class_name.to_string(),
                }
                .into());
            }
            for arg in args {
                let _ = check_expr_type(arg, locals, host_params, ctx)?;
            }
            Ok(class_type.clone())
        }
        ExprKind::MethodCall {
            object,
            method,
            type_args,
            args,
        } => {
            if let Some(obj) = object.as_ref() {
                if is_system_out(obj) && method == "println" {
                    return check_println(args, locals, host_params, ctx);
                }
                if let ExprKind::Variable(class) = &obj.kind {
                    if class == JZERO_BUFFERS {
                        return check_jzero_buffers(method, args, locals, host_params, ctx);
                    }
                    if class == JZERO_SIMD {
                        return check_jzero_simd(method, args, locals, host_params, ctx);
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
            if !sig.type_params.is_empty() {
                if type_args.len() != sig.type_params.len() {
                    return Err(crate::generics::GenericCheckError::Arity {
                        name: method.clone(),
                        expected: sig.type_params.len(),
                        found: type_args.len(),
                    }
                    .into());
                }
                for (param, actual) in sig.type_params.iter().zip(type_args.iter()) {
                    if !crate::generics::is_admitted_concrete(actual) {
                        return Err(crate::generics::GenericCheckError::NotConcrete {
                            param: param.name.clone(),
                        }
                        .into());
                    }
                    for bound in &param.bounds {
                        if !crate::generics::satisfies_bound(actual, bound) {
                            return Err(crate::generics::GenericCheckError::Bound {
                                param: param.name.clone(),
                                bound: bound.to_string(),
                                found: actual.to_string(),
                            }
                            .into());
                        }
                    }
                }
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
                let got = check_expr_type(arg, locals, host_params, ctx)?;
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
            let obj_ty = check_expr_type(object, locals, host_params, ctx)?;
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
            let idx_ty = check_expr_type(index, locals, host_params, ctx)?;
            if idx_ty != Type::Primitive(PrimitiveType::Int) {
                return Err(TypeError::BadIndex(idx_ty.to_string()));
            }
            let arr_ty = check_expr_type(array, locals, host_params, ctx)?;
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
            let elem_ty = resolve_ann(element_type, ctx);
            if crate::generics::is_generic_array_element(&elem_ty) {
                return Err(crate::generics::GenericCheckError::GenericArray.into());
            }
            let elem = array_element_type(&elem_ty);
            for e in elements {
                let t = check_expr_type(e, locals, host_params, ctx)?;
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
            let elem_ty = resolve_ann(element_type, ctx);
            if crate::generics::is_generic_array_element(&elem_ty) {
                return Err(crate::generics::GenericCheckError::GenericArray.into());
            }
            if !ctx.arena_scoped {
                return Err(TypeError::ArrayNewRequiresArena);
            }
            let len_ty = check_expr_type(length, locals, host_params, ctx)?;
            if len_ty != Type::Primitive(PrimitiveType::Int) {
                return Err(TypeError::TypeMismatch {
                    expected: "int".to_string(),
                    found: len_ty.to_string(),
                });
            }
            let elem = array_element_type(&elem_ty);
            if elem != Type::Primitive(PrimitiveType::Int) {
                return Err(TypeError::TypeMismatch {
                    expected: "int[]".to_string(),
                    found: format!("{elem}[]"),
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
    host_params: &HashMap<String, bool>,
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
            let arg_ty = check_expr_type(&args[0], locals, host_params, ctx)?;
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
    host_params: &HashMap<String, bool>,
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
            let arg_ty = check_expr_type(&args[0], locals, host_params, ctx)?;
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
                let ty = check_expr_type(arg, locals, host_params, ctx)?;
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
    host_params: &HashMap<String, bool>,
    ctx: &CheckContext<'_>,
) -> Result<Type, TypeError> {
    if args.len() != 1 {
        return Err(TypeError::UnsupportedPrintln);
    }
    let t = check_expr_type(&args[0], locals, host_params, ctx)?;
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

fn is_bitwise_int_pair(left: &Type, right: &Type) -> bool {
    let widen = |t: &Type| -> Type {
        if matches!(
            t,
            Type::Primitive(PrimitiveType::Byte)
                | Type::Primitive(PrimitiveType::Short)
                | Type::Primitive(PrimitiveType::Char)
        ) {
            Type::Primitive(PrimitiveType::Int)
        } else {
            t.clone()
        }
    };
    widen(left) == Type::Primitive(PrimitiveType::Int)
        && widen(right) == Type::Primitive(PrimitiveType::Int)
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
        ) | (
            Type::Primitive(PrimitiveType::Int),
            Type::Primitive(PrimitiveType::Byte)
        ) | (
            Type::Primitive(PrimitiveType::Int),
            Type::Primitive(PrimitiveType::Short)
        ) | (
            Type::Primitive(PrimitiveType::Int),
            Type::Primitive(PrimitiveType::Char)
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
    fn generic_class_with_serializable_bound() {
        let src = r#"
public class Box<T extends Serializable> {
    public static void main(String[] args) {
        System.out.println("ok");
    }
}
"#;
        let program = parse_source(src).unwrap();
        assert!(!program.classes[0].type_params.is_empty());
        type_check(program).unwrap();
    }

    #[test]
    fn reject_generic_array_new() {
        let src = r#"
public class Bad<T extends Serializable> {
    public static void main(String[] args) {
        new T[10];
    }
}
"#;
        let program = parse_source(src).unwrap();
        let err = type_check(program).unwrap_err();
        assert!(matches!(
            err,
            TypeError::Generics(crate::generics::GenericCheckError::GenericArray)
        ));
    }

    #[test]
    fn reject_generic_array_local_decl() {
        let src = r#"
public class Bad<T extends Serializable> {
    public static void main(String[] args) {
        T[] arr = new T[5];
    }
}
"#;
        let program = parse_source(src).unwrap();
        let err = type_check(program).unwrap_err();
        assert!(matches!(
            err,
            TypeError::Generics(crate::generics::GenericCheckError::GenericArray)
        ));
    }

    #[test]
    fn reject_generic_method_bound_mismatch() {
        let src = r#"
public class Bounds {
    public static <T extends String> void take() { }
    public static void main(String[] args) {
        take<Integer>();
    }
}
"#;
        let program = parse_source(src).unwrap();
        let err = type_check(program).unwrap_err();
        assert!(matches!(
            err,
            TypeError::Generics(crate::generics::GenericCheckError::Bound { .. })
        ));
    }

    #[test]
    fn reject_raw_generic_type() {
        let src = r#"
public class Box<T extends Serializable> {
    public static void main(String[] args) {
        Box b = new Box();
    }
}
"#;
        let program = parse_source(src).unwrap();
        let err = type_check(program).unwrap_err();
        assert!(matches!(
            err,
            TypeError::Generics(crate::generics::GenericCheckError::RawType { .. })
        ));
    }

    #[test]
    fn reject_host_buffer_copy_to_heap_array() {
        let src = r#"
public class KafkaCopy {
    public static void bad(@ZeroCopy byte[] payload) {
        byte[] copy = payload;
    }
}
"#;
        let program = parse_source(src).expect("parse");
        let err = type_check_with_options(
            program,
            TypeCheckOptions {
                require_main: false,
            },
        )
        .unwrap_err();
        assert!(matches!(err, TypeError::HostBufferCopyForbidden));
    }

    #[test]
    fn reject_host_buffer_return_lifetime_escape() {
        let src = r#"
public class KafkaReturn {
    public static byte[] leak(@ZeroCopy byte[] payload) {
        return payload;
    }
}
"#;
        let program = parse_source(src).expect("parse");
        let err = type_check_with_options(
            program,
            TypeCheckOptions {
                require_main: false,
            },
        )
        .unwrap_err();
        assert!(matches!(
            err,
            TypeError::LifetimeEscapeError { .. }
        ));
    }

    #[test]
    fn reject_host_buffer_static_field_escape() {
        let src = r#"
public class KafkaStatic {
    static byte[] stash;
    public static void hide(@ZeroCopy byte[] payload) {
        stash = payload;
    }
}
"#;
        let program = parse_source(src).expect("parse");
        let err = type_check_with_options(
            program,
            TypeCheckOptions {
                require_main: false,
            },
        )
        .unwrap_err();
        assert!(matches!(
            err,
            TypeError::LifetimeEscapeError { .. }
        ));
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
