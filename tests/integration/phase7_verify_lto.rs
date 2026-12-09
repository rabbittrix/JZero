use jzero_codegen::{clang_link_extra_args, LinkOptions, LtoMode};
use jzero_parser::parse_source;
use jzero_types::type_check;
use jzero_verify::{verify_checked_program, DischargeKind};
use std::path::Path;

#[test]
fn phase7_verification_report_phase1() {
    let src = include_str!("../../examples/phase1-demo/Phase1Demo.java");
    let program = parse_source(src).expect("parse");
    let checked = type_check(program).expect("types");
    let report = verify_checked_program(&checked);
    assert!(report.discharged.len() >= 5);
    assert!(
        report
            .obligations
            .iter()
            .any(|o| o.discharge == DischargeKind::ExternalProver)
    );
}

#[test]
fn phase7_lto_clang_args() {
    let opts = LinkOptions {
        lto: LtoMode::Thin,
        pgo: Default::default(),
    };
    let args = clang_link_extra_args(&opts, Path::new("out.exe"));
    assert!(args.iter().any(|a| a.contains("flto")));
}