//! P3-08 权限管理 UI（UI Adapter 层，GPUI Kit 组件）。
//!
//! 职责（实施规划.md §10.2 P3-08）：
//! - 插件权限申请展示、权限说明、风险提示。
//! - 授权（批准）与拒绝。
//! - 已授权权限查看与撤销。
//!
//! 所有授权/撤销/审计均由 `astra-plugin-permissions::PermissionManager` 执行，
//! UI 只做展示与事件转发，不硬编码任何权限判定（§16.3）。

use crate::shell::capability_bridge::{CapabilityScope, apply_shell_capabilities};
use astra_plugin_permissions::{
    PermissionDisplay, PermissionDisplayStatus, PermissionManager, all_permission_displays,
};
use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::*;

/// 权限变更时的 Shell Capability 同步配置（无 trait object，避免重型宏展开）。
#[derive(Clone, Debug, Default)]
pub struct CapabilitySync {
    /// 授权范围（目录/命令/主机白名单）。
    pub scope: CapabilityScope,
}

/// 权限 UI 视图状态。
pub struct PermissionsView {
    plugin_id: String,
    manager: PermissionManager,
    status_message: String,
    capability_sync: Option<CapabilitySync>,
}

impl PermissionsView {
    /// 为指定插件创建权限管理视图（仅展示其已声明权限）。
    pub fn new(plugin_id: impl Into<String>, manager: PermissionManager) -> Self {
        Self::with_capability_sync(plugin_id, manager, None)
    }

    /// 创建视图并注册 Shell Capability 同步配置。
    pub fn with_capability_sync(
        plugin_id: impl Into<String>,
        manager: PermissionManager,
        capability_sync: Option<CapabilitySync>,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            manager,
            status_message: "选择权限操作以更新授权".to_string(),
            capability_sync,
        }
    }

    /// 返回当前插件 ID。
    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    /// 返回权限管理器只读引用（供测试与诊断）。
    pub fn manager(&self) -> &PermissionManager {
        &self.manager
    }

    /// 返回状态提示文本。
    pub fn status_message(&self) -> &str {
        &self.status_message
    }

    fn notify_change(&mut self) {
        if let Some(sync) = self.capability_sync.as_ref() {
            apply_shell_capabilities(&self.manager, &self.plugin_id, &sync.scope);
        }
    }

    /// 批准某个能力（记录审计）。
    pub fn approve(&mut self, capability: &str) {
        self.manager
            .approve(&self.plugin_id, capability, None::<String>);
        self.status_message = format!("已批准 {capability}");
        self.notify_change();
    }

    /// 拒绝某个能力（记录审计）。
    pub fn deny(&mut self, capability: &str) {
        self.manager
            .deny(&self.plugin_id, capability, None::<String>);
        self.status_message = format!("已拒绝 {capability}");
        self.notify_change();
    }

    /// 撤销某个能力（记录审计）。
    pub fn revoke(&mut self, capability: &str) {
        self.manager
            .revoke(&self.plugin_id, capability, None::<String>);
        self.status_message = format!("已撤销 {capability}");
        self.notify_change();
    }

    /// 返回当前展示的权限列表（含风险与状态）。
    fn displays(&self) -> Vec<PermissionDisplay> {
        all_permission_displays(&self.manager, &self.plugin_id)
    }
}

impl Render for PermissionsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 捕获自身实体句柄，供按钮回调更新状态（回调收到 &mut App）。
        let this = cx.entity();
        let mut column = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .child(Label::new(format!("权限管理 — {}", self.plugin_id)))
            .child(Label::new(self.status_message.clone()));

        for display in self.displays() {
            let capability = display.capability.clone();
            let approve_cap = capability.clone();
            let deny_cap = capability.clone();
            let revoke_cap = capability.clone();
            let approve_entity = this.clone();
            let deny_entity = this.clone();
            let revoke_entity = this.clone();
            let show_actions = display.status == PermissionDisplayStatus::Pending;
            let show_revoke = display.status == PermissionDisplayStatus::Approved;
            let mut row = div()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .child(Label::new(format!(
                    "{} [{}] — {}",
                    display.capability, display.risk, display.status
                )))
                .child(Label::new(display.risk_hint));
            if show_actions {
                row = row.child(
                    Button::new(SharedString::from(format!("approve-{}", capability)))
                        .label("批准")
                        .on_click(move |_, _, app| {
                            approve_entity.update(app, |view, _cx| {
                                view.approve(&approve_cap);
                            });
                        }),
                );
                row = row.child(
                    Button::new(SharedString::from(format!("deny-{}", capability)))
                        .label("拒绝")
                        .on_click(move |_, _, app| {
                            deny_entity.update(app, |view, _cx| {
                                view.deny(&deny_cap);
                            });
                        }),
                );
            }
            if show_revoke {
                row = row.child(
                    Button::new(SharedString::from(format!("revoke-{}", capability)))
                        .label("撤销")
                        .on_click(move |_, _, app| {
                            revoke_entity.update(app, |view, _cx| {
                                view.revoke(&revoke_cap);
                            });
                        }),
                );
            }
            column = column.child(row);
        }
        column
    }
}
