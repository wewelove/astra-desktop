//! 权限管理器（P3-04、P3-05、P3-06）。
//!
//! 组合策略引擎与审计日志，提供对外统一的权限检查与决策入口。
//! 所有 Host API 在执行前必须通过 [`PermissionManager::check`] 授权；
//! 不允许通过 HostModule 绕过授权（§10.4）。
//!
//! P3-05 Shell Capability 对接：本 crate 提供映射接口声明，但不假定
//! GPUI Shell 支持哪些具体能力字段；映射表须在 P3-05 依据真实 GPUI Shell
//! API 填充，由上层 Adapter 注入。

use std::collections::HashMap;
use std::fmt;

use crate::audit::{PermissionAudit, PermissionAuditEvent};
use crate::grant::PermissionGrant;
use crate::permission::{Permission, PermissionRisk};
use crate::policy::{PermissionPolicy, PolicyDecision};

/// 权限管理器：策略 + 审计。
#[derive(Clone, Debug, Default)]
pub struct PermissionManager {
    policy: PermissionPolicy,
    audit: PermissionAudit,
    /// 插件声明的权限（Manifest 声明，不等于批准）：plugin_id -> 能力集合。
    declared: HashMap<String, Vec<String>>,
}

impl PermissionManager {
    /// 创建权限管理器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 返回内部策略引用（供上层查询）。
    pub const fn policy(&self) -> &PermissionPolicy {
        &self.policy
    }

    /// 返回内部审计引用。
    pub const fn audit(&self) -> &PermissionAudit {
        &self.audit
    }

    /// 当前策略版本。
    pub const fn policy_version(&self) -> u32 {
        self.policy.policy_version()
    }

    // ---- P3-02 权限声明 ----

    /// 记录插件声明的权限（来自 Manifest）。声明不等于批准。
    pub fn declare_permissions(
        &mut self,
        plugin_id: impl Into<String>,
        capabilities: impl IntoIterator<Item = impl Into<String>>,
    ) {
        let plugin_id = plugin_id.into();
        let caps: Vec<String> = capabilities.into_iter().map(|c| c.into()).collect();
        self.declared.insert(plugin_id, caps);
    }

    /// 返回插件声明的能力列表（未批准前为空）。
    pub fn declared_capabilities(&self, plugin_id: &str) -> Vec<String> {
        self.declared.get(plugin_id).cloned().unwrap_or_default()
    }

    /// 插件是否声明过指定能力。
    pub fn is_declared(&self, plugin_id: &str, capability: &str) -> bool {
        self.declared
            .get(plugin_id)
            .map(|caps| caps.contains(&capability.to_string()))
            .unwrap_or(false)
    }

    // ---- P3-03 授权模型 ----

    /// 插件申请某权限（P3-02/P3-03）：记录 Pending 并写入 Applied 审计。
    /// 返回创建的授权记录（决策 Pending）。
    pub fn request_permission(
        &mut self,
        plugin_id: impl Into<String>,
        capability: impl Into<String>,
        correlation_id: impl Into<Option<String>>,
    ) -> PermissionGrant {
        let plugin_id = plugin_id.into();
        let capability = capability.into();
        let corr = correlation_id.into();
        self.audit
            .record_applied(&plugin_id, &capability, corr.clone());
        let mut grant = PermissionGrant::pending(&plugin_id, &capability, self.policy_version());
        if let Some(c) = corr {
            grant.audit_correlation_id = Some(c);
        }
        self.policy.record_grant(grant.clone());
        grant
    }

    /// 批准某权限（P3-03）：更新记录并写入 Approved 审计。
    pub fn approve(
        &mut self,
        plugin_id: &str,
        capability: &str,
        correlation_id: impl Into<Option<String>>,
    ) {
        let corr = correlation_id.into();
        let mut g = self
            .policy
            .grants()
            .iter()
            .find(|g| g.plugin_id == plugin_id && g.capability == capability)
            .cloned()
            .unwrap_or_else(|| {
                PermissionGrant::pending(plugin_id, capability, self.policy_version())
            });
        g.approve(corr.clone());
        self.policy.record_grant(g.clone());
        self.audit.record(
            plugin_id,
            capability,
            PermissionAuditEvent::Approved,
            Some("approved".to_string()),
            corr,
            None::<String>,
        );
    }

    /// 拒绝某权限（P3-03）：更新记录并写入 Denied 审计。
    pub fn deny(
        &mut self,
        plugin_id: &str,
        capability: &str,
        correlation_id: impl Into<Option<String>>,
    ) {
        let corr = correlation_id.into();
        let mut g = self
            .policy
            .grants()
            .iter()
            .find(|g| g.plugin_id == plugin_id && g.capability == capability)
            .cloned()
            .unwrap_or_else(|| {
                PermissionGrant::pending(plugin_id, capability, self.policy_version())
            });
        g.deny(corr.clone());
        self.policy.record_grant(g.clone());
        self.audit.record(
            plugin_id,
            capability,
            PermissionAuditEvent::Denied,
            Some("denied".to_string()),
            corr,
            None::<String>,
        );
    }

    /// 撤销某权限（P3-06）：撤销记录、更新运行时策略、阻止后续调用、写入 Revoked 审计。
    pub fn revoke(
        &mut self,
        plugin_id: &str,
        capability: &str,
        correlation_id: impl Into<Option<String>>,
    ) {
        let corr = correlation_id.into();
        self.policy.revoke(plugin_id, capability);
        self.audit.record(
            plugin_id,
            capability,
            PermissionAuditEvent::Revoked,
            Some("revoked".to_string()),
            corr,
            None::<String>,
        );
    }

    // ---- P3-04 策略检查 ----

    /// 检查插件是否被允许使用指定能力（所有 Host API 执行前必须调用）。
    pub fn check(&self, plugin_id: &str, capability: &str) -> PolicyDecision {
        self.policy.check(plugin_id, capability)
    }

    /// 检查指定 `Permission`（便捷）。
    pub fn check_permission(&self, plugin_id: &str, permission: Permission) -> PolicyDecision {
        self.policy.check_permission(plugin_id, permission)
    }

    /// 检查并把失败写入审计（P3-04/P3-07）：检查不通过时记录 CheckFailed。
    pub fn check_with_audit(&mut self, plugin_id: &str, capability: &str) -> PolicyDecision {
        let decision = self.policy.check(plugin_id, capability);
        if !matches!(decision, PolicyDecision::Allowed) {
            self.audit.record(
                plugin_id,
                capability,
                PermissionAuditEvent::CheckFailed,
                Some(decision.to_string()),
                None::<String>,
                Some("unauthorized call blocked".to_string()),
            );
        }
        decision
    }

    /// 返回指定插件当前生效的能力列表。
    pub fn effective_capabilities(&self, plugin_id: &str) -> Vec<String> {
        self.policy.effective_capabilities(plugin_id)
    }

    /// 返回指定插件的所有授权记录。
    pub fn grants_for_plugin(&self, plugin_id: &str) -> Vec<PermissionGrant> {
        self.policy
            .grants()
            .into_iter()
            .filter(|g| g.plugin_id == plugin_id)
            .collect()
    }

    /// 指定能力对插件是否当前生效。
    pub fn is_effective(&self, plugin_id: &str, capability: &str) -> bool {
        matches!(
            self.policy.check(plugin_id, capability),
            PolicyDecision::Allowed
        )
    }

    // ---- P3-05 Shell Capability 对接 ----

    /// 将 Astra 权限映射为 GPUI Shell 1.0.0 对应的能力声明键。
    ///
    /// GPUI Shell 1.0.0 的真实能力是通过 `Capabilities` builder 配置的
    /// 结构化授权（`read_roots` / `write_roots` / `storage` / `clipboard_read` /
    /// `execute` / `network_hosts`），不是字符串 capability 字段。本方法返回
    /// Astra 侧的能力键，供上层（`adapters/ui-gpui`）映射为真实的
    /// `gpui_shell::Capabilities` 对象（见 `shell/capability_bridge.rs`）。
    ///
    /// 返回 `None` 表示该 Astra 权限在 Shell 侧没有对应能力（由 Astra 独自强制）。
    pub fn shell_capability_for(&self, permission: Permission) -> Option<&'static str> {
        match permission {
            Permission::FsUserRead => Some("fs.read_roots"),
            Permission::FsUserWrite => Some("fs.write_roots"),
            Permission::StoragePlugin => Some("storage"),
            Permission::ClipboardRead => Some("clipboard_read"),
            Permission::ProcessExecute => Some("execute"),
            Permission::Network => Some("network_hosts"),
            // 工作区/插件信息/通知/事件等纯 Host API 能力无 Shell 对应字段。
            Permission::PluginInfo
            | Permission::WorkspaceRead
            | Permission::WorkspaceWrite
            | Permission::PluginCommunicate
            | Permission::NotificationShow
            | Permission::EventSubscribe => None,
        }
    }

    // ---- P3-07 权限审计 ----

    /// 记录高风险能力调用审计（如子进程执行）。
    pub fn record_high_risk_invoke(
        &mut self,
        plugin_id: &str,
        capability: &str,
        detail: impl Into<Option<String>>,
    ) {
        self.audit
            .record_high_risk_invoke(plugin_id, capability, detail);
    }

    /// 返回权限风险等级（供 UI 层展示风险提示，P3-08）。
    pub const fn permission_risk(permission: Permission) -> PermissionRisk {
        permission.risk()
    }
}

impl fmt::Display for PermissionManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PermissionManager(policy v{})", self.policy_version())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_then_check_denied_pending() {
        let mut m = PermissionManager::new();
        m.request_permission("com.astra.foo", "network", None::<String>);
        assert!(!m.is_effective("com.astra.foo", "network"));
        assert!(matches!(
            m.check("com.astra.foo", "network"),
            PolicyDecision::Denied { .. }
        ));
        assert_eq!(m.audit().len(), 1); // Applied
    }

    #[test]
    fn approve_then_allowed() {
        let mut m = PermissionManager::new();
        m.request_permission("com.astra.foo", "workspace.write", None::<String>);
        m.approve("com.astra.foo", "workspace.write", None::<String>);
        assert!(m.is_effective("com.astra.foo", "workspace.write"));
        assert!(matches!(
            m.check("com.astra.foo", "workspace.write"),
            PolicyDecision::Allowed
        ));
        // 审计：Applied + Approved
        assert_eq!(m.audit().entries_for_plugin("com.astra.foo").len(), 2);
    }

    #[test]
    fn revoke_blocks_later_call() {
        let mut m = PermissionManager::new();
        m.request_permission("com.astra.foo", "process.execute", None::<String>);
        m.approve("com.astra.foo", "process.execute", None::<String>);
        assert!(m.is_effective("com.astra.foo", "process.execute"));
        m.revoke("com.astra.foo", "process.execute", None::<String>);
        assert!(!m.is_effective("com.astra.foo", "process.execute"));
        assert!(matches!(
            m.check("com.astra.foo", "process.execute"),
            PolicyDecision::Denied { .. }
        ));
        let revoked = m
            .audit()
            .entries_for_plugin("com.astra.foo")
            .iter()
            .any(|e| matches!(e.event, PermissionAuditEvent::Revoked));
        assert!(revoked);
    }

    #[test]
    fn undeclared_can_still_be_checked() {
        let m = PermissionManager::new();
        // 未声明权限的插件调用对应能力应被拒（§10.4 未声明权限不能调用）。
        assert!(matches!(
            m.check("com.astra.unknown", "network"),
            PolicyDecision::Denied {
                reason: "no permission grant"
            }
        ));
    }

    #[test]
    fn declared_not_approved_is_denied() {
        let mut m = PermissionManager::new();
        m.declare_permissions("com.astra.foo", ["fs.user.write"]);
        assert!(m.is_declared("com.astra.foo", "fs.user.write"));
        // 声明但未批准：不能使用。
        assert!(matches!(
            m.check("com.astra.foo", "fs.user.write"),
            PolicyDecision::Denied { .. }
        ));
    }

    #[test]
    fn shell_capability_mapping_matches_shell_builder_fields() {
        let m = PermissionManager::new();
        assert_eq!(
            m.shell_capability_for(Permission::Network),
            Some("network_hosts")
        );
        assert_eq!(
            m.shell_capability_for(Permission::FsUserRead),
            Some("fs.read_roots")
        );
        assert_eq!(
            m.shell_capability_for(Permission::StoragePlugin),
            Some("storage")
        );
        // 纯 Host API 能力在 Shell 侧无对应字段。
        assert_eq!(m.shell_capability_for(Permission::PluginInfo), None);
        assert_eq!(m.shell_capability_for(Permission::NotificationShow), None);
    }

    #[test]
    fn risk_levels() {
        assert_eq!(
            PermissionManager::permission_risk(Permission::PluginInfo),
            PermissionRisk::Low
        );
        assert_eq!(
            PermissionManager::permission_risk(Permission::ProcessExecute),
            PermissionRisk::Critical
        );
    }
}
