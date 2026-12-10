//! Phase B.1 generic admission (CONTRACT.md § Generics and Parametric Polymorphism).

use jzero_ast::*;
use std::collections::HashMap;
use thiserror::Error;

/// Cited in diagnostics when a type parameter is not concrete.
pub const CONTRACT_GENERICS_SECTION: &str = "CONTRACT.md § Generics and Parametric Polymorphism";

/// Admitted bound / marker types for `extends` clauses in Phase B.1.
pub const ADMITTED_BOUND_NAMES: &[&str] = &["Serializable", "Comparable"];

/// Whether `ty` has a statically known layout (no type parameters or wildcards).
pub fn is_admitted_concrete(ty: &Type) -> bool {
    match ty {
        Type::Primitive(_) | Type::String | Type::Void => true,
        Type::Array(inner) => is_admitted_concrete(inner),
        Type::Class(name) => is_admitted_class_name(name),
        Type::Parameterized { base, args } => {
            matches!(base.as_ref(), Type::Class(_))
                && !args.is_empty()
                && args.iter().all(is_admitted_concrete)
        }
        Type::Generic { .. } | Type::Wildcard { .. } => false,
        Type::Option(inner) => is_admitted_concrete(inner),
        Type::Result(ok, err) => is_admitted_concrete(ok) && is_admitted_concrete(err),
    }
}

fn is_admitted_class_name(name: &str) -> bool {
    !name.is_empty()
        && (ADMITTED_BOUND_NAMES.contains(&name)
            || name == "String"
            || name.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
}

/// True when array creation or storage would require a generic component type.
pub fn is_generic_array_element(ty: &Type) -> bool {
    match ty {
        Type::Generic { .. } => true,
        Type::Wildcard { .. } => true,
        Type::Array(inner) => is_generic_array_element(inner),
        Type::Parameterized { args, .. } => args.iter().any(|a| !is_admitted_concrete(a)),
        _ => false,
    }
}

pub struct GenericClassDecl {
    pub type_params: Vec<TypeParam>,
}

impl GenericClassDecl {
    pub fn arity(&self) -> usize {
        self.type_params.len()
    }
}

/// Map a parsed type into generic scope (`T` → `Type::Generic`).
pub fn resolve_in_scope(ty: &Type, scope: &HashMap<String, TypeParam>) -> Type {
    match ty {
        Type::Class(name) if scope.contains_key(name) => {
            let bounds = scope
                .get(name)
                .map(|p| p.bounds.clone())
                .unwrap_or_default();
            Type::Generic {
                name: name.clone(),
                bounds,
            }
        }
        Type::Array(inner) => Type::Array(Box::new(resolve_in_scope(inner, scope))),
        Type::Parameterized { base, args } => Type::Parameterized {
            base: Box::new(resolve_in_scope(base, scope)),
            args: args.iter().map(|a| resolve_in_scope(a, scope)).collect(),
        },
        other => other.clone(),
    }
}

pub fn class_type_is_raw(name: &str, ty: &Type, decl: &GenericClassDecl) -> bool {
    if decl.arity() == 0 {
        return false;
    }
    match ty {
        Type::Class(n) if n == name => true,
        Type::Parameterized { base, args } => {
            if let Type::Class(n) = base.as_ref() {
                n == name && args.is_empty()
            } else {
                false
            }
        }
        _ => false,
    }
}

pub fn satisfies_bound(actual: &Type, bound: &Type) -> bool {
    if is_admitted_concrete(actual) {
        match bound {
            Type::Class(b) if *b == "Serializable" => admitted_serializable(actual),
            Type::Parameterized {
                base,
                args: bound_args,
            } if matches!(base.as_ref(), Type::Class(b) if b == "Comparable") => {
                comparable_with(actual, bound_args.first())
            }
            Type::Class(_) => types_same_erasure(actual, bound),
            _ => types_same_erasure(actual, bound),
        }
    } else {
        false
    }
}

fn admitted_serializable(ty: &Type) -> bool {
    is_admitted_concrete(ty)
}

fn comparable_with(actual: &Type, bound_param: Option<&Type>) -> bool {
    let Some(Type::Generic { name, .. }) = bound_param else {
        return is_admitted_concrete(actual);
    };
    match actual {
        Type::Class(n) if n == name => true,
        Type::Parameterized { base, args } => {
            if let Type::Class(n) = base.as_ref() {
                n == name
                    && args.len() == 1
                    && types_same_erasure(
                        &args[0],
                        &Type::Generic {
                            name: name.clone(),
                            bounds: vec![],
                        },
                    )
            } else {
                false
            }
        }
        Type::Primitive(PrimitiveType::Int) | Type::String => true,
        _ => false,
    }
}

fn types_same_erasure(a: &Type, b: &Type) -> bool {
    a == b
}

pub fn validate_instantiation(
    decl: &GenericClassDecl,
    args: &[Type],
) -> Result<(), GenericCheckError> {
    if decl.arity() != args.len() {
        return Err(GenericCheckError::Arity {
            name: "class".to_string(),
            expected: decl.arity(),
            found: args.len(),
        });
    }
    for (param, actual) in decl.type_params.iter().zip(args.iter()) {
        if !is_admitted_concrete(actual) {
            return Err(GenericCheckError::NotConcrete {
                param: param.name.clone(),
            });
        }
        for bound in &param.bounds {
            if !satisfies_bound(actual, bound) {
                return Err(GenericCheckError::Bound {
                    param: param.name.clone(),
                    bound: bound.to_string(),
                    found: actual.to_string(),
                });
            }
        }
    }
    Ok(())
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum GenericCheckError {
    #[error("generic {name} expects {expected} type argument(s), found {found}")]
    Arity {
        name: String,
        expected: usize,
        found: usize,
    },
    #[error(
        "Generic type parameter '{param}' cannot be resolved to an admitted concrete layout. See {CONTRACT_GENERICS_SECTION}."
    )]
    NotConcrete { param: String },
    #[error("type argument for `{param}` must satisfy `{bound}`, found `{found}`")]
    Bound {
        param: String,
        bound: String,
        found: String,
    },
    #[error(
        "raw type '{name}' violates the JZero Execution Contract; use fully parameterized generic types (see {CONTRACT_GENERICS_SECTION})"
    )]
    RawType { name: String },
    #[error("generic arrays (`new T[]`) are not admitted (see {CONTRACT_GENERICS_SECTION})")]
    GenericArray,
    #[error(
        "wildcard types cannot be used where a concrete layout is required (see {CONTRACT_GENERICS_SECTION})"
    )]
    WildcardLayout,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admitted_concrete_primitives() {
        assert!(is_admitted_concrete(&Type::Primitive(PrimitiveType::Int)));
        assert!(is_admitted_concrete(&Type::String));
        assert!(!is_admitted_concrete(&Type::Generic {
            name: "T".into(),
            bounds: vec![],
        }));
    }

    #[test]
    fn generic_array_detection() {
        assert!(is_generic_array_element(&Type::Generic {
            name: "T".into(),
            bounds: vec![],
        }));
        assert!(!is_generic_array_element(&Type::Primitive(
            PrimitiveType::Int
        )));
    }
}
