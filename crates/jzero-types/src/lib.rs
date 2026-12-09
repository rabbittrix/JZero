//! Type checking for the JZero compiler Phase 1 Java subset.

mod check;
mod generics;
mod memory;

pub use check::{CheckedProgram, TypeCheckOptions, TypeError, type_check, type_check_with_options};
pub use memory::{EscapeClass, MemoryPlan, MethodMemory, plan_memory, verify_zero_copy_call};

/// Bootstrap IR path: extract the string printed by `main` when it is a single println.
pub fn main_println_literal(program: &jzero_ast::Program) -> Option<String> {
    let main = program.main_method()?;
    if main.body.stmts.len() != 1 {
        return None;
    }
    let jzero_ast::StmtKind::Expr(expr) = &main.body.stmts[0].kind else {
        return None;
    };
    extract_println_string(expr)
}

fn extract_println_string(expr: &jzero_ast::Expr) -> Option<String> {
    let jzero_ast::ExprKind::MethodCall {
        object,
        method,
        args,
        ..
    } = &expr.kind
    else {
        return None;
    };
    if method != "println" || args.len() != 1 {
        return None;
    }
    let jzero_ast::ExprKind::FieldAccess { object: out, field } = &object.as_deref()?.kind else {
        return None;
    };
    if field != "out" {
        return None;
    }
    let jzero_ast::ExprKind::Variable(system) = &out.kind else {
        return None;
    };
    if system != "System" {
        return None;
    }
    let jzero_ast::ExprKind::Literal(jzero_ast::Literal::String(lit)) = &args[0].kind else {
        return None;
    };
    Some(lit.clone())
}

/// Legacy alias used by the bootstrap IR crate.
pub type TypedUnit = CheckedProgram;

#[cfg(test)]
mod tests {
    use super::*;
    use jzero_parser::parse_source;

    #[test]
    fn types_hello_world() {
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
}
