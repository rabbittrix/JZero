use crate::sbom::CompileSbom;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObservabilityHints {
    pub metrics_export: String,
    pub trace_env: String,
    pub hot_reload_generation_metric: String,
}

impl Default for ObservabilityHints {
    fn default() -> Self {
        Self {
            metrics_export: "jzero_metrics_json".into(),
            trace_env: "RUST_LOG".into(),
            hot_reload_generation_metric: "jzero_hot_reload_generation".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnterpriseManifest {
    pub schema: String,
    pub service_name: String,
    pub runtime_abi: u32,
    pub compiler_version: String,
    pub sbom_digest_sha256: String,
    pub observability: ObservabilityHints,
    pub policy: EnterprisePolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnterprisePolicy {
    pub require_verify_sidecar: bool,
    pub allow_hot_reload: bool,
}

impl Default for EnterprisePolicy {
    fn default() -> Self {
        Self {
            require_verify_sidecar: false,
            allow_hot_reload: true,
        }
    }
}

pub fn build_enterprise_manifest(
    class_name: &str,
    runtime_abi: u32,
    sbom: &CompileSbom,
    policy: EnterprisePolicy,
) -> EnterpriseManifest {
    EnterpriseManifest {
        schema: "jzero/enterprise/1".into(),
        service_name: class_name.to_string(),
        runtime_abi,
        compiler_version: env!("CARGO_PKG_VERSION").into(),
        sbom_digest_sha256: sbom.content_digest_sha256.clone(),
        observability: ObservabilityHints::default(),
        policy,
    }
}
