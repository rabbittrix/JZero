//! JSP migration for the JZero compiler (Phase 4).

mod emit;
mod extract;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub use emit::{emit_java_service, write_extracted_java};
pub use extract::{
    MigrationReport, ScriptletBlock, aggregate, analyze_jsp, merge_static_includes, scan_tree,
};

pub use jzero_ast as ast;
pub use jzero_parser as parser;
pub use jzero_types as types;

#[derive(Debug, Error)]
pub enum MigratorError {
    #[error("failed to read JSP: {0}")]
    Read(String),
    #[error("HTML/JSP parse error: {0}")]
    Parse(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn extract_business_logic(jsp_source: &str) -> MigrationReport {
    extract_business_logic_at(jsp_source, None)
}

pub fn extract_business_logic_at(jsp_source: &str, path: Option<&Path>) -> MigrationReport {
    let _span = tracing::debug_span!("extract_business_logic", bytes = jsp_source.len()).entered();
    analyze_jsp(jsp_source, path)
}

/// Walk a directory tree and produce reports for every `.jsp` / `.jspf` file.
pub fn scan_jsp_directory(root: &Path) -> IndexMap<PathBuf, MigrationReport> {
    scan_tree(root)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeMigrationReport {
    pub aggregate: MigrationReport,
    pub files: IndexMap<PathBuf, MigrationReport>,
}

pub fn scan_jsp_directory_json(root: &Path) -> serde_json::Result<String> {
    let files = scan_jsp_directory(root);
    let aggregate = aggregate(&files);
    serde_json::to_string_pretty(&TreeMigrationReport { aggregate, files })
}

/// Serialize a migration report as JSON (for CI and migration dashboards).
pub fn report_to_json(report: &MigrationReport) -> serde_json::Result<String> {
    serde_json::to_string_pretty(report)
}
