//! JSP migration for the JZero compiler — Phase 4 stub.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;
use walkdir::WalkDir;

pub use jzero_ast as ast;
pub use jzero_parser as parser;
pub use jzero_types as types;

#[derive(Debug, Error)]
pub enum MigratorError {
    #[error("failed to read JSP: {0}")]
    Read(String),
    #[error("HTML/JSP parse error: {0}")]
    Parse(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationReport {
    pub scripts_extracted: usize,
    pub el_expressions: usize,
}

pub fn extract_business_logic(jsp_source: &str) -> MigrationReport {
    let _span = tracing::debug_span!("extract_business_logic", bytes = jsp_source.len()).entered();
    // Phase 4: stream markup with `lol_html::HtmlRewriter` for precise scriptlet boundaries.
    MigrationReport {
        scripts_extracted: jsp_source.matches("<%").count(),
        el_expressions: jsp_source.matches("${").count(),
    }
}

/// Walk a directory tree and produce reports for every `.jsp` file.
pub fn scan_jsp_directory(root: &Path) -> IndexMap<PathBuf, MigrationReport> {
    let mut reports = IndexMap::new();
    for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "jsp") {
            if let Ok(src) = std::fs::read_to_string(path) {
                reports.insert(path.to_path_buf(), extract_business_logic(&src));
            }
        }
    }
    reports
}

/// Serialize a migration report as JSON (for CI and migration dashboards).
pub fn report_to_json(report: &MigrationReport) -> serde_json::Result<String> {
    serde_json::to_string_pretty(report)
}