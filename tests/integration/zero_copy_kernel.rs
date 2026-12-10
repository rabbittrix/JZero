//! Phase C.1 — Hello Zero-Copy: View IR, bounds elimination, tight Cranelift loop.

use jzero_codegen::{CodegenOptions, compile_ir_views_clif_text, count_loop_body_brif};
use jzero_ir::{Inst, lower_zero_copy, module_uses_views};
use jzero_optimizer::OptPipeline;
use jzero_parser::parse_source;
use jzero_types::{TypeCheckOptions, type_check_with_options};

const SCALE_KERNEL: &str = r#"
public class ScaleKernel {
    public static void scale(@ZeroCopy int[] buffer, int factor) {
        for (int i = 0; i < buffer.length; i = i + 1) {
            buffer[i] = buffer[i] * factor;
        }
    }
}
"#;

#[test]
fn zero_copy_kernel_view_ir_and_bounds_elimination() {
    let program = parse_source(SCALE_KERNEL).expect("parse");
    let checked = type_check_with_options(
        program,
        TypeCheckOptions {
            require_main: false,
        },
    )
    .expect("type-check");

    let ir = lower_zero_copy(&checked).expect("lower to view IR");
    assert!(
        module_uses_views(&ir),
        "IR must use ViewLoad/ViewStore, not array copies"
    );
    assert!(
        ir.functions[0]
            .blocks
            .iter()
            .flat_map(|b| &b.insts)
            .any(|i| matches!(
                i,
                Inst::ViewLoad {
                    unchecked: false,
                    ..
                }
            )),
        "pre-opt loads must be checked"
    );

    let optimized = OptPipeline::phase_c1().run(ir);
    assert!(
        optimized.functions[0]
            .blocks
            .iter()
            .find(|b| b.name == "loop_body")
            .into_iter()
            .flat_map(|b| &b.insts)
            .any(|i| matches!(i, Inst::UncheckedViewLoad { .. })),
        "optimizer must eliminate loop bounds checks"
    );

    let clif =
        compile_ir_views_clif_text(&optimized, &CodegenOptions::default()).expect("codegen clif");
    let brif_total = clif.matches("brif").count();
    assert_eq!(
        brif_total, 1,
        "optimized kernel should have one loop-exit brif only (no per-iter bounds brif); got {brif_total}:\n{clif}"
    );
    assert_eq!(
        count_loop_body_brif(&clif),
        0,
        "named block heuristic should find no bounds brif in body"
    );
}
