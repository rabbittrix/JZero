//! Phase C.2 — Kafka/host payload View IR, slice bounds proofs, CLIF without per-byte traps.

use jzero_codegen::{CodegenOptions, compile_ir_views_clif_text, count_kafka_body_traps};
use jzero_ir::{Inst, lower_kafka_kernel};
use jzero_optimizer::OptPipeline;
use jzero_parser::parse_source;
use jzero_types::{TypeCheckOptions, TypeError, type_check_with_options};
use std::path::Path;

const KAFKA_PROCESSOR: &str = r#"
public class KafkaProcessor {
    public static int extractOrderId(@ZeroCopy byte[] payload, int offset) {
        int b0 = payload[offset] & 0xFF;
        int b1 = payload[offset+1] & 0xFF;
        int b2 = payload[offset+2] & 0xFF;
        int b3 = payload[offset+3] & 0xFF;
        return (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
    }
}
"#;

const COPY_REJECT: &str = r#"
public class KafkaProcessor {
    public static void copyBad(@ZeroCopy byte[] payload) {
        byte[] copy = payload;
    }
}
"#;

#[test]
fn host_buffer_copy_rejected_by_type_checker() {
    let program = parse_source(COPY_REJECT).expect("parse");
    let err = type_check_with_options(
        program,
        TypeCheckOptions {
            require_main: false,
        },
    )
    .unwrap_err();
    assert!(matches!(err, TypeError::HostBufferCopyForbidden));
}

#[test]
fn zero_copy_kafka_host_view_bounds_and_clif() {
    let program = parse_source(KAFKA_PROCESSOR).expect("parse");
    let checked = type_check_with_options(
        program,
        TypeCheckOptions {
            require_main: false,
        },
    )
    .expect("type-check");

    let ir = lower_kafka_kernel(&checked).expect("lower kafka IR");
    assert!(
        ir.functions[0]
            .view_metadata
            .iter()
            .any(|m| m.lifetime_scope == "network_callback"),
        "Kafka view metadata must bind to network callback scope"
    );

    let pre_opt_loads = ir.functions[0]
        .blocks
        .iter()
        .find(|b| b.name == "body")
        .into_iter()
        .flat_map(|b| &b.insts)
        .filter(|i| {
            matches!(
                i,
                Inst::ViewLoad {
                    unchecked: false,
                    ..
                }
            )
        })
        .count();
    assert_eq!(pre_opt_loads, 4, "expected four checked ViewLoad ops");

    let optimized = OptPipeline::phase_c1().run(ir);
    let unchecked = optimized.functions[0]
        .blocks
        .iter()
        .find(|b| b.name == "body")
        .into_iter()
        .flat_map(|b| &b.insts)
        .filter(|i| matches!(i, Inst::UncheckedViewLoad { .. }))
        .count();
    assert_eq!(
        unchecked, 4,
        "optimizer must emit UncheckedViewLoad for b0..b3"
    );

    let clif =
        compile_ir_views_clif_text(&optimized, &CodegenOptions::default()).expect("codegen clif");
    assert_eq!(
        count_kafka_body_traps(&clif),
        0,
        "body must not emit bounds-check traps between payload loads:\n{clif}"
    );

    let header = "This CLIF dump proves that JZero eliminates bounds checks for network payloads, \
achieving true Zero-Copy processing without GC overhead.\n\n```\n";
    let footer = "\n```\n";
    let doc = format!("{header}{clif}{footer}");
    let proof_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/PROOF_OF_ZERO_COPY.md");
    std::fs::write(&proof_path, doc).expect("write PROOF_OF_ZERO_COPY.md");
}
