//! Enterprise packaging: SBOM fragments, audit events, deployment manifests (Phase 8).

mod audit;
mod manifest;
mod sbom;

pub use audit::{AuditEvent, AuditKind, append_audit_event};
pub use manifest::{
    EnterpriseManifest, EnterprisePolicy, ObservabilityHints, build_enterprise_manifest,
};
pub use sbom::{CompileSbom, SbomComponent, build_compile_sbom};
