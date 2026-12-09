//! Hover, completion, and document symbols (Phase 6).

use crate::analysis::{parse_program, program_class};
use crate::diagnostics::offset_to_position;
use jzero_ast::Program;
use tower_lsp::lsp_types::{
    CompletionItem, CompletionItemKind, DocumentSymbol, InsertTextFormat, MarkedString,
    MarkupContent, MarkupKind, SymbolKind,
};

pub fn document_symbols(source: &str) -> Vec<DocumentSymbol> {
    let Ok(program) = parse_program(source) else {
        return vec![];
    };
    let Some(class) = program_class(&program) else {
        return vec![];
    };
    let mut children: Vec<DocumentSymbol> = class
        .methods
        .iter()
        .map(|m| DocumentSymbol {
            name: m.name.clone(),
            detail: Some(method_detail(m)),
            kind: SymbolKind::FUNCTION,
            range: ast_span_range(source, m.span.start, m.span.end),
            selection_range: ast_span_range(source, m.span.start, m.span.end),
            children: None,
            tags: None,
            #[allow(deprecated)]
            deprecated: None,
        })
        .collect();
    children.sort_by(|a, b| a.name.cmp(&b.name));
    vec![DocumentSymbol {
        name: class.name.clone(),
        detail: Some("JZero @JZeroService class".into()),
        kind: SymbolKind::CLASS,
        range: ast_span_range(source, class.span.start, class.span.end),
        selection_range: ast_span_range(source, class.span.start, class.span.end),
        children: if children.is_empty() {
            None
        } else {
            Some(children)
        },
        tags: None,
        #[allow(deprecated)]
        deprecated: None,
    }]
}

fn method_detail(m: &jzero_ast::Function) -> String {
    let params: Vec<String> = m
        .params
        .iter()
        .map(|p| format!("{}", type_ann_string(&p.type_ann)))
        .collect();
    format!(
        "{} {}({})",
        if m.is_static { "static" } else { "" },
        type_ann_string(&m.return_type),
        params.join(", ")
    )
}

fn type_ann_string(ty: &jzero_ast::Type) -> String {
    use jzero_ast::{PrimitiveType, Type};
    match ty {
        Type::Primitive(p) => match p {
            PrimitiveType::Int => "int",
            PrimitiveType::Long => "long",
            PrimitiveType::Void => "void",
            PrimitiveType::Boolean => "boolean",
            PrimitiveType::Byte => "byte",
            PrimitiveType::Short => "short",
            PrimitiveType::Char => "char",
            PrimitiveType::Float => "float",
            PrimitiveType::Double => "double",
        }
        .to_string(),
        Type::Array(inner) => format!("{}[]", type_ann_string(inner)),
        Type::Void => "void".into(),
        Type::String => "String".into(),
        Type::Class(name) => name.clone(),
        _ => "<?>".into(),
    }
}

fn ast_span_range(source: &str, start: usize, end: usize) -> tower_lsp::lsp_types::Range {
    tower_lsp::lsp_types::Range {
        start: offset_to_position(source, start),
        end: offset_to_position(source, end.max(start + 1)),
    }
}

pub fn hover_at(source: &str, offset: usize) -> Option<MarkupContent> {
    let word = word_at(source, offset)?;
    let body = match word.as_str() {
        "JZeroService" => "@JZeroService — marks a compilable JZero AOT service class.",
        "ZeroCopy" => "@ZeroCopy — on `int[]` parameters: pass array header pointer through the ABI.",
        "ArenaScope" => "@ArenaScope — bump-allocate arrays in a 4 KiB stack slab for the call.",
        "JZeroBuffers" => "Stub: `addressOfElements(int[])` / `bindFromAddress(long, int)` for wire payloads.",
        "JZeroSimd" => "Stub: `vectorSum(int[])` — SIMD-accelerated reduction (Phase 3).",
        "int" | "void" | "public" | "static" | "class" | "return" | "if" | "else" | "while"
        | "for" | "break" | "continue" => return Some(markup(&format!("JZero keyword `{word}`"))),
        name if is_ident(name) => hover_identifier(source, name)?,
        _ => return None,
    };
    Some(markup(body))
}

fn hover_identifier(source: &str, name: &str) -> Option<&'static str> {
    let program = parse_program(source).ok()?;
    let class = program_class(&program)?;
    if class.name == name {
        return Some("JZero service class (single-class programs).");
    }
    if class.methods.iter().any(|m| m.name == name) {
        return Some("Method in the current JZero class.");
    }
    None
}

fn markup(value: &str) -> MarkupContent {
    MarkupContent {
        kind: MarkupKind::Markdown,
        value: value.to_string(),
    }
}

fn word_at(source: &str, offset: usize) -> Option<String> {
    let offset = offset.min(source.len());
    if offset == source.len() && offset > 0 {
        return word_at(source, offset - 1);
    }
    let bytes = source.as_bytes();
    let mut start = offset;
    while start > 0 && is_word_byte(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = offset;
    while end < bytes.len() && is_word_byte(bytes[end]) {
        end += 1;
    }
    if start == end {
        return None;
    }
    Some(source[start..end].to_string())
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'@'
}

fn is_ident(s: &str) -> bool {
    s.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
}

pub fn completion_items(line: &str, character: usize) -> Vec<CompletionItem> {
    let prefix = line[..character.min(line.len())].trim_start();
    let mut items = Vec::new();

    if prefix.ends_with('@') || prefix.contains("@") && !prefix.contains(' ') {
        for (label, detail) in [
            ("JZeroService", "AOT service entry"),
            ("ZeroCopy", "zero-copy int[] param"),
            ("ArenaScope", "arena bump allocation"),
        ] {
            items.push(CompletionItem {
                label: label.into(),
                kind: Some(CompletionItemKind::PROPERTY),
                detail: Some(detail.into()),
                insert_text: Some(format!("{label} ")),
                ..CompletionItem::default()
            });
        }
        return items;
    }

    const KEYWORDS: &[(&str, &str)] = &[
        ("public", "class visibility"),
        ("class", "type definition"),
        ("static", "static member"),
        ("void", "return type"),
        ("int", "primitive"),
        ("return", "return statement"),
        ("if", "conditional"),
        ("else", "conditional branch"),
        ("while", "loop"),
        ("for", "loop"),
        ("break", "exit loop"),
        ("continue", "next iteration"),
        ("new", "array allocation"),
    ];
    let word = current_word_prefix(prefix);
    for (kw, detail) in KEYWORDS {
        if word.is_empty() || kw.starts_with(word) {
            items.push(CompletionItem {
                label: (*kw).into(),
                kind: Some(CompletionItemKind::KEYWORD),
                detail: Some((*detail).into()),
                ..CompletionItem::default()
            });
        }
    }

    if word.is_empty() || "main".starts_with(word) {
        items.push(CompletionItem {
            label: "main".into(),
            kind: Some(CompletionItemKind::SNIPPET),
            detail: Some("JZero entrypoint".into()),
            insert_text: Some(
                "public static void main(String[] args) {\n\t$0\n}".into(),
            ),
            insert_text_format: Some(InsertTextFormat::SNIPPET),
            ..CompletionItem::default()
        });
    }

    items
}

fn current_word_prefix(line: &str) -> &str {
    line.rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()
        .unwrap_or("")
}

/// Legacy hover helper for tests.
pub fn hover_marked(source: &str, offset: usize) -> Option<MarkedString> {
    hover_at(source, offset).map(|m| MarkedString::String(m.value))
}

#[allow(unused)]
fn _program_symbols(_: &Program) -> Vec<DocumentSymbol> {
    vec![]
}