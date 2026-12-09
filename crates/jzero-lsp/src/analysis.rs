//! Parse + type-check pipeline shared by LSP features.

use jzero_ast::{Class, Program};
use jzero_parser::parse_source;
use jzero_types::{type_check, type_check_with_options, TypeCheckOptions};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AnalysisError {
    #[error(transparent)]
    Parse(#[from] jzero_parser::ParseError),
    #[error("{0}")]
    TypeCheck(String),
}

pub fn check_source(source: &str) -> Result<(), AnalysisError> {
    let unit = parse_source(source).map_err(AnalysisError::Parse)?;
    if is_library_hint(source) {
        type_check_with_options(
            unit,
            TypeCheckOptions {
                require_main: false,
            },
        )
        .map_err(|e| AnalysisError::TypeCheck(e.to_string()))?;
    } else {
        type_check(unit).map_err(|e| AnalysisError::TypeCheck(e.to_string()))?;
    }
    Ok(())
}

/// Parse without requiring type-check success.
pub fn parse_program(source: &str) -> Result<Program, AnalysisError> {
    parse_source(source).map_err(AnalysisError::Parse)
}

pub fn program_class<'a>(program: &'a Program) -> Option<&'a Class> {
    program.classes.first()
}

/// Heuristic: `IngestScoring`-style host libraries omit `main`.
fn is_library_hint(source: &str) -> bool {
    source.contains("@JZeroService")
        && !source.contains("public static void main")
        && (source.contains("score(") || source.contains("HealthService"))
}