//! JSP scanning: scriptlets, EL, includes, and extraction metrics (Phase 4).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationReport {
    pub scripts_extracted: usize,
    pub el_expressions: usize,
    pub expressions_extracted: usize,
    pub directives: usize,
    pub static_includes: usize,
    pub dynamic_includes: usize,
    pub fragment_files: usize,
    pub java_lines_extracted: usize,
    pub logic_extraction_score: f64,
    pub suggested_class: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scriptlets: Vec<ScriptletBlock>,
}

impl Default for MigrationReport {
    fn default() -> Self {
        Self {
            scripts_extracted: 0,
            el_expressions: 0,
            expressions_extracted: 0,
            directives: 0,
            static_includes: 0,
            dynamic_includes: 0,
            fragment_files: 0,
            java_lines_extracted: 0,
            logic_extraction_score: 0.0,
            suggested_class: String::new(),
            scriptlets: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JspTokenKind {
    Directive,
    Expression,
    Scriptlet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptletBlock {
    pub kind: String,
    pub line: usize,
    pub java: String,
}

/// Analyze JSP/JSPF source (optionally resolving `<%@ include file="..." %>` relative to `base_path`).
pub fn analyze_jsp(source: &str, base_path: Option<&Path>) -> MigrationReport {
    let merged = if let Some(base) = base_path {
        merge_static_includes(base, source)
    } else {
        source.to_string()
    };

    let blocks = tokenize_jsp(&merged);
    let mut report = MigrationReport::default();
    report.directives = blocks
        .iter()
        .filter(|b| b.kind == "directive")
        .count();
    report.expressions_extracted = blocks
        .iter()
        .filter(|b| b.kind == "expression")
        .count();
    report.scripts_extracted = blocks
        .iter()
        .filter(|b| b.kind == "scriptlet")
        .count();
    report.el_expressions = count_el(&merged);
    report.static_includes = count_substr(&merged, "<%@ include");
    report.dynamic_includes = count_substr(&merged, "<jsp:include");
    report.java_lines_extracted = blocks
        .iter()
        .filter(|b| b.kind == "scriptlet" || b.kind == "expression")
        .map(|b| b.java.lines().filter(|l| !l.trim().is_empty()).count())
        .sum();
    report.scriptlets = blocks;
    report.logic_extraction_score = logic_score(&merged, &report);
    report.suggested_class = base_path
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .map(|stem| format!("{}Extracted", to_pascal_case(stem)))
        .unwrap_or_else(|| "PageExtracted".to_string());
    report
}

pub fn merge_static_includes(base: &Path, source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    while let Some(idx) = rest.find("<%@ include") {
        out.push_str(&rest[..idx]);
        let tail = &rest[idx..];
        let Some(end) = tail.find("%>") else {
            out.push_str(tail);
            break;
        };
        let directive = &tail[..=end];
        out.push_str(directive);
        if let Some(file) = parse_include_file(directive) {
            let inc_path = base.parent().unwrap_or(Path::new(".")).join(file);
            if let Ok(inc_src) = std::fs::read_to_string(&inc_path) {
                out.push('\n');
                out.push_str(&merge_static_includes(&inc_path, &inc_src));
            }
        }
        rest = &tail[end + 2..];
    }
    out.push_str(rest);
    out
}

fn parse_include_file(directive: &str) -> Option<String> {
    let key = "file=\"";
    let start = directive.find(key)? + key.len();
    let end = directive[start..].find('"')? + start;
    Some(directive[start..end].replace('\\', "/"))
}

fn tokenize_jsp(source: &str) -> Vec<ScriptletBlock> {
    let mut blocks = Vec::new();
    let mut rest = source;
    let mut base = 0usize;
    while let Some(idx) = rest.find('<') {
        let line = line_number_at(source, base + idx);
        let tail = &rest[idx..];
        if tail.starts_with("<%--") {
            let skip = tail.find("--%>").map(|o| o + 4).unwrap_or(tail.len());
            base += idx + skip;
            rest = &rest[idx + skip..];
            continue;
        }
        let (kind, open_len) = if tail.starts_with("<%@") {
            (JspTokenKind::Directive, 3)
        } else if tail.starts_with("<%=") {
            (JspTokenKind::Expression, 3)
        } else if tail.starts_with("<%") {
            (JspTokenKind::Scriptlet, 2)
        } else {
            base += idx + 1;
            rest = &rest[idx + 1..];
            continue;
        };
        let close_rel = tail.find("%>");
        let Some(close_rel) = close_rel else {
            break;
        };
        let body_start = open_len;
        let java = tail[body_start..close_rel].trim().to_string();
        let kind_str = match kind {
            JspTokenKind::Directive => "directive",
            JspTokenKind::Expression => "expression",
            JspTokenKind::Scriptlet => "scriptlet",
        };
        if matches!(kind, JspTokenKind::Scriptlet | JspTokenKind::Expression)
            || kind == JspTokenKind::Directive
        {
            blocks.push(ScriptletBlock {
                kind: kind_str.to_string(),
                line,
                java,
            });
        }
        let advance = close_rel + 2;
        base += idx + advance;
        rest = &rest[idx + advance..];
    }
    blocks
}

fn line_number_at(source: &str, offset: usize) -> usize {
    source[..offset.min(source.len())]
        .chars()
        .filter(|c| *c == '\n')
        .count()
        + 1
}

fn count_el(source: &str) -> usize {
    let mut n = 0;
    let mut rest = source;
    while let Some(i) = rest.find("${") {
        n += 1;
        rest = &rest[i + 2..];
    }
    let mut rest = source;
    while let Some(i) = rest.find("#{") {
        n += 1;
        rest = &rest[i + 2..];
    }
    n
}

fn count_substr(hay: &str, needle: &str) -> usize {
    hay.match_indices(needle).count()
}

/// Fraction of imperative JSP constructs captured as extractable Java (Phase 4 success signal).
fn logic_score(_source: &str, report: &MigrationReport) -> f64 {
    let imperative_lines = report.java_lines_extracted as f64;
    if imperative_lines == 0.0 {
        return 1.0;
    }
    let markup_weight = 0.5
        * (count_substr(_source, "<c:forEach")
            + count_substr(_source, "<c:if")
            + count_substr(_source, "<c:choose")
            + count_substr(_source, "<jsp:useBean")) as f64;
    let denom = imperative_lines + markup_weight.max(1.0);
    (imperative_lines / denom).min(1.0)
}

fn to_pascal_case(s: &str) -> String {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
            }
        })
        .collect()
}

/// Scan `.jsp` and `.jspf` under `root`.
pub fn scan_tree(root: &Path) -> indexmap::IndexMap<PathBuf, MigrationReport> {
    let mut reports = indexmap::IndexMap::new();
    for entry in walkdir::WalkDir::new(root).into_iter().filter_map(Result::ok) {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str());
        if !matches!(ext, Some("jsp") | Some("jspf")) {
            continue;
        }
        if let Ok(src) = std::fs::read_to_string(path) {
            reports.insert(path.to_path_buf(), analyze_jsp(&src, Some(path)));
        }
    }
    reports
}

pub fn aggregate(reports: &indexmap::IndexMap<PathBuf, MigrationReport>) -> MigrationReport {
    let mut sum = MigrationReport::default();
    for r in reports.values() {
        sum.scripts_extracted += r.scripts_extracted;
        sum.el_expressions += r.el_expressions;
        sum.expressions_extracted += r.expressions_extracted;
        sum.directives += r.directives;
        sum.static_includes += r.static_includes;
        sum.dynamic_includes += r.dynamic_includes;
        sum.java_lines_extracted += r.java_lines_extracted;
        sum.fragment_files += 1;
    }
    if !reports.is_empty() {
        sum.logic_extraction_score = reports
            .values()
            .map(|r| r.logic_extraction_score)
            .sum::<f64>()
            / reports.len() as f64;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_comments_and_counts_scriptlets() {
        let src = r#"<%-- hide --%><% int x = 1; %><%= x %><%@ page import="java.util.*" %>"#;
        let r = analyze_jsp(src, None);
        assert_eq!(r.scripts_extracted, 1);
        assert_eq!(r.expressions_extracted, 1);
        assert_eq!(r.directives, 1);
    }
}