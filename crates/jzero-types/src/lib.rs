//! Type checking for the JZero compiler Phase 1 Java subset.

use jzero_ast::*;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TypeError {
    #[error("program must define public static void main(String[] args)")]
    MissingMain,
    #[error("main body must contain exactly one statement in Phase 1")]
    UnsupportedMainBody,
    #[error("only System.out.println with one string literal is supported")]
    UnsupportedPrintln,
}

pub struct TypedUnit {
    pub program: Program,
    pub println_message: String,
}

pub fn type_check(program: Program) -> Result<TypedUnit, TypeError> {
    let main = program.main_method().ok_or(TypeError::MissingMain)?;
    if main.body.stmts.len() != 1 {
        return Err(TypeError::UnsupportedMainBody);
    }
    let StmtKind::Expr(expr) = &main.body.stmts[0].kind else {
        return Err(TypeError::UnsupportedMainBody);
    };
    let msg = extract_println_string(expr).ok_or(TypeError::UnsupportedPrintln)?;
    Ok(TypedUnit {
        program,
        println_message: msg,
    })
}

fn extract_println_string(expr: &Expr) -> Option<String> {
    let ExprKind::MethodCall {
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
    let ExprKind::FieldAccess { object: out, field } = &object.as_deref()?.kind else {
        return None;
    };
    if field != "out" {
        return None;
    }
    let ExprKind::Variable(system) = &out.kind else {
        return None;
    };
    if system != "System" {
        return None;
    }
    let ExprKind::Literal(Literal::String(lit)) = &args[0].kind else {
        return None;
    };
    Some(lit.clone())
}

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
        let typed = type_check(program).unwrap();
        assert_eq!(typed.println_message, "Hello, JZero compiler!");
    }
}