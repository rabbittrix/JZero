use jzero_lsp::{completion_items, diagnostics_for_source, document_symbols, hover_at};

#[test]
fn phase6_lsp_diagnostics_phase1_demo() {
    let src = include_str!("../../examples/phase1-demo/Phase1Demo.java");
    assert!(diagnostics_for_source(src).is_empty());
}

#[test]
fn phase6_lsp_document_symbols() {
    let src = include_str!("../../examples/phase1-demo/Phase1Demo.java");
    let symbols = document_symbols(src);
    assert_eq!(symbols.len(), 1);
    assert!(symbols[0].name.ends_with("Demo"));
    assert!(symbols[0].children.as_ref().is_some_and(|c| !c.is_empty()));
}

#[test]
fn phase6_lsp_completion_and_hover() {
    let src = "@JZeroService\npublic class X {}";
    let line = "@";
    let items = completion_items(line, line.len());
    assert!(items.iter().any(|i| i.label == "JZeroService"));
    let hover = hover_at(src, 2).expect("hover on annotation");
    assert!(hover.value.contains("JZero"));
}
