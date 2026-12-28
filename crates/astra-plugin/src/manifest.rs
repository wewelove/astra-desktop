//! Astra 插件 Manifest 与校验（P2-02、P2-03）。
//!
//! Astra Manifest（`astra-plugin.json`）是 Astra 自定义协议，与 GPUI Shell 的
//! `gpui-shell.json` 分离（§4.5）。本模块负责解析与校验 Astra 业务元数据；
//! 不假定 GPUI Shell 原生理解此文件。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

use crate::id::PluginId;
use crate::runtime_type::PluginRuntimeType;
use crate::version::PluginVersion;

/// Astra Manifest 顶层结构（`astra-plugin.json`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AstraManifest {
    /// 协议 Schema 版本。
    pub schema_version: u32,
    /// 插件身份标识（如 `com.astra.hello-panel`）。
    pub id: String,
    /// 插件显示名称。
    pub display_name: String,
    /// 插件类别（workspace / utility / ...）。
    pub category: String,
    /// 插件运行时类型（`gpui-shell` / `rust-builtin` / `out-of-process`）。
    pub plugin_type: String,
    /// 插件版本。
    pub version: String,
    /// Astra API 兼容版本（P4-07）。
    pub astra_api: String,
    /// 插件贡献（面板、命令等，P5 接入）。
    #[serde(default)]
    pub contributions: PluginContributions,
    /// 声明的权限（P3 接入）。
    #[serde(default)]
    pub permissions: Vec<String>,
    /// 声明的依赖（插件 id -> 版本要求）。
    #[serde(default)]
    pub dependencies: HashMap<String, String>,
}

/// 插件贡献（当前支持面板位置元数据，P5-01 接入 UI 层）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginContributions {
    /// 面板贡献：面板 ID -> 面板位置（如 "right"）。
    #[serde(default)]
    pub panels: HashMap<String, String>,
}

/// Manifest 校验结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestValidationResult {
    Valid,
    Invalid(Vec<ManifestValidationError>),
}

/// Manifest 校验错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestValidationError {
    /// 缺少必填字段。
    MissingField { field: String },
    /// 插件 ID 格式非法。
    InvalidId { value: String, reason: String },
    /// 版本字符串非法。
    InvalidVersion { value: String, reason: String },
    /// 插件运行时类型非法。
    InvalidPluginType { value: String },
    /// Schema 版本不受支持。
    InvalidSchemaVersion { found: u32, expected: u32 },
    /// 未知字段。
    UnknownField { field: String },
}

impl fmt::Display for ManifestValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField { field } => write!(f, "missing required field: {field}"),
            Self::InvalidId { value, reason } => {
                write!(f, "invalid plugin id '{value}': {reason}")
            }
            Self::InvalidVersion { value, reason } => {
                write!(f, "invalid version '{value}': {reason}")
            }
            Self::InvalidPluginType { value } => write!(f, "invalid plugin type: {value}"),
            Self::InvalidSchemaVersion { found, expected } => {
                write!(f, "unsupported schema version {found}, expected {expected}")
            }
            Self::UnknownField { field } => write!(f, "unknown field: {field}"),
        }
    }
}

impl std::error::Error for ManifestValidationError {}

const SUPPORTED_SCHEMA_VERSION: u32 = 1;
const VALID_PLUGIN_TYPES: &[&str] = &["gpui-shell", "rust-builtin", "out-of-process"];

/// 插件 ID 格式：小写字母、数字、点、下划线、短横线，且至少含一个点（命名空间）。
fn is_valid_plugin_id(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    if !value.contains('.') {
        return false;
    }
    // 拒绝路径穿越与空段（如 `..` / `com.astra..foo`），防止用 ID 拼路径时逃逸。
    if value.split('.').any(|segment| segment.is_empty()) {
        return false;
    }
    value
        .bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
}

/// 校验 Astra Manifest：字段完整性、ID 格式、版本格式、插件类型、Schema 版本。
pub fn validate_manifest(manifest: &AstraManifest) -> ManifestValidationResult {
    let mut errors: Vec<ManifestValidationError> = Vec::new();

    if manifest.schema_version != SUPPORTED_SCHEMA_VERSION {
        errors.push(ManifestValidationError::InvalidSchemaVersion {
            found: manifest.schema_version,
            expected: SUPPORTED_SCHEMA_VERSION,
        });
    }

    if manifest.id.is_empty() {
        errors.push(ManifestValidationError::MissingField {
            field: "id".to_string(),
        });
    } else if !is_valid_plugin_id(&manifest.id) {
        errors.push(ManifestValidationError::InvalidId {
            value: manifest.id.clone(),
            reason: "must be lowercase dot-separated namespace (e.g. com.astra.foo)".to_string(),
        });
    }

    if manifest.display_name.is_empty() {
        errors.push(ManifestValidationError::MissingField {
            field: "display_name".to_string(),
        });
    }

    match PluginVersion::parse(&manifest.version) {
        Ok(_) => {}
        Err(e) => errors.push(ManifestValidationError::InvalidVersion {
            value: manifest.version.clone(),
            reason: e.to_string(),
        }),
    }

    if !VALID_PLUGIN_TYPES.contains(&manifest.plugin_type.as_str()) {
        errors.push(ManifestValidationError::InvalidPluginType {
            value: manifest.plugin_type.clone(),
        });
    }

    if manifest.astra_api.is_empty() {
        errors.push(ManifestValidationError::MissingField {
            field: "astra_api".to_string(),
        });
    }

    if errors.is_empty() {
        ManifestValidationResult::Valid
    } else {
        ManifestValidationResult::Invalid(errors)
    }
}

/// 将 Manifest 转换为插件元数据（发现阶段调用，P2-02）。
///
/// `plugin_id` 是 Astra 内部分配的进程内 ID；`install_path` 是插件所在目录。
pub fn manifest_to_metadata(
    manifest: &AstraManifest,
    plugin_id: PluginId,
    install_path: impl Into<String>,
) -> Result<crate::metadata::PluginMetadata, ManifestValidationError> {
    let version = PluginVersion::parse(&manifest.version).map_err(|e| {
        ManifestValidationError::InvalidVersion {
            value: manifest.version.clone(),
            reason: e.to_string(),
        }
    })?;
    let runtime_type = match manifest.plugin_type.as_str() {
        "gpui-shell" => PluginRuntimeType::GpuiShell,
        "rust-builtin" => PluginRuntimeType::RustBuiltIn,
        "out-of-process" => PluginRuntimeType::OutOfProcess,
        _ => {
            return Err(ManifestValidationError::InvalidPluginType {
                value: manifest.plugin_type.clone(),
            });
        }
    };
    let dependencies: Vec<(String, PluginVersion)> = manifest
        .dependencies
        .iter()
        .filter_map(|(plugin_id, version_req)| {
            PluginVersion::parse(version_req)
                .ok()
                .map(|v| (plugin_id.clone(), v))
        })
        .collect();
    Ok(crate::metadata::PluginMetadata {
        id: plugin_id,
        plugin_id: manifest.id.clone(),
        display_name: manifest.display_name.clone(),
        version,
        runtime_type,
        state: crate::state::PluginState::Discovered,
        install_path: install_path.into(),
        dependencies,
        permissions: manifest.permissions.clone(),
        astra_api: manifest.astra_api.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_manifest() -> AstraManifest {
        AstraManifest {
            schema_version: 1,
            id: "com.astra.hello-panel".to_string(),
            display_name: "Hello Panel".to_string(),
            category: "workspace".to_string(),
            plugin_type: "gpui-shell".to_string(),
            version: "1.0.0".to_string(),
            astra_api: "1".to_string(),
            contributions: PluginContributions::default(),
            permissions: Vec::new(),
            dependencies: Default::default(),
        }
    }

    fn assert_invalid(result: &ManifestValidationResult) {
        assert!(
            matches!(result, ManifestValidationResult::Invalid(errors) if !errors.is_empty()),
            "expected invalid manifest, got {:?}",
            result
        );
    }

    #[test]
    fn valid_manifest_passes() {
        let manifest = valid_manifest();
        assert!(matches!(
            validate_manifest(&manifest),
            ManifestValidationResult::Valid
        ));
    }

    #[test]
    fn missing_id_rejected() {
        let mut manifest = valid_manifest();
        manifest.id = String::new();
        assert_invalid(&validate_manifest(&manifest));
    }

    #[test]
    fn id_without_dot_rejected() {
        let mut manifest = valid_manifest();
        manifest.id = "hellopanel".to_string();
        let errs = match validate_manifest(&manifest) {
            ManifestValidationResult::Invalid(e) => e,
            ManifestValidationResult::Valid => panic!("expected invalid"),
        };
        assert!(
            errs.iter()
                .any(|e| matches!(e, ManifestValidationError::InvalidId { .. }))
        );
    }

    #[test]
    fn id_with_uppercase_rejected() {
        let mut manifest = valid_manifest();
        manifest.id = "Com.Astra.Foo".to_string();
        let errs = match validate_manifest(&manifest) {
            ManifestValidationResult::Invalid(e) => e,
            ManifestValidationResult::Valid => panic!("expected invalid"),
        };
        assert!(
            errs.iter()
                .any(|e| matches!(e, ManifestValidationError::InvalidId { .. }))
        );
    }

    #[test]
    fn bad_version_rejected() {
        let mut manifest = valid_manifest();
        manifest.version = "1.2".to_string();
        let errs = match validate_manifest(&manifest) {
            ManifestValidationResult::Invalid(e) => e,
            ManifestValidationResult::Valid => panic!("expected invalid"),
        };
        assert!(
            errs.iter()
                .any(|e| matches!(e, ManifestValidationError::InvalidVersion { .. }))
        );
    }

    #[test]
    fn bad_plugin_type_rejected() {
        let mut manifest = valid_manifest();
        manifest.plugin_type = "rune".to_string();
        let errs = match validate_manifest(&manifest) {
            ManifestValidationResult::Invalid(e) => e,
            ManifestValidationResult::Valid => panic!("expected invalid"),
        };
        assert!(
            errs.iter()
                .any(|e| matches!(e, ManifestValidationError::InvalidPluginType { .. }))
        );
    }

    #[test]
    fn bad_schema_version_rejected() {
        let mut manifest = valid_manifest();
        manifest.schema_version = 2;
        let errs = match validate_manifest(&manifest) {
            ManifestValidationResult::Invalid(e) => e,
            ManifestValidationResult::Valid => panic!("expected invalid"),
        };
        assert!(
            errs.iter()
                .any(|e| matches!(e, ManifestValidationError::InvalidSchemaVersion { .. }))
        );
    }

    #[test]
    fn manifest_to_metadata_ok() {
        let manifest = valid_manifest();
        let plugin_id = PluginId::from_u64(7);
        let meta =
            manifest_to_metadata(&manifest, plugin_id, "/plugins/hello-panel").expect("convert");
        assert_eq!(meta.id, plugin_id);
        assert_eq!(meta.plugin_id, "com.astra.hello-panel");
        assert_eq!(meta.runtime_type, PluginRuntimeType::GpuiShell);
        assert_eq!(meta.state, crate::state::PluginState::Discovered);
    }

    #[test]
    fn manifest_to_metadata_bad_type_err() {
        let mut manifest = valid_manifest();
        manifest.plugin_type = "rune".to_string();
        let err =
            manifest_to_metadata(&manifest, PluginId::from_u64(1), "/x").expect_err("bad type");
        assert!(matches!(
            err,
            ManifestValidationError::InvalidPluginType { .. }
        ));
    }
}
