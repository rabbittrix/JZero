//! LSP server implementation for the JZero compiler (Phase 6 stub).

mod backend;

pub use backend::JzeroLanguageServer;
pub use backend::LspError;

pub use jzero_ast as ast;
pub use jzero_ir as ir;
pub use jzero_lexer as lexer;
pub use jzero_parser as parser;
pub use jzero_types as types;

pub fn server_name() -> &'static str {
    "jzero-lsp"
}