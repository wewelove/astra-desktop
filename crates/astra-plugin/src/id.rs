//! 插件标识（P2-01）。
//!
//! 基于 `astra_core::Id` 的进程内插件 ID，避免与工作区、面板、命令等 ID 混用。

use astra_core::Id;
use serde::{Deserialize, Serialize};
use std::fmt;

/// 插件唯一标识（进程内）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PluginId(Id);

#[allow(clippy::new_without_default)]
impl PluginId {
    /// 从 `u64` 构造（用于持久化恢复）。
    pub const fn from_u64(raw: u64) -> Self {
        Self(Id::from_u64(raw))
    }

    /// 分配一个新的进程内唯一 `PluginId`。
    ///
    /// 插件 ID 应由调用方显式分配，不提供默认值，避免歧义。
    pub fn new() -> Self {
        Self(astra_core::new_id())
    }

    /// 返回底层 `u64` 值（用于持久化或跨进程传输）。
    pub const fn as_u64(self) -> u64 {
        self.0.as_u64()
    }
}

impl fmt::Display for PluginId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Plugin({})", self.0)
    }
}

impl From<PluginId> for Id {
    fn from(value: PluginId) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_ids_are_unique() {
        let a = PluginId::new();
        let b = PluginId::new();
        assert_ne!(a, b);
    }

    #[test]
    fn plugin_id_roundtrips_through_u64() {
        let id = PluginId::from_u64(42);
        assert_eq!(id.as_u64(), 42);
        assert_eq!(PluginId::from_u64(id.as_u64()), id);
    }

    #[test]
    fn plugin_id_displays() {
        let id = PluginId::from_u64(7);
        assert_eq!(id.to_string(), "Plugin(7)");
    }

    #[test]
    fn plugin_id_orderable() {
        let a = PluginId::from_u64(1);
        let b = PluginId::from_u64(2);
        assert!(a < b);
    }
}
