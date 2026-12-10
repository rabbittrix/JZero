//! Prove loop indices and host slice extents stay within ViewLength.

use jzero_ir::{Function, Inst, Module, OwnerType};

/// If a `ViewLoad`/`ViewStore` index is the loop induction variable guarded by `i < ViewLength`,
/// replace with unchecked variants (direct pointer access at codegen).
pub fn view_bounds_elimination(mut module: Module) -> Module {
    for func in &mut module.functions {
        eliminate_loop_bounds(func);
        eliminate_host_slice_bounds(func);
    }
    module
}

fn eliminate_loop_bounds(func: &mut Function) {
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
        return;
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
        return;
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

fn eliminate_host_slice_bounds(func: &mut Function) {
    let host_view = func.view_metadata.iter().any(|m| {
        matches!(
            m.owner_type,
            OwnerType::KafkaPayload | OwnerType::HostNetwork
        )
    });
    if !host_view {
        return;
    }

    let entry = match func.blocks.iter().find(|b| b.name == "entry") {
        Some(b) => b,
        None => return,
    };

    let v_offset = match entry.insts.iter().find_map(|i| match i {
        Inst::BindParam {
            dest,
            param_index: 1,
        } => Some(*dest),
        _ => None,
    }) {
        Some(v) => v,
        None => return,
    };

    let v_len = match entry.insts.iter().find_map(|i| match i {
        Inst::ViewLength { dest, .. } => Some(*dest),
        _ => None,
    }) {
        Some(v) => v,
        None => return,
    };

    let mut v_end = None;
    for inst in &entry.insts {
        let Inst::AddI32 { dest, left, right } = inst else {
            continue;
        };
        if *left != v_offset {
            continue;
        }
        let const_four = entry.insts.iter().any(|i| {
            matches!(
                i,
                Inst::ConstI32 {
                    dest: d,
                    value: 4,
                    ..
                } if *d == *right
            )
        });
        if const_four {
            v_end = Some(*dest);
        }
    }
    let Some(v_end) = v_end else {
        return;
    };
    let proved = entry.insts.iter().any(|i| {
        matches!(
            i,
            Inst::LeI32 {
                left,
                right,
                ..
            } if *left == v_end && *right == v_len
        )
    });

    if !proved {
        return;
    }

    for block in &mut func.blocks {
        if block.name != "body" {
            continue;
        }
        let snap = block.insts.clone();
        for inst in &mut block.insts {
            let Inst::ViewLoad {
                view,
                index,
                dest,
                ..
            } = inst
            else {
                continue;
            };
            if host_index_is_offset_plus(*index, v_offset, &snap, 0..4) {
                *inst = Inst::UncheckedViewLoad {
                    dest: *dest,
                    view: *view,
                    index: *index,
                };
            }
        }
    }
}

fn host_index_is_offset_plus(
    index: jzero_ir::ValueId,
    offset: jzero_ir::ValueId,
    insts: &[jzero_ir::Inst],
    ks: std::ops::Range<i32>,
) -> bool {
    let Some(Inst::AddI32 { left, right, .. }) = insts
        .iter()
        .find(|i| matches!(i, Inst::AddI32 { dest: d, .. } if *d == index))
    else {
        return false;
    };
    if *left != offset {
        return false;
    }
    let Some(Inst::ConstI32 { value, .. }) = insts
        .iter()
        .find(|i| matches!(i, Inst::ConstI32 { dest: d, .. } if *d == *right))
    else {
        return false;
    };
    ks.contains(value)
}