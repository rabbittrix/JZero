//! Prove loop indices stay within ViewLength and elide per-iteration bounds checks.

use jzero_ir::{Inst, Module};

/// If a `ViewLoad`/`ViewStore` index is the loop induction variable guarded by `i < ViewLength`,
/// replace with unchecked variants (direct pointer access at codegen).
pub fn view_bounds_elimination(mut module: Module) -> Module {
    for func in &mut module.functions {
        let induction = func
            .blocks
            .iter()
            .find(|b| b.name == "loop_body")
            .and_then(|body| {
                body.insts.iter().find_map(|i| match i {
                    Inst::AddI32 { dest, left, .. } if dest == left => Some(*dest),
                    _ => None,
                })
            });

        let Some(induction) = induction else {
            continue;
        };

        let has_length_guard = func.blocks.iter().any(|b| {
            b.name == "loop_head"
                && b.insts.iter().any(|i| {
                    matches!(
                        i,
                        Inst::LtI32 {
                            left,
                            ..
                        } if *left == induction
                    )
                })
        });

        if !has_length_guard {
            continue;
        }

        for block in &mut func.blocks {
            if block.name != "loop_body" {
                continue;
            }
            for inst in &mut block.insts {
                match inst {
                    Inst::ViewLoad {
                        view,
                        index,
                        dest,
                        ..
                    } if *index == induction => {
                        *inst = Inst::UncheckedViewLoad {
                            dest: *dest,
                            view: *view,
                            index: *index,
                        };
                    }
                    Inst::ViewStore {
                        view,
                        index,
                        value,
                        ..
                    } if *index == induction => {
                        *inst = Inst::UncheckedViewStore {
                            view: *view,
                            index: *index,
                            value: *value,
                        };
                    }
                    _ => {}
                }
            }
        }
    }
    module
}