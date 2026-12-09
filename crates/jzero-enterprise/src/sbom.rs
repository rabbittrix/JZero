use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Minimal CycloneDX-style component list for a single JZero compile unit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SbomComponent {
    pub name: String,
    pub version: String,
    pub purl: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompileSbom {
    pub schema: String,
    pub bom_format: String,
    pub spec_version: String,
    pub tool: SbomComponent,
    pub primary: SbomComponent,
    pub dependencies: Vec<SbomComponent>,
    pub content_digest_sha256: String,
}

pub fn build_compile_sbom(
    source_path: &Path,
    class_name: &str,
    runtime_abi: u32,
) -> CompileSbom {
    let path_label = source_path.display().to_string();
    let primary = SbomComponent {
        name: class_name.to_string(),
        version: "0.0.0".into(),
        purl: format!("pkg:jzero/service/{class_name}@0.0.0"),
        path: Some(path_label.clone()),
    };
    let tool = SbomComponent {
        name: "jzero-aot-cli".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        purl: format!("pkg:cargo/jzero-aot-cli@{}", env!("CARGO_PKG_VERSION")),
        path: None,
    };
    let runtime = SbomComponent {
        name: "jzero-aot-runtime".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        purl: format!("pkg:cargo/jzero-aot-runtime@{}", env!("CARGO_PKG_VERSION")),
        path: None,
    };
    let abi = SbomComponent {
        name: format!("jzero-runtime-abi-{runtime_abi}"),
        version: runtime_abi.to_string(),
        purl: format!("pkg:jzero/abi@{}", runtime_abi),
        path: None,
    };
    let dependencies = vec![tool.clone(), runtime, abi];
    let mut draft = CompileSbom {
        schema: "jzero/sbom/1".into(),
        bom_format: "CycloneDX".into(),
        spec_version: "1.5".into(),
        tool,
        primary,
        dependencies,
        content_digest_sha256: String::new(),
    };
    draft.content_digest_sha256 = digest_sbom(&draft);
    draft
}

fn digest_sbom(sbom: &CompileSbom) -> String {
    let mut clone = sbom.clone();
    clone.content_digest_sha256.clear();
    let bytes = serde_json::to_vec(&clone).expect("sbom json");
    let hash = Sha256::digest(bytes);
    hex::encode(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sbom_digest_is_stable_for_same_input() {
        let a = build_compile_sbom(Path::new("Demo.java"), "Demo", 2);
        let b = build_compile_sbom(Path::new("Demo.java"), "Demo", 2);
        assert_eq!(a.content_digest_sha256, b.content_digest_sha256);
        assert_eq!(a.primary.name, "Demo");
    }
}