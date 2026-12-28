//! 策略检查引擎（P3-04）。
//!
//! 统一权限检查入口。所有 Host API 在执行前必须经过此处授权检查；
//! 不允许通过 HostModule 绕过授权（§10.4）。

use std::collections::HashMap;
use std::fmt;

use crate::grant::PermissionGrant;
use crate::permission::Permission;

/// 策略检查决策。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyDecision {
    /// 允许调用。
    Allowed,
    /// 拒绝调用，携带拒绝原因。
    Denied {
        /// 拒绝原因（如 "no permission grant"）。
        reason: &'static str,
    },
}

/// 插件权限策略：按 (plugin_id, capability) 维护授权记录。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PermissionPolicy {
    /// (plugin_id, capability) -> 授权记录。
    grants: HashMap<(String, String), PermissionGrant>,
    /// 当前策略版本。
    policy_version: u32,
}

impl PermissionPolicy {
    /// 创建策略引擎。
    pub fn new() -> Self {
        Self::default()
    }

    /// 返回当前策略版本。
    pub const fn policy_version(&self) -> u32 {
        self.policy_version
    }

    /// 返回所有授权记录的快照。
    pub fn grants(&self) -> Vec<PermissionGrant> {
        let mut v: Vec<PermissionGrant> = self.grants.values().cloned().collect();
        v.sort_by(|a, b| {
            a.plugin_id
                .cmp(&b.plugin_id)
                .then(a.capability.cmp(&b.capability))
        });
        v
    }

    /// 返回指定插件当前生效的能力列表。
    pub fn effective_capabilities(&self, plugin_id: &str) -> Vec<String> {
        self.grants
            .iter()
            .filter(|((pid, _), g)| pid == plugin_id && g.is_effective() && !g.is_expired())
            .map(|((_, cap), _)| cap.clone())
            .collect()
    }

    /// 检查插件是否被允许使用指定能力。
    ///
    /// 生效条件：存在授权记录、决策为 Approved、未过期、未撤销。
    pub fn check(&self, plugin_id: &str, capability: &str) -> PolicyDecision {
        let grant = match self
            .grants
            .get(&(plugin_id.to_string(), capability.to_string()))
        {
            Some(g) => g,
            None => {
                return PolicyDecision::Denied {
                    reason: "no permission grant",
                };
            }
        };
        if !grant.is_effective() {
            return PolicyDecision::Denied {
                reason: "permission not approved",
            };
        }
        if grant.is_expired() {
            return PolicyDecision::Denied {
                reason: "permission expired",
            };
        }
        PolicyDecision::Allowed
    }

    /// 检查插件是否被允许使用指定 `Permission`。
    pub fn check_permission(&self, plugin_id: &str, permission: Permission) -> PolicyDecision {
        self.check(plugin_id, permission.capability())
    }

    /// 记录/更新一条授权（用户或系统决策）。`grant` 为新决策。
    pub fn record_grant(&mut self, grant: PermissionGrant) {
        let key = (grant.plugin_id.clone(), grant.capability.clone());
        self.grants.insert(key, grant);
    }

    /// 撤销插件对某能力的授权（P3-06）。
    pub fn revoke(&mut self, plugin_id: &str, capability: &str) {
        if let Some(g) = self
            .grants
            .get_mut(&(plugin_id.to_string(), capability.to_string()))
        {
            g.revoke(None);
        }
    }

    /// 批量记录授权（如从持久化恢复）。
    pub fn record_grants(&mut self, grants: Vec<PermissionGrant>) {
        for g in grants {
            self.record_grant(g);
        }
    }

    /// 提升策略版本（策略变更后，上层应重新审查已授权权限）。
    pub fn bump_policy_version(&mut self) {
        self.policy_version = self.policy_version.saturating_add(1);
    }
}

impl fmt::Display for PolicyDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Allowed => f.write_str("allowed"),
            Self::Denied { reason } => write!(f, "denied: {reason}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> PermissionPolicy {
        PermissionPolicy::new()
    }

    #[test]
    fn no_grant_is_denied() {
        let p = policy();
        assert!(matches!(
            p.check("com.astra.foo", "workspace.write"),
            PolicyDecision::Denied {
                reason: "no permission grant"
            }
        ));
    }

    #[test]
    fn approved_is_allowed() {
        let mut p = policy();
        let mut g = PermissionGrant::pending("com.astra.foo", "workspace.write", 1);
        g.approve(None);
        p.record_grant(g);
        assert!(matches!(
            p.check("com.astra.foo", "workspace.write"),
            PolicyDecision::Allowed
        ));
    }

    #[test]
    fn denied_is_rejected() {
        let mut p = policy();
        let mut g = PermissionGrant::pending("com.astra.foo", "network", 1);
        g.deny(None);
        p.record_grant(g);
        assert!(matches!(
            p.check("com.astra.foo", "network"),
            PolicyDecision::Denied {
                reason: "permission not approved"
            }
        ));
    }

    #[test]
    fn revoked_is_rejected() {
        let mut p = policy();
        let mut g = PermissionGrant::pending("com.astra.foo", "process.execute", 1);
        g.approve(None);
        p.record_grant(g);
        assert!(matches!(
            p.check("com.astra.foo", "process.execute"),
            PolicyDecision::Allowed
        ));
        p.revoke("com.astra.foo", "process.execute");
        assert!(matches!(
            p.check("com.astra.foo", "process.execute"),
            PolicyDecision::Denied {
                reason: "permission not approved"
            }
        ));
    }

    #[test]
    fn pending_is_rejected() {
        let mut p = policy();
        p.record_grant(PermissionGrant::pending(
            "com.astra.foo",
            "clipboard.read",
            1,
        ));
        assert!(matches!(
            p.check("com.astra.foo", "clipboard.read"),
            PolicyDecision::Denied {
                reason: "permission not approved"
            }
        ));
    }

    #[test]
    fn effective_capabilities() {
        let mut p = policy();
        let mut g1 = PermissionGrant::pending("com.astra.foo", "workspace.read", 1);
        g1.approve(None);
        let mut g2 = PermissionGrant::pending("com.astra.foo", "workspace.write", 1);
        g2.deny(None);
        p.record_grant(g1);
        p.record_grant(g2);
        let caps = p.effective_capabilities("com.astra.foo");
        assert_eq!(caps, vec!["workspace.read".to_string()]);
    }

    #[test]
    fn check_permission_enum() {
        let mut p = policy();
        let mut g = PermissionGrant::pending("com.astra.foo", "plugin.info", 1);
        g.approve(None);
        p.record_grant(g);
        assert!(matches!(
            p.check_permission("com.astra.foo", Permission::PluginInfo),
            PolicyDecision::Allowed
        ));
    }
}
