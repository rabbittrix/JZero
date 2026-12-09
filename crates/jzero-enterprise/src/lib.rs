//! Enterprise packaging: SBOM fragments, audit events, deployment manifests (Phase 8).

mod audit;
mod manifest;
mod sbom;

pub use audit::{append_audit_event, AuditEvent, AuditKind};
pub use manifest::{build_enterprise_manifest, EnterpriseManifest, EnterprisePolicy, ObservabilityHints};
pub use sbom::{build_compile_sbom, CompileSbom, SbomComponent};