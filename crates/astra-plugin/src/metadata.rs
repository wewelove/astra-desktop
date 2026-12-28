//! 插件元数据（P2-01）。
//!
//! `PluginMetadata` 是 Astra 对插件的业务元数据，来源于 Astra Manifest
//!（`astra-plugin.json`）与运行时发现信息的结合，不依赖 GPUI 类型。

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::id::PluginId;
use crate::runtime_type::PluginRuntimeType;
use crate::state::PluginState;
use crate::version::PluginVersion;

/// 插件业务元数据：谁、是什么、运行在哪、当前状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginMetadata {
    /// 插件唯一 ID（进程内）。
    pub id: PluginId,
    /// 插件声明的身份标识（如 `com.astra.hello-panel`）。
    pub plugin_id: String,
    /// 插件显示名称。
    pub display_name: String,
    /// 插件版本。
    pub version: PluginVersion,
    /// 运行时类型。
    pub runtime_type: PluginRuntimeType,
    /// 当前生命周期状态。
    pub state: PluginState,
    /// 插件安装路径（本地文件系统路径）。
    pub install_path: String,
    /// 插件声明的依赖（插件 ID -> 要求版本）。
    pub dependencies: Vec<(String, PluginVersion)>,
    /// 插件声明的权限（P3 使用）。
    pub permissions: Vec<String>,
    /// 插件 API 兼容版本（P4-07）。
    pub astra_api: String,
}

impl PluginMetadata {
    /// 创建新插件元数据，初始状态为 [`PluginState::Discovered`]。
    pub fn new(
        id: PluginId,
        plugin_id: impl Into<String>,
        display_name: impl Into<String>,
        version: PluginVersion,
        runtime_type: PluginRuntimeType,
        install_path: impl Into<String>,
    ) -> Self {
        Self {
            id,
            plugin_id: plugin_id.into(),
            display_name: display_name.into(),
            version,
            runtime_type,
            state: PluginState::Discovered,
            install_path: install_path.into(),
            dependencies: Vec::new(),
            permissions: Vec::new(),
            astra_api: "1".to_string(),
        }
    }

    /// 返回插件是否为激活态。
    pub const fn is_active(&self) -> bool {
        self.state.is_active()
    }
}

impl fmt::Display for PluginMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} ({}) [{}]",
            self.display_name, self.version, self.plugin_id, self.state
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_defaults_to_discovered() {
        let id = PluginId::from_u64(1);
        let ver = PluginVersion::parse("1.0.0").unwrap();
        let meta = PluginMetadata::new(
            id,
            "com.astra.foo",
            "Foo",
            ver,
            PluginRuntimeType::GpuiShell,
            "/plugins/foo",
        );
        assert!(!meta.is_active());
        assert_eq!(meta.state, PluginState::Discovered);
        assert_eq!(meta.astra_api, "1");
    }

    #[test]
    fn metadata_active_after_enabled() {
        let id = PluginId::from_u64(1);
        let ver = PluginVersion::parse("1.0.0").unwrap();
        let mut meta = PluginMetadata::new(
            id,
            "com.astra.foo",
            "Foo",
            ver,
            PluginRuntimeType::GpuiShell,
            "/plugins/foo",
        );
        meta.state = PluginState::Enabled;
        assert!(meta.is_active());
    }

    #[test]
    fn metadata_display_contains_key_fields() {
        let id = PluginId::from_u64(1);
        let ver = PluginVersion::parse("2.1.0").unwrap();
        let meta = PluginMetadata::new(
            id,
            "com.astra.bar",
            "Bar",
            ver,
            PluginRuntimeType::RustBuiltIn,
            "/plugins/bar",
        );
        let s = meta.to_string();
        assert!(s.contains("Bar"));
        assert!(s.contains("2.1.0"));
        assert!(s.contains("com.astra.bar"));
        assert!(s.contains("discovered"));
    }
}
