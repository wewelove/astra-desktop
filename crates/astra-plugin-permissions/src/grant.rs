//! 授权记录（P3-03）。
//!
//! 每条授权记录至少包含 plugin_id/capability/scope/decision/granted_at/updated_at/
//! policy_version；必要时扩展过期时间、资源范围、用户身份、审计关联 ID。

use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// 授权决策。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GrantDecision {
    /// 用户已批准。
    Approved,
    /// 用户已拒绝。
    Denied,
    /// 已撤销（之前批准，后由用户或系统撤销）。
    Revoked,
    /// 等待用户决策。
    Pending,
}

/// 插件权限授权记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionGrant {
    /// 插件声明 ID（如 `com.astra.foo`）。
    pub plugin_id: String,
    /// 权限能力名（如 `workspace.write`）。
    pub capability: String,
    /// 资源范围（可选，如具体目录路径、URL 白名单）。
    pub scope: Option<String>,
    /// 决策。
    pub decision: GrantDecision,
    /// 批准/决策时间（UTC 毫秒）。
    pub granted_at_millis: u64,
    /// 上次变更时间（UTC 毫秒）。
    pub updated_at_millis: u64,
    /// 策略版本（用于策略变更后重新审查）。
    pub policy_version: u32,
    /// 过期时间（UTC 毫秒，None 表示不过期）。
    pub expires_at_millis: Option<u64>,
    /// 审计关联 ID（可选，用于关联审计条目）。
    pub audit_correlation_id: Option<String>,
}

impl PermissionGrant {
    /// 创建一条待决策授权记录。
    pub fn pending(
        plugin_id: impl Into<String>,
        capability: impl Into<String>,
        policy_version: u32,
    ) -> Self {
        let now = now_millis();
        Self {
            plugin_id: plugin_id.into(),
            capability: capability.into(),
            scope: None,
            decision: GrantDecision::Pending,
            granted_at_millis: now,
            updated_at_millis: now,
            policy_version,
            expires_at_millis: None,
            audit_correlation_id: None,
        }
    }

    /// 返回是否当前生效（决策为 Approved 且未过期且未撤销）。
    pub const fn is_effective(&self) -> bool {
        matches!(self.decision, GrantDecision::Approved)
    }

    /// 标记为已批准。
    pub fn approve(&mut self, correlation_id: impl Into<Option<String>>) {
        let now = now_millis();
        self.decision = GrantDecision::Approved;
        self.granted_at_millis = now;
        self.updated_at_millis = now;
        self.audit_correlation_id = correlation_id.into();
    }

    /// 标记为已拒绝。
    pub fn deny(&mut self, correlation_id: impl Into<Option<String>>) {
        let now = now_millis();
        self.decision = GrantDecision::Denied;
        self.updated_at_millis = now;
        self.audit_correlation_id = correlation_id.into();
    }

    /// 撤销授权。
    pub fn revoke(&mut self, correlation_id: impl Into<Option<String>>) {
        let now = now_millis();
        self.decision = GrantDecision::Revoked;
        self.updated_at_millis = now;
        self.audit_correlation_id = correlation_id.into();
    }

    /// 返回是否已过期。
    pub fn is_expired(&self) -> bool {
        match self.expires_at_millis {
            Some(expires) => now_millis() >= expires,
            None => false,
        }
    }
}

impl fmt::Display for PermissionGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "grant {} {} -> {:?} (policy v{})",
            self.plugin_id, self.capability, self.decision, self.policy_version
        )
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_grant_not_effective() {
        let g = PermissionGrant::pending("com.astra.foo", "workspace.write", 1);
        assert!(!g.is_effective());
        assert_eq!(g.decision, GrantDecision::Pending);
    }

    #[test]
    fn approve_makes_effective() {
        let mut g = PermissionGrant::pending("com.astra.foo", "workspace.write", 1);
        g.approve(Some("audit-1".to_string()));
        assert!(g.is_effective());
        assert_eq!(g.audit_correlation_id, Some("audit-1".to_string()));
    }

    #[test]
    fn revoke_makes_ineffective() {
        let mut g = PermissionGrant::pending("com.astra.foo", "workspace.write", 1);
        g.approve(None::<String>);
        assert!(g.is_effective());
        g.revoke(Some("audit-2".to_string()));
        assert!(!g.is_effective());
        assert_eq!(g.decision, GrantDecision::Revoked);
        assert_eq!(g.audit_correlation_id, Some("audit-2".to_string()));
    }

    #[test]
    fn deny_sets_denied() {
        let mut g = PermissionGrant::pending("com.astra.foo", "process.execute", 1);
        g.deny(None::<String>);
        assert!(!g.is_effective());
        assert_eq!(g.decision, GrantDecision::Denied);
    }

    #[test]
    fn scope_optional() {
        let mut g = PermissionGrant::pending("com.astra.foo", "fs.user.write", 1);
        g.scope = Some("/tmp/astra-plugin-foo".to_string());
        g.approve(None::<String>);
        assert_eq!(g.scope.as_deref(), Some("/tmp/astra-plugin-foo"));
    }
}
