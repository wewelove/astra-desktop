//! 权限分类与风险等级（P3-01）。
//!
//! 定义 Astra 自己的权限能力枚举，每个能力关联风险等级。
//! 能力名称用于字符串集合存储（与 `astra-plugin` 的 `PluginMetadata.permissions`
//! 以及 Manifest `permissions` 字段对齐）。
//!
//! 建议初期权限分类与风险等级见 `实施规划.md` §10.3。

use serde::{Deserialize, Serialize};
use std::fmt;

/// 插件权限能力。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Permission {
    /// 插件基本信息（自身元数据、状态）。
    PluginInfo,
    /// 工作区只读（读取当前工作区、面板列表）。
    WorkspaceRead,
    /// 工作区修改（创建/关闭面板、变更布局）。
    WorkspaceWrite,
    /// 插件私有存储（读写自身插件数据目录）。
    StoragePlugin,
    /// 用户指定目录读取。
    FsUserRead,
    /// 用户指定目录写入。
    FsUserWrite,
    /// 网络访问。
    Network,
    /// 剪贴板读取。
    ClipboardRead,
    /// 子进程执行。
    ProcessExecute,
    /// 插件间通信。
    PluginCommunicate,
    /// 显示系统通知。
    NotificationShow,
    /// 订阅应用内部白名单事件。
    EventSubscribe,
}

/// 权限风险等级。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PermissionRisk {
    /// 低风险：只读自身元数据等。
    Low,
    /// 中风险：可修改工作区、私有存储、读用户目录等。
    Medium,
    /// 高风险：写用户目录、网络、剪贴板读取等。
    High,
    /// 极高风险：子进程执行等。
    Critical,
}

impl Permission {
    /// 返回该权限的能力字符串名（用于 Manifest 声明与存储）。
    pub const fn capability(self) -> &'static str {
        match self {
            Self::PluginInfo => "plugin.info",
            Self::WorkspaceRead => "workspace.read",
            Self::WorkspaceWrite => "workspace.write",
            Self::StoragePlugin => "storage.plugin",
            Self::FsUserRead => "fs.user.read",
            Self::FsUserWrite => "fs.user.write",
            Self::Network => "network",
            Self::ClipboardRead => "clipboard.read",
            Self::ProcessExecute => "process.execute",
            Self::PluginCommunicate => "plugin.communicate",
            Self::NotificationShow => "notification.show",
            Self::EventSubscribe => "event.subscribe",
        }
    }

    /// 返回该权限的风险等级。
    pub const fn risk(self) -> PermissionRisk {
        match self {
            Self::PluginInfo | Self::WorkspaceRead => PermissionRisk::Low,
            Self::WorkspaceWrite | Self::StoragePlugin | Self::FsUserRead => PermissionRisk::Medium,
            Self::FsUserWrite | Self::Network | Self::ClipboardRead | Self::NotificationShow => {
                PermissionRisk::High
            }
            Self::ProcessExecute | Self::PluginCommunicate => PermissionRisk::Critical,
            Self::EventSubscribe => PermissionRisk::Medium,
        }
    }

    /// 从能力字符串解析权限；未知字符串返回 None。
    pub fn from_capability(s: &str) -> Option<Self> {
        match s {
            "plugin.info" => Some(Self::PluginInfo),
            "workspace.read" => Some(Self::WorkspaceRead),
            "workspace.write" => Some(Self::WorkspaceWrite),
            "storage.plugin" => Some(Self::StoragePlugin),
            "fs.user.read" => Some(Self::FsUserRead),
            "fs.user.write" => Some(Self::FsUserWrite),
            "network" => Some(Self::Network),
            "clipboard.read" => Some(Self::ClipboardRead),
            "process.execute" => Some(Self::ProcessExecute),
            "plugin.communicate" => Some(Self::PluginCommunicate),
            "notification.show" => Some(Self::NotificationShow),
            "event.subscribe" => Some(Self::EventSubscribe),
            _ => None,
        }
    }

    /// 返回所有人类可读权限能力名列表（用于 UI 展示与文档）。
    pub const fn all() -> [Self; 12] {
        [
            Self::PluginInfo,
            Self::WorkspaceRead,
            Self::WorkspaceWrite,
            Self::StoragePlugin,
            Self::FsUserRead,
            Self::FsUserWrite,
            Self::Network,
            Self::ClipboardRead,
            Self::ProcessExecute,
            Self::PluginCommunicate,
            Self::NotificationShow,
            Self::EventSubscribe,
        ]
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.capability())
    }
}

impl fmt::Display for PermissionRisk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Low => f.write_str("low"),
            Self::Medium => f.write_str("medium"),
            Self::High => f.write_str("high"),
            Self::Critical => f.write_str("critical"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_and_risk_match() {
        assert_eq!(Permission::PluginInfo.capability(), "plugin.info");
        assert_eq!(Permission::PluginInfo.risk(), PermissionRisk::Low);
        assert_eq!(Permission::ProcessExecute.capability(), "process.execute");
        assert_eq!(Permission::ProcessExecute.risk(), PermissionRisk::Critical);
    }

    #[test]
    fn risk_ordering() {
        assert!(PermissionRisk::Critical > PermissionRisk::High);
        assert!(PermissionRisk::High > PermissionRisk::Medium);
        assert!(PermissionRisk::Medium > PermissionRisk::Low);
    }

    #[test]
    fn from_capability_roundtrip() {
        for perm in Permission::all() {
            assert_eq!(Permission::from_capability(perm.capability()), Some(perm));
        }
        assert_eq!(Permission::from_capability("unknown.perm"), None);
        assert_eq!(Permission::from_capability(""), None);
    }

    #[test]
    fn all_permissions_unique() {
        let caps: Vec<&str> = Permission::all().iter().map(|p| p.capability()).collect();
        assert_eq!(
            caps.len(),
            caps.iter().collect::<std::collections::HashSet<_>>().len()
        );
    }
}
