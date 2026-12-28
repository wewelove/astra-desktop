//! 插件 UI 贡献协议（P5-01）。
//!
//! 定义 Astra 自己的 UI Contribution DTO，不依赖 GPUI 类型。首期只支持
//! Dock Panel：面板元数据、位置、可见性、状态。不支持完整自定义窗口、
//! 任意全局布局替换或任意 UI 组件注入（§12.2 P5-01）。

use astra_core::Id;
use serde::{Deserialize, Serialize};

/// Dock 面板位置（与 GPUI Dock 的 DockArea 对齐，但不依赖 GPUI 类型）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PanelLocation {
    Left,
    Right,
    Bottom,
    Center,
}

impl std::fmt::Display for PanelLocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Left => f.write_str("left"),
            Self::Right => f.write_str("right"),
            Self::Bottom => f.write_str("bottom"),
            Self::Center => f.write_str("center"),
        }
    }
}

/// 面板可见性。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelVisibility {
    /// 可见（默认）。
    Visible,
    /// 隐藏（保留状态）。
    Hidden,
}

/// 面板运行时状态（Astra 自己的状态，非 GPUI Dock 内部状态）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelState {
    /// 已注册，未创建。
    Registered,
    /// 已创建（View 已挂载）。
    Created,
    /// 已打开（可见）。
    Opened,
    /// 已关闭（保留元数据）。
    Closed,
}

impl PanelState {
    /// 返回该状态是否表示面板正在运行（已创建或已打开）。
    pub const fn is_active_state(self) -> bool {
        matches!(self, Self::Created | Self::Opened)
    }
}

impl std::fmt::Display for PanelState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Registered => f.write_str("registered"),
            Self::Created => f.write_str("created"),
            Self::Opened => f.write_str("opened"),
            Self::Closed => f.write_str("closed"),
        }
    }
}

/// 插件面板贡献 DTO。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelContribution {
    /// 稳定面板 ID（进程内唯一）。
    pub panel_id: Id,
    /// 拥有该面板的插件声明 ID（如 `com.astra.foo`），用于身份绑定与卸载清理。
    pub plugin_id: String,
    /// 面板显示名称。
    pub display_name: String,
    /// Dock 位置。
    pub location: PanelLocation,
    /// 可见性。
    pub visibility: PanelVisibility,
    /// 当前面板状态。
    pub state: PanelState,
    /// 用户可配置状态（纯 JSON，由插件或用户持久化）。
    #[serde(default)]
    pub user_state: serde_json::Value,
}

impl PanelContribution {
    /// 创建一个处于 `Registered` 状态的面板贡献。
    pub fn new(
        panel_id: Id,
        plugin_id: impl Into<String>,
        display_name: impl Into<String>,
        location: PanelLocation,
    ) -> Self {
        Self {
            panel_id,
            plugin_id: plugin_id.into(),
            display_name: display_name.into(),
            location,
            visibility: PanelVisibility::Visible,
            state: PanelState::Registered,
            user_state: serde_json::Value::Null,
        }
    }

    /// 返回面板是否处于活动状态（已创建且可见）。
    pub const fn is_active(&self) -> bool {
        matches!(self.state, PanelState::Created | PanelState::Opened)
            && matches!(self.visibility, PanelVisibility::Visible)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel() -> PanelContribution {
        PanelContribution::new(
            Id::from_u64(1),
            "com.astra.foo",
            "Foo Panel",
            PanelLocation::Right,
        )
    }

    #[test]
    fn new_panel_starts_registered_and_visible() {
        let p = panel();
        assert_eq!(p.state, PanelState::Registered);
        assert_eq!(p.visibility, PanelVisibility::Visible);
        assert!(!p.is_active());
    }

    #[test]
    fn active_only_when_created_or_opened_and_visible() {
        let mut p = panel();
        p.state = PanelState::Created;
        assert!(p.is_active());
        p.visibility = PanelVisibility::Hidden;
        assert!(!p.is_active());
    }

    #[test]
    fn dto_roundtrips_through_json() {
        let p = panel();
        let json = serde_json::to_string(&p).unwrap();
        let back: PanelContribution = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn location_display() {
        assert_eq!(PanelLocation::Left.to_string(), "left");
        assert_eq!(PanelLocation::Bottom.to_string(), "bottom");
    }
}
