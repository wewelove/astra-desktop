//! Shell 面板桥接（P5-02、P5-05）。
//!
//! 把 `astra-shell-ui` 的面板贡献与命令注册表组合为 Astra 侧的 UI 状态中心。
//! GPUI Dock 中面板 View 的实际挂载由 Shell 插件通过已验证的 `DockArea` API
//! 完成（P0-05）；本桥接负责插件身份绑定、生命周期推进与卸载清理，
//! 不依赖 GPUI 类型，也不虚构 Shell Dock 注册 API。

use std::collections::HashMap;

use astra_core::Id;
use astra_shell_ui::commands::{Keybinding, PluginCommand, PluginCommandRegistry};
use astra_shell_ui::contribution::{PanelContribution, PanelLocation, PanelState, PanelVisibility};
use astra_shell_ui::panel_registry::PanelRegistry;

/// Shell 面板桥接：面板注册表 + 插件命令注册表。
#[derive(Debug, Default)]
pub struct ShellPanelBridge {
    panels: PanelRegistry,
    commands: PluginCommandRegistry,
    /// 面板 ID -> 插件声明 ID（身份绑定的冗余索引，便于诊断）。
    panel_owner: HashMap<Id, String>,
}

impl ShellPanelBridge {
    /// 创建空的面板桥接。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个面板贡献（初始 `Registered`），绑定插件身份。
    pub fn register_panel(
        &mut self,
        panel_id: Id,
        plugin_id: impl Into<String>,
        display_name: impl Into<String>,
        location: PanelLocation,
    ) {
        let plugin_id = plugin_id.into();
        self.panel_owner.insert(panel_id, plugin_id.clone());
        self.panels.register(PanelContribution::new(
            panel_id,
            plugin_id,
            display_name,
            location,
        ));
    }

    /// 创建面板 View（状态推进到 `Created`）。
    pub fn create_panel(&mut self, panel_id: Id) -> Result<(), String> {
        self.panels.create(panel_id).map_err(|e| e.to_string())
    }

    /// 打开面板（状态推进到 `Opened`）。
    pub fn open_panel(&mut self, panel_id: Id) -> Result<(), String> {
        self.panels.open(panel_id).map_err(|e| e.to_string())
    }

    /// 关闭面板（状态推进到 `Closed`，保留元数据）。
    pub fn close_panel(&mut self, panel_id: Id) -> Result<(), String> {
        self.panels.close(panel_id).map_err(|e| e.to_string())
    }

    /// 插件禁用：停止其所有活动面板。
    pub fn disable_plugin(&mut self, plugin_id: &str) -> usize {
        self.panels.disable_plugin(plugin_id)
    }

    /// 插件卸载：移除所有面板与命令贡献，释放资源，返回清理的条目总数。
    pub fn unload_plugin(&mut self, plugin_id: &str) -> usize {
        let panels = self.panels.unload_plugin(plugin_id);
        let commands = self.commands.unregister_plugin(plugin_id);
        let ids: Vec<Id> = self
            .panel_owner
            .iter()
            .filter(|(_, owner)| owner.as_str() == plugin_id)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            self.panel_owner.remove(&id);
        }
        panels + commands
    }

    /// 注册插件命令（含权限要求）。
    pub fn register_command(
        &mut self,
        command_id: impl Into<String>,
        plugin_id: impl Into<String>,
        permission: impl Into<String>,
    ) -> Result<(), String> {
        self.commands
            .register_command(PluginCommand {
                command_id: command_id.into(),
                plugin_id: plugin_id.into(),
                permission: permission.into(),
            })
            .map_err(|e| e.to_string())
    }

    /// 绑定快捷键到命令。
    pub fn bind_key(
        &mut self,
        keys: impl Into<String>,
        command_id: impl Into<String>,
    ) -> Result<(), String> {
        self.commands
            .bind_key(Keybinding {
                keys: keys.into(),
                command_id: command_id.into(),
            })
            .map_err(|e| e.to_string())
    }

    /// 查询面板当前状态。
    pub fn panel_state(&self, panel_id: Id) -> Option<PanelState> {
        self.panels.get(panel_id).map(|p| p.state)
    }

    /// 设置面板可见性。
    pub fn set_visibility(
        &mut self,
        panel_id: Id,
        visibility: PanelVisibility,
    ) -> Result<(), String> {
        self.panels
            .set_visibility(panel_id, visibility)
            .map_err(|e| e.to_string())
    }

    /// 返回面板注册表只读引用（供持久化快照构建）。
    pub fn panels(&self) -> &PanelRegistry {
        &self.panels
    }

    /// 返回命令注册表只读引用。
    pub fn commands(&self) -> &PluginCommandRegistry {
        &self.commands
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_lifecycle_and_identity() {
        let mut bridge = ShellPanelBridge::new();
        bridge.register_panel(Id::from_u64(1), "com.astra.a", "A", PanelLocation::Right);
        assert_eq!(
            bridge.panel_state(Id::from_u64(1)),
            Some(PanelState::Registered)
        );
        bridge.create_panel(Id::from_u64(1)).unwrap();
        bridge.open_panel(Id::from_u64(1)).unwrap();
        assert_eq!(
            bridge.panel_state(Id::from_u64(1)),
            Some(PanelState::Opened)
        );
        bridge.close_panel(Id::from_u64(1)).unwrap();
        assert_eq!(
            bridge.panel_state(Id::from_u64(1)),
            Some(PanelState::Closed)
        );
    }

    #[test]
    fn disable_stops_plugin_panels() {
        let mut bridge = ShellPanelBridge::new();
        bridge.register_panel(Id::from_u64(1), "com.astra.a", "A", PanelLocation::Right);
        bridge.create_panel(Id::from_u64(1)).unwrap();
        assert_eq!(bridge.disable_plugin("com.astra.a"), 1);
        assert_eq!(
            bridge.panel_state(Id::from_u64(1)),
            Some(PanelState::Registered)
        );
    }

    #[test]
    fn unload_cleans_panels_and_commands() {
        let mut bridge = ShellPanelBridge::new();
        bridge.register_panel(Id::from_u64(1), "com.astra.a", "A", PanelLocation::Right);
        bridge
            .register_command("com.astra.a.open", "com.astra.a", "command.execute")
            .unwrap();
        bridge.bind_key("cmd-1", "com.astra.a.open").unwrap();
        assert_eq!(bridge.unload_plugin("com.astra.a"), 2);
        assert!(bridge.panels().all().is_empty());
        assert!(bridge.commands().command("com.astra.a.open").is_none());
        assert!(bridge.commands().command_for_key("cmd-1").is_none());
    }

    #[test]
    fn command_conflict_propagates() {
        let mut bridge = ShellPanelBridge::new();
        bridge
            .register_command("shared", "com.astra.a", "command.execute")
            .unwrap();
        assert!(
            bridge
                .register_command("shared", "com.astra.b", "command.execute")
                .is_err()
        );
    }
}
