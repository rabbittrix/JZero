//! Ensure the Phase C.2 compiler still emits notrap bodies for the Kafka kernel.

use jzero_codegen::{CodegenOptions, compile_ir_views_clif_text, count_kafka_body_traps};
use jzero_ir::lower_kafka_kernel;
use jzero_optimizer::OptPipeline;
use jzero_parser::parse_source;
use jzero_types::{TypeCheckOptions, type_check_with_options};

const KAFKA: &str = r#"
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

#[test]
fn kafka_kernel_clif_has_no_body_traps() {
    let program = parse_source(KAFKA).expect("parse");
    let checked = type_check_with_options(
        program,
        TypeCheckOptions {
            require_main: false,
        },
    )
    .expect("typecheck");
    let ir = lower_kafka_kernel(&checked).expect("lower");
    let opt = OptPipeline::phase_c1().run(ir);
    let clif = compile_ir_views_clif_text(&opt, &CodegenOptions::default()).expect("clif");
    assert_eq!(
        count_kafka_body_traps(&clif),
        0,
        "expected notrap body:\n{clif}"
    );
}
