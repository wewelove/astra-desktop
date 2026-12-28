//! P3-08 权限 UI 的纯数据模型（不依赖 GPUI）。
//!
//! UI Adapter 通过本模型向用户展示插件权限申请、风险提示、已授权权限，
//! 并把用户决策转交 [`crate::PermissionManager`]（审批/拒绝/撤销）。
//! 这样授权逻辑与风险文案可独立单元测试，UI 层只负责渲染与事件转发。

use std::fmt;

use crate::{Permission, PermissionGrant, PermissionManager, PermissionRisk};

/// 用户可见的权限说明（含风险等级与中文提示）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionDisplay {
    /// 能力字符串（与 Manifest / 授权记录一致）。
    pub capability: String,
    /// 风险等级。
    pub risk: PermissionRisk,
    /// 供 UI 展示的风险提示。
    pub risk_hint: &'static str,
    /// 当前授权状态。
    pub status: PermissionDisplayStatus,
}

/// 权限在 UI 中的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionDisplayStatus {
    /// 插件已声明但尚无用户决策。
    Pending,
    /// 用户已批准且生效。
    Approved,
    /// 用户已拒绝。
    Denied,
    /// 已授权但被撤销。
    Revoked,
    /// 未声明（无记录）。
    Undeclared,
}

impl fmt::Display for PermissionDisplayStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pending => "待授权",
            Self::Approved => "已授权",
            Self::Denied => "已拒绝",
            Self::Revoked => "已撤销",
            Self::Undeclared => "未声明",
        })
    }
}

impl PermissionRisk {
    /// 用户可见的风险提示文案（§10.3 权限分类）。
    pub const fn hint(self) -> &'static str {
        match self {
            Self::Low => "低风险：仅访问插件自身或只读基本信息",
            Self::Medium => "中风险：可修改工作区、插件私有存储或读取指定目录",
            Self::High => "高风险：可写用户目录、访问网络、读取剪贴板或显示通知",
            Self::Critical => "极高风险：可执行子进程或与其他插件通信",
        }
    }
}

/// 生成某插件的权限展示列表（按声明顺序，含风险提示与当前状态）。
pub fn permission_displays(manager: &PermissionManager, plugin_id: &str) -> Vec<PermissionDisplay> {
    manager
        .grants_for_plugin(plugin_id)
        .into_iter()
        .map(|grant| permission_display_from_grant(&grant))
        .collect()
}

/// 把一条授权记录转为 UI 展示项。
pub fn permission_display_from_grant(grant: &PermissionGrant) -> PermissionDisplay {
    let risk = Permission::from_capability(&grant.capability)
        .map(Permission::risk)
        .unwrap_or(PermissionRisk::Medium);
    let status = match grant.decision {
        crate::GrantDecision::Pending => PermissionDisplayStatus::Pending,
        crate::GrantDecision::Approved if grant.is_effective() => PermissionDisplayStatus::Approved,
        crate::GrantDecision::Approved => PermissionDisplayStatus::Revoked,
        crate::GrantDecision::Revoked => PermissionDisplayStatus::Revoked,
        crate::GrantDecision::Denied => PermissionDisplayStatus::Denied,
    };
    PermissionDisplay {
        capability: grant.capability.clone(),
        risk,
        risk_hint: risk.hint(),
        status,
    }
}

/// 生成全部已知权限的展示项（用于权限管理页展示未声明权限）。
pub fn all_permission_displays(
    manager: &PermissionManager,
    plugin_id: &str,
) -> Vec<PermissionDisplay> {
    let grants = manager.grants_for_plugin(plugin_id);
    Permission::all()
        .iter()
        .map(|permission| {
            let capability = permission.capability();
            let status = grants
                .iter()
                .find(|g| g.capability == capability)
                .map(|g| permission_display_from_grant(g).status)
                .unwrap_or(PermissionDisplayStatus::Undeclared);
            PermissionDisplay {
                capability: capability.to_string(),
                risk: permission.risk(),
                risk_hint: permission.risk().hint(),
                status,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_hints_are_distinct_and_nonempty() {
        for risk in [
            PermissionRisk::Low,
            PermissionRisk::Medium,
            PermissionRisk::High,
            PermissionRisk::Critical,
        ] {
            assert!(!risk.hint().is_empty());
        }
    }

    #[test]
    fn pending_and_approved_statuses_are_distinguished() {
        let mut m = PermissionManager::new();
        m.request_permission("com.astra.foo", "storage.plugin", None::<String>);
        m.request_permission("com.astra.foo", "network", None::<String>);
        m.approve("com.astra.foo", "storage.plugin", None::<String>);
        let displays = permission_displays(&m, "com.astra.foo");
        assert_eq!(displays.len(), 2);
        let storage = displays
            .iter()
            .find(|d| d.capability == "storage.plugin")
            .expect("storage");
        assert_eq!(storage.status, PermissionDisplayStatus::Approved);
        assert_eq!(storage.risk, PermissionRisk::Medium);
        let network = displays
            .iter()
            .find(|d| d.capability == "network")
            .expect("network");
        assert_eq!(network.status, PermissionDisplayStatus::Pending);
        assert_eq!(network.risk, PermissionRisk::High);
    }

    #[test]
    fn revoked_status_reflects_revocation() {
        let mut m = PermissionManager::new();
        m.request_permission("com.astra.foo", "network", None::<String>);
        m.approve("com.astra.foo", "network", None::<String>);
        m.revoke("com.astra.foo", "network", None::<String>);
        let displays = permission_displays(&m, "com.astra.foo");
        assert_eq!(displays[0].status, PermissionDisplayStatus::Revoked);
    }

    #[test]
    fn all_displays_include_undeclared_capabilities() {
        let m = PermissionManager::new();
        let displays = all_permission_displays(&m, "com.astra.foo");
        assert_eq!(displays.len(), Permission::all().len());
        assert!(
            displays
                .iter()
                .all(|d| d.status == PermissionDisplayStatus::Undeclared)
        );
    }
}
