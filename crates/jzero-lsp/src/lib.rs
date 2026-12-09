//! LSP server implementation for the JZero compiler (Phase 6).

mod analysis;
mod backend;
mod diagnostics;
mod features;

pub use analysis::{AnalysisError, check_source, parse_program};
pub use backend::JzeroLanguageServer;
pub use backend::LspError;
pub use diagnostics::diagnostics_for_source;
pub use features::{completion_items, document_symbols, hover_at};

pub use jzero_ast as ast;
pub use jzero_ir as ir;
pub use jzero_lexer as lexer;
pub use jzero_parser as parser;
pub use jzero_types as types;

pub fn server_name() -> &'static str {
    "jzero-lsp"
}
