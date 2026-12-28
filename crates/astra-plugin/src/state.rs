//! 插件生命周期状态机（P2-04）与安装记录（P2-05）。
//!
//! 状态转换表严格来自 `实施规划.md` §5.1：
//! Discovered → Validated → PermissionPending → Approved → Installed → Loaded → Enabled
//! → Disabled → Unloaded，异常态 Rejected / Failed / Incompatible / Quarantined。
//! 禁止任意跃迁，每次转换记录原状态、目标状态、触发原因、时间与结果。

use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// 插件生命周期状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluginState {
    /// 已发现（扫描到插件目录/Manifest）。
    Discovered,
    /// Manifest 已通过校验（P2-03）。
    Validated,
    /// 等待用户授权权限（P3）。
    PermissionPending,
    /// 用户已批准权限。
    Approved,
    /// 已安装到本地（写入安装记录）。
    Installed,
    /// 插件代码/脚本已加载进运行时。
    Loaded,
    /// 插件已启用（可接受调用）。
    Enabled,
    /// 插件已禁用（暂时停止服务，保留状态）。
    Disabled,
    /// 插件已卸载（运行时资源释放）。
    Unloaded,
    /// 被拒绝（Manifest 非法或不兼容）。
    Rejected,
    /// 加载/执行失败。
    Failed,
    /// 版本不兼容。
    Incompatible,
    /// 被隔离（安全或稳定性原因）。
    Quarantined,
}

impl PluginState {
    /// 返回状态的人类可读名称。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Discovered => "discovered",
            Self::Validated => "validated",
            Self::PermissionPending => "permission-pending",
            Self::Approved => "approved",
            Self::Installed => "installed",
            Self::Loaded => "loaded",
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
            Self::Unloaded => "unloaded",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
            Self::Incompatible => "incompatible",
            Self::Quarantined => "quarantined",
        }
    }

    /// 是否为终止态（不再接受常规状态转换）。
    ///
    /// `Unloaded` 不是终止态：插件可被重新加载（`Unloaded → Loaded`）。
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Rejected | Self::Failed | Self::Incompatible | Self::Quarantined
        )
    }

    /// 是否为激活态（插件可提供服务）。
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Loaded | Self::Enabled)
    }
}

impl fmt::Display for PluginState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// 合法的状态转换表：(当前状态) -> [允许的目标状态]。
const TRANSITIONS: &[(PluginState, &[PluginState])] = &[
    (
        PluginState::Discovered,
        &[PluginState::Validated, PluginState::Rejected],
    ),
    (
        PluginState::Validated,
        &[
            PluginState::PermissionPending,
            PluginState::Rejected,
            PluginState::Incompatible,
        ],
    ),
    (
        PluginState::PermissionPending,
        &[PluginState::Approved, PluginState::Rejected],
    ),
    (
        PluginState::Approved,
        &[PluginState::Installed, PluginState::Rejected],
    ),
    (
        PluginState::Installed,
        &[
            PluginState::Loaded,
            PluginState::Rejected,
            PluginState::Failed,
        ],
    ),
    (
        PluginState::Loaded,
        &[
            PluginState::Enabled,
            PluginState::Failed,
            PluginState::Quarantined,
        ],
    ),
    (
        PluginState::Enabled,
        &[
            PluginState::Disabled,
            PluginState::Unloaded,
            PluginState::Failed,
            PluginState::Quarantined,
        ],
    ),
    (
        PluginState::Disabled,
        &[
            PluginState::Enabled,
            PluginState::Unloaded,
            PluginState::Failed,
        ],
    ),
    (
        PluginState::Unloaded,
        &[PluginState::Loaded, PluginState::Failed],
    ),
    // 终止态不允许常规转换（需人工/管理干预重置，不在此表中）。
];

/// 生命周期状态转换：校验并执行从 `from` 到 `to` 的转换。
///
/// 返回错误时不改变状态。`trigger` 记录触发原因（用于审计）。
pub fn transition(
    from: PluginState,
    to: PluginState,
    trigger: impl Into<String>,
) -> Result<StateTransitionRecord, PluginStateError> {
    if from == to {
        return Err(PluginStateError::NoChange);
    }
    let allowed = TRANSITIONS
        .iter()
        .find(|(s, _)| *s == from)
        .map(|(_, targets)| *targets)
        .unwrap_or(&[]);
    if !allowed.contains(&to) {
        return Err(PluginStateError::IllegalTransition { from, to });
    }
    Ok(StateTransitionRecord {
        from,
        to,
        trigger: trigger.into(),
        timestamp_millis: now_millis(),
        result: TransitionResult::Success,
        error: None,
    })
}

/// 记录一次状态转换的结果（失败时 `result = Failed` 并填入 `error`）。
pub fn record_transition(
    from: PluginState,
    to: PluginState,
    trigger: impl Into<String>,
    result: TransitionResult,
    error: Option<String>,
) -> Result<StateTransitionRecord, PluginStateError> {
    if from == to {
        return Err(PluginStateError::NoChange);
    }
    let allowed = TRANSITIONS
        .iter()
        .find(|(s, _)| *s == from)
        .map(|(_, targets)| *targets)
        .unwrap_or(&[]);
    if !allowed.contains(&to) {
        return Err(PluginStateError::IllegalTransition { from, to });
    }
    Ok(StateTransitionRecord {
        from,
        to,
        trigger: trigger.into(),
        timestamp_millis: now_millis(),
        result,
        error,
    })
}

/// 返回给定状态允许的下一状态列表。
pub fn allowed_next(from: PluginState) -> &'static [PluginState] {
    TRANSITIONS
        .iter()
        .find(|(s, _)| *s == from)
        .map(|(_, targets)| *targets)
        .unwrap_or(&[])
}

/// 状态转换记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateTransitionRecord {
    /// 转换前状态。
    pub from: PluginState,
    /// 转换后状态。
    pub to: PluginState,
    /// 触发原因（用于审计）。
    pub trigger: String,
    /// 转换发生的 UTC 毫秒时间戳。
    pub timestamp_millis: u64,
    /// 转换执行结果。
    pub result: TransitionResult,
    /// 失败时的错误信息（成功时为 None）。
    pub error: Option<String>,
}

/// 转换执行结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransitionResult {
    Success,
    Failed,
}

/// 插件安装记录（P2-05）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginInstallRecord {
    /// 插件唯一 ID。
    pub plugin_id: crate::id::PluginId,
    /// 插件版本。
    pub version: crate::version::PluginVersion,
    /// 安装来源（本地目录/URL/市场）。
    pub install_source: String,
    /// 安装路径。
    pub install_path: String,
    /// 安装时的 UTC 毫秒时间戳。
    pub installed_at_millis: u64,
    /// 是否启用。
    pub enabled: bool,
    /// 是否已授权权限。
    pub authorized: bool,
}

impl PluginInstallRecord {
    pub fn new(
        plugin_id: crate::id::PluginId,
        version: crate::version::PluginVersion,
        install_source: impl Into<String>,
        install_path: impl Into<String>,
    ) -> Self {
        Self {
            plugin_id,
            version,
            install_source: install_source.into(),
            install_path: install_path.into(),
            installed_at_millis: now_millis(),
            enabled: false,
            authorized: false,
        }
    }
}

/// 状态转换错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginStateError {
    NoChange,
    IllegalTransition { from: PluginState, to: PluginState },
}

impl fmt::Display for PluginStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoChange => write!(f, "state transition: no change"),
            Self::IllegalTransition { from, to } => {
                write!(f, "illegal transition from {} to {}", from, to)
            }
        }
    }
}

impl std::error::Error for PluginStateError {}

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
    fn legal_transition_chain() {
        let record = transition(
            PluginState::Discovered,
            PluginState::Validated,
            "manifest validated",
        )
        .expect("discovered -> validated");
        assert_eq!(record.from, PluginState::Discovered);
        assert_eq!(record.to, PluginState::Validated);
        assert_eq!(record.result, TransitionResult::Success);
        assert!(record.error.is_none());
    }

    #[test]
    fn illegal_transition_rejected() {
        let err = transition(PluginState::Discovered, PluginState::Enabled, "skip steps")
            .expect_err("discovered -> enabled must fail");
        assert!(matches!(err, PluginStateError::IllegalTransition { .. }));
    }

    #[test]
    fn no_change_rejected() {
        let err = transition(PluginState::Enabled, PluginState::Enabled, "noop")
            .expect_err("no change must fail");
        assert!(matches!(err, PluginStateError::NoChange));
    }

    #[test]
    fn terminal_states_have_no_outgoing() {
        for terminal in [
            PluginState::Rejected,
            PluginState::Failed,
            PluginState::Incompatible,
            PluginState::Quarantined,
        ] {
            assert!(terminal.is_terminal());
            assert!(allowed_next(terminal).is_empty());
        }
        // Unloaded 可被重新加载，不是终止态。
        assert!(!PluginState::Unloaded.is_terminal());
        assert!(allowed_next(PluginState::Unloaded).contains(&PluginState::Loaded));
    }

    #[test]
    fn enabled_can_disable_or_unload() {
        let next: Vec<PluginState> = allowed_next(PluginState::Enabled).to_vec();
        assert!(next.contains(&PluginState::Disabled));
        assert!(next.contains(&PluginState::Unloaded));
        assert!(!next.contains(&PluginState::Discovered));
    }

    #[test]
    fn record_failed_transition() {
        let record = record_transition(
            PluginState::Loaded,
            PluginState::Failed,
            "script panic",
            TransitionResult::Failed,
            Some("panic at plugin main".to_string()),
        )
        .expect("loaded -> failed");
        assert_eq!(record.result, TransitionResult::Failed);
        assert_eq!(record.error.as_deref(), Some("panic at plugin main"));
    }

    #[test]
    fn install_record_defaults_disabled() {
        let id = crate::id::PluginId::from_u64(1);
        let ver = crate::version::PluginVersion::parse("1.0.0").unwrap();
        let rec = PluginInstallRecord::new(id, ver, "local", "/plugins/foo");
        assert!(!rec.enabled);
        assert!(!rec.authorized);
        assert_eq!(rec.install_source, "local");
    }

    #[test]
    fn state_is_active_only_for_loaded_enabled() {
        assert!(PluginState::Loaded.is_active());
        assert!(PluginState::Enabled.is_active());
        assert!(!PluginState::Installed.is_active());
        assert!(!PluginState::Disabled.is_active());
    }
}
