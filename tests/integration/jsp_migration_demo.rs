use jzero_jsp_migrator::{extract_business_logic_at, scan_jsp_directory};
use std::path::PathBuf;

#[test]
fn jsp_migration_demo_meets_phase4_baseline() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/jsp-migration-demo");
    let welcome = root.join("welcome.jsp");
    let src = std::fs::read_to_string(&welcome).expect("read welcome.jsp");
    let report = extract_business_logic_at(&src, Some(&welcome));

    assert!(
        report.scripts_extracted >= 4,
        "expected multiple scriptlets, got {}",
        report.scripts_extracted
    );
    assert!(
        report.expressions_extracted >= 4,
        "expected expressions, got {}",
        report.expressions_extracted
    );
    assert!(
        report.el_expressions >= 8,
        "expected EL, got {}",
        report.el_expressions
    );
    assert!(
        report.logic_extraction_score >= 0.85,
        "logic score {}",
        report.logic_extraction_score
    );
    assert_eq!(report.suggested_class, "WelcomeExtracted");

    let tree = scan_jsp_directory(&root);
    assert!(tree.len() >= 4, "scan should find jsp + jspf files");
}
