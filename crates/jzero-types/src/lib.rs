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
    pub unit: CompilationUnit,
    pub println_message: String,
}

pub fn type_check(unit: CompilationUnit) -> Result<TypedUnit, TypeError> {
    let main = unit.main_method().ok_or(TypeError::MissingMain)?;
    if main.body.statements.len() != 1 {
        return Err(TypeError::UnsupportedMainBody);
    }
    let Stmt::Expr(stmt) = &main.body.statements[0];
    let msg = extract_println_string(&stmt.expr).ok_or(TypeError::UnsupportedPrintln)?;
    Ok(TypedUnit {
        unit,
        println_message: msg,
    })
}

fn extract_println_string(expr: &Expr) -> Option<String> {
    let Expr::MethodCall(call) = expr else {
        return None;
    };
    if call.name != "println" || call.args.len() != 1 {
        return None;
    }
    let Expr::FieldAccess(out) = call.receiver.as_deref()? else {
        return None;
    };
    if out.name != "out" {
        return None;
    }
    let Expr::Name(system) = out.receiver.as_ref() else {
        return None;
    };
    if system.name != "System" {
        return None;
    }
    let Expr::StringLit(lit) = &call.args[0] else {
        return None;
    };
    Some(lit.value.clone())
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
        let unit = parse_source(src).unwrap();
        let typed = type_check(unit).unwrap();
        assert_eq!(typed.println_message, "Hello, JZero compiler!");
    }
}