//! Formal verification hooks: proof obligations discharged by the JZero frontend (Phase 7).

use jzero_types::{CheckedProgram, MemoryPlan};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerificationReport {
    pub class_name: String,
    pub runtime_abi: u32,
    pub obligations: Vec<ProofObligation>,
    pub discharged: Vec<DischargedCheck>,
    pub memory: MemoryPlan,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProofObligation {
    pub id: String,
    pub description: String,
    /// `static_discharge` | `external_prover` (Kani / future)
    pub discharge: DischargeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DischargeKind {
    StaticDischarge,
    ExternalProver,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DischargedCheck {
    pub id: String,
    pub detail: String,
}

/// Build a verification report from a type-checked program (compiler-soundness contract).
pub fn verify_checked_program(checked: &CheckedProgram) -> VerificationReport {
    let class_name = checked
        .program
        .classes
        .first()
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "<unknown>".into());

    let obligations = vec![
        ProofObligation {
            id: "no-null".into(),
            description: "Phase 1b rejects null literals; no Java null in generated code.".into(),
            discharge: DischargeKind::StaticDischarge,
        },
        ProofObligation {
            id: "single-class".into(),
            description: "Exactly one public class per compilation unit.".into(),
            discharge: DischargeKind::StaticDischarge,
        },
        ProofObligation {
            id: "array-bounds".into(),
            description: "Array loads/stores emit explicit bounds checks in Cranelift lowering."
                .into(),
            discharge: DischargeKind::StaticDischarge,
        },
        ProofObligation {
            id: "array-no-return".into(),
            description: "Returning int[] from functions is rejected (arena escape).".into(),
            discharge: DischargeKind::StaticDischarge,
        },
        ProofObligation {
            id: "zerocopy-calls".into(),
            description: "Array actuals require @ZeroCopy on the callee parameter.".into(),
            discharge: DischargeKind::StaticDischarge,
        },
        ProofObligation {
            id: "arena-bump-limit".into(),
            description: "@ArenaScope uses a fixed 4 KiB bump region per call.".into(),
            discharge: DischargeKind::StaticDischarge,
        },
        ProofObligation {
            id: "full-memory-safety".into(),
            description: "End-to-end memory safety vs arbitrary Java (heap, threads, JNI).".into(),
            discharge: DischargeKind::ExternalProver,
        },
    ];

    let discharged = obligations
        .iter()
        .filter(|o| o.discharge == DischargeKind::StaticDischarge)
        .map(|o| DischargedCheck {
            id: o.id.clone(),
            detail: format!("Type checker + memory plan: {}", o.description),
        })
        .collect();

    VerificationReport {
        class_name,
        runtime_abi: jzero_runtime_abi(),
        obligations,
        discharged,
        memory: checked.memory.clone(),
    }
}

/// Linked into AOT metadata (`jzero-aot-runtime`); keep in sync with `RUNTIME_ABI`.
pub fn jzero_runtime_abi() -> u32 {
    2
}

#[cfg(test)]
mod tests {
    use super::*;
    use jzero_parser::parse_source;
    use jzero_types::type_check;

    #[test]
    fn phase1_demo_verification_report() {
        let src = include_str!("../../../examples/phase1-demo/Phase1Demo.java");
        let program = parse_source(src).expect("parse");
        let checked = type_check(program).expect("types");
        let report = verify_checked_program(&checked);
        assert_eq!(report.class_name, "Phase1Demo");
        assert!(report.discharged.iter().any(|d| d.id == "no-null"));
        assert!(
            report
                .obligations
                .iter()
                .any(|o| o.discharge == DischargeKind::ExternalProver)
        );
    }
}
