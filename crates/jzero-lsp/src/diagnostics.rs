//! Parse/type errors → LSP `Diagnostic` (Phase 6).

use jzero_parser::ParseError;
use tower_lsp::lsp_types::{Diagnostic, DiagnosticSeverity, Position, Range};

/// Analyze source; returns diagnostics (empty if OK).
pub fn diagnostics_for_source(source: &str) -> Vec<Diagnostic> {
    match crate::analysis::check_source(source) {
        Ok(()) => vec![],
        Err(err) => vec![error_to_diagnostic(source, &err)],
    }
}

fn error_to_diagnostic(source: &str, err: &crate::analysis::AnalysisError) -> Diagnostic {
    let (start, end, message) = match err {
        crate::analysis::AnalysisError::Parse(e) => parse_error_range(source, e),
        crate::analysis::AnalysisError::TypeCheck(msg) => {
            (0usize, source.len().max(1), msg.clone())
        }
    };
    Diagnostic {
        range: Range {
            start: offset_to_position(source, start),
            end: offset_to_position(source, end),
        },
        severity: Some(DiagnosticSeverity::ERROR),
        source: Some("jzero".into()),
        message,
        ..Diagnostic::default()
    }
}

fn parse_error_range(source: &str, err: &ParseError) -> (usize, usize, String) {
    let len = source.len().max(1);
    let (start, message) = match err {
        ParseError::Lexer(e) => {
            let pos = match e {
                jzero_lexer::LexerError::UnexpectedChar { position, .. }
                | jzero_lexer::LexerError::UnterminatedString { position }
                | jzero_lexer::LexerError::InvalidNumber { position } => *position,
            };
            (pos, e.to_string())
        }
        ParseError::UnexpectedToken { span, .. } => (span.start, err.to_string()),
        ParseError::Expected { span, .. } => (span.start, err.to_string()),
    };
    let start = start.min(len.saturating_sub(1));
    let end = match err {
        ParseError::UnexpectedToken { span, .. } | ParseError::Expected { span, .. } => {
            span.end.max(start + 1).min(len)
        }
        _ => (start + 1).min(len),
    };
    (start, end, message)
}

/// Byte offset → LSP position (UTF-8 safe lines; character = byte offset on line for ASCII JZero sources).
pub fn offset_to_position(source: &str, offset: usize) -> Position {
    let offset = offset.min(source.len());
    let before = &source[..offset];
    let line = before.bytes().filter(|&b| b == b'\n').count() as u32;
    let line_start = before
        .rfind('\n')
        .map(|i| i + 1)
        .unwrap_or(0);
    let character = (offset - line_start) as u32;
    Position { line, character }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_source_has_no_diagnostics() {
        let src = include_str!("../../../examples/phase1-demo/Phase1Demo.java");
        assert!(diagnostics_for_source(src).is_empty());
    }

    #[test]
    fn broken_source_has_error_diagnostic() {
        let d = diagnostics_for_source("public class {");
        assert!(!d.is_empty());
        assert_eq!(d[0].severity, Some(DiagnosticSeverity::ERROR));
    }
}