//! 权限审计（P3-07）。
//!
//! 记录：权限申请、批准、拒绝、撤销、检查失败、高风险调用。

use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// 审计事件类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PermissionAuditEvent {
    /// 插件申请权限。
    Applied,
    /// 用户批准权限。
    Approved,
    /// 用户拒绝权限。
    Denied,
    /// 权限被撤销。
    Revoked,
    /// 策略检查失败（未授权调用被拒）。
    CheckFailed,
    /// 高风险能力调用。
    HighRiskInvoke,
}

/// 单条权限审计记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionAuditEntry {
    /// UTC 毫秒时间戳。
    pub timestamp_millis: u64,
    /// 插件声明 ID。
    pub plugin_id: String,
    /// 权限能力名。
    pub capability: String,
    /// 事件类型。
    pub event: PermissionAuditEvent,
    /// 检查/决策结果（可选）。
    pub decision: Option<String>,
    /// 审计关联 ID（可选，用于关联授权记录）。
    pub correlation_id: Option<String>,
    /// 补充说明（可选）。
    pub detail: Option<String>,
}

/// 权限审计日志（内存保留，上层可持久化到文件）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PermissionAudit {
    entries: Vec<PermissionAuditEntry>,
}

impl PermissionAudit {
    /// 创建空审计日志。
    pub fn new() -> Self {
        Self::default()
    }

    /// 返回条目总数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 返回所有条目的快照（按时间先后）。
    pub fn entries(&self) -> Vec<PermissionAuditEntry> {
        self.entries.clone()
    }

    /// 返回指定插件的审计条目（按时间先后）。
    pub fn entries_for_plugin(&self, plugin_id: &str) -> Vec<PermissionAuditEntry> {
        self.entries
            .iter()
            .filter(|e| e.plugin_id == plugin_id)
            .cloned()
            .collect()
    }

    /// 记录一条审计条目。
    pub fn record(
        &mut self,
        plugin_id: impl Into<String>,
        capability: impl Into<String>,
        event: PermissionAuditEvent,
        decision: impl Into<Option<String>>,
        correlation_id: impl Into<Option<String>>,
        detail: impl Into<Option<String>>,
    ) {
        self.entries.push(PermissionAuditEntry {
            timestamp_millis: now_millis(),
            plugin_id: plugin_id.into(),
            capability: capability.into(),
            event,
            decision: decision.into(),
            correlation_id: correlation_id.into(),
            detail: detail.into(),
        });
    }

    /// 便捷：记录权限申请。
    pub fn record_applied(
        &mut self,
        plugin_id: impl Into<String>,
        capability: impl Into<String>,
        correlation_id: impl Into<Option<String>>,
    ) {
        self.record(
            plugin_id,
            capability,
            PermissionAuditEvent::Applied,
            None::<String>,
            correlation_id,
            None::<String>,
        );
    }

    /// 便捷：记录高风险调用（如子进程执行）。
    pub fn record_high_risk_invoke(
        &mut self,
        plugin_id: impl Into<String>,
        capability: impl Into<String>,
        detail: impl Into<Option<String>>,
    ) {
        self.record(
            plugin_id,
            capability,
            PermissionAuditEvent::HighRiskInvoke,
            Some("allowed".to_string()),
            None::<String>,
            detail,
        );
    }
}

impl fmt::Display for PermissionAuditEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Applied => f.write_str("applied"),
            Self::Approved => f.write_str("approved"),
            Self::Denied => f.write_str("denied"),
            Self::Revoked => f.write_str("revoked"),
            Self::CheckFailed => f.write_str("check_failed"),
            Self::HighRiskInvoke => f.write_str("high_risk_invoke"),
        }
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
    fn record_and_query() {
        let mut a = PermissionAudit::new();
        a.record_applied("com.astra.foo", "network", Some("corr-1".to_string()));
        a.record_high_risk_invoke(
            "com.astra.foo",
            "process.execute",
            Some("run calc".to_string()),
        );
        a.record(
            "com.astra.bar",
            "workspace.write",
            PermissionAuditEvent::CheckFailed,
            Some("denied".to_string()),
            None::<String>,
            Some("missing grant".to_string()),
        );

        assert_eq!(a.len(), 3);
        let foo = a.entries_for_plugin("com.astra.foo");
        assert_eq!(foo.len(), 2);
        assert_eq!(foo[0].event, PermissionAuditEvent::Applied);
        assert_eq!(foo[0].correlation_id, Some("corr-1".to_string()));
        assert_eq!(foo[1].event, PermissionAuditEvent::HighRiskInvoke);
        let bar = a.entries_for_plugin("com.astra.bar");
        assert_eq!(bar.len(), 1);
        assert_eq!(bar[0].event, PermissionAuditEvent::CheckFailed);
    }

    #[test]
    fn empty_audit() {
        let a = PermissionAudit::new();
        assert!(a.is_empty());
        assert_eq!(a.len(), 0);
        assert!(a.entries_for_plugin("com.astra.none").is_empty());
    }
}
