//! 插件面板注册表与生命周期（P5-02、P5-05）。
//!
//! 管理面板贡献的注册、创建、更新、关闭、插件禁用/卸载与工作区恢复。
//! 面板与插件身份绑定：插件禁用后面板不再运行（状态移除活动态），
//! 卸载后释放面板资源（从注册表移除）。GPUI View 的实际挂载/卸载由
//! `adapters/ui-gpui` 根据本注册表状态执行，本 crate 不依赖 GPUI。

use std::collections::HashMap;

use astra_core::Id;
use serde_json::Value;

use crate::contribution::{PanelContribution, PanelState, PanelVisibility};

/// 面板注册表操作错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelRegistryError {
    /// 面板不存在。
    NotFound { panel_id: Id },
    /// 非法状态转换。
    IllegalTransition {
        panel_id: Id,
        from: PanelState,
        to: PanelState,
    },
}

impl std::fmt::Display for PanelRegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound { panel_id } => write!(f, "panel not found: {panel_id}"),
            Self::IllegalTransition { panel_id, from, to } => {
                write!(f, "illegal panel transition for {panel_id}: {from} -> {to}")
            }
        }
    }
}

/// 插件面板注册表。
#[derive(Debug, Default)]
pub struct PanelRegistry {
    panels: HashMap<Id, PanelContribution>,
}

impl PanelRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个面板贡献（初始 `Registered`）。
    pub fn register(&mut self, panel: PanelContribution) {
        self.panels.insert(panel.panel_id, panel);
    }

    /// 查询面板。
    pub fn get(&self, panel_id: Id) -> Option<&PanelContribution> {
        self.panels.get(&panel_id)
    }

    /// 返回所有面板贡献（按 ID 排序快照）。
    pub fn all(&self) -> Vec<PanelContribution> {
        let mut v: Vec<PanelContribution> = self.panels.values().cloned().collect();
        v.sort_by_key(|p| p.panel_id);
        v
    }

    /// 返回指定插件的所有面板 ID。
    pub fn panels_of(&self, plugin_id: &str) -> Vec<Id> {
        self.panels
            .values()
            .filter(|p| p.plugin_id == plugin_id)
            .map(|p| p.panel_id)
            .collect()
    }

    /// 将面板状态推进到 `Created`（创建 View）。
    pub fn create(&mut self, panel_id: Id) -> Result<(), PanelRegistryError> {
        self.transition(panel_id, PanelState::Created, &[PanelState::Registered])
    }

    /// 将面板状态推进到 `Opened`（打开/可见）。
    pub fn open(&mut self, panel_id: Id) -> Result<(), PanelRegistryError> {
        self.transition(
            panel_id,
            PanelState::Opened,
            &[PanelState::Created, PanelState::Closed],
        )
    }

    /// 关闭面板（状态变为 `Closed`，保留元数据）。
    pub fn close(&mut self, panel_id: Id) -> Result<(), PanelRegistryError> {
        self.transition(
            panel_id,
            PanelState::Closed,
            &[PanelState::Created, PanelState::Opened],
        )
    }

    /// 更新面板的用户可配置状态。
    pub fn update_user_state(
        &mut self,
        panel_id: Id,
        state: Value,
    ) -> Result<(), PanelRegistryError> {
        let panel = self
            .panels
            .get_mut(&panel_id)
            .ok_or(PanelRegistryError::NotFound { panel_id })?;
        panel.user_state = state;
        Ok(())
    }

    /// 设置可见性。
    pub fn set_visibility(
        &mut self,
        panel_id: Id,
        visibility: PanelVisibility,
    ) -> Result<(), PanelRegistryError> {
        let panel = self
            .panels
            .get_mut(&panel_id)
            .ok_or(PanelRegistryError::NotFound { panel_id })?;
        panel.visibility = visibility;
        Ok(())
    }

    /// 插件禁用：其所有活动面板停止工作（状态回到 `Registered`，不可活动）。
    pub fn disable_plugin(&mut self, plugin_id: &str) -> usize {
        let mut count = 0;
        for panel in self
            .panels
            .values_mut()
            .filter(|p| p.plugin_id == plugin_id)
        {
            if panel.state.is_active_state() {
                panel.state = PanelState::Registered;
                count += 1;
            }
        }
        count
    }

    /// 插件卸载：移除其所有面板（释放资源），返回移除数量。
    pub fn unload_plugin(&mut self, plugin_id: &str) -> usize {
        let ids: Vec<Id> = self.panels_of(plugin_id);
        for id in &ids {
            self.panels.remove(id);
        }
        ids.len()
    }

    fn transition(
        &mut self,
        panel_id: Id,
        to: PanelState,
        allowed: &[PanelState],
    ) -> Result<(), PanelRegistryError> {
        let panel = self
            .panels
            .get_mut(&panel_id)
            .ok_or(PanelRegistryError::NotFound { panel_id })?;
        if !allowed.contains(&panel.state) {
            return Err(PanelRegistryError::IllegalTransition {
                panel_id,
                from: panel.state,
                to,
            });
        }
        panel.state = to;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contribution::PanelLocation;

    fn panel(id: u64, plugin: &str) -> PanelContribution {
        PanelContribution::new(Id::from_u64(id), plugin, "Test", PanelLocation::Right)
    }

    #[test]
    fn lifecycle_register_create_open_close() {
        let mut reg = PanelRegistry::new();
        reg.register(panel(1, "com.astra.a"));
        reg.create(Id::from_u64(1)).expect("create");
        assert_eq!(reg.get(Id::from_u64(1)).unwrap().state, PanelState::Created);
        reg.open(Id::from_u64(1)).expect("open");
        assert_eq!(reg.get(Id::from_u64(1)).unwrap().state, PanelState::Opened);
        reg.close(Id::from_u64(1)).expect("close");
        assert_eq!(reg.get(Id::from_u64(1)).unwrap().state, PanelState::Closed);
    }

    #[test]
    fn illegal_transition_rejected() {
        let mut reg = PanelRegistry::new();
        reg.register(panel(1, "com.astra.a"));
        let err = reg.open(Id::from_u64(1)).expect_err("open before create");
        assert!(matches!(err, PanelRegistryError::IllegalTransition { .. }));
    }

    #[test]
    fn disable_plugin_stops_active_panels() {
        let mut reg = PanelRegistry::new();
        reg.register(panel(1, "com.astra.a"));
        reg.register(panel(2, "com.astra.b"));
        reg.create(Id::from_u64(1)).unwrap();
        reg.create(Id::from_u64(2)).unwrap();
        assert_eq!(reg.disable_plugin("com.astra.a"), 1);
        assert!(!reg.get(Id::from_u64(1)).unwrap().is_active());
        assert!(reg.get(Id::from_u64(2)).unwrap().is_active());
    }

    #[test]
    fn unload_plugin_removes_all_its_panels() {
        let mut reg = PanelRegistry::new();
        reg.register(panel(1, "com.astra.a"));
        reg.register(panel(2, "com.astra.a"));
        reg.register(panel(3, "com.astra.b"));
        assert_eq!(reg.unload_plugin("com.astra.a"), 2);
        assert_eq!(reg.all().len(), 1);
    }

    #[test]
    fn user_state_update_and_visibility() {
        let mut reg = PanelRegistry::new();
        reg.register(panel(1, "com.astra.a"));
        reg.update_user_state(Id::from_u64(1), serde_json::json!({"x": 1}))
            .unwrap();
        reg.set_visibility(Id::from_u64(1), PanelVisibility::Hidden)
            .unwrap();
        let p = reg.get(Id::from_u64(1)).unwrap();
        assert_eq!(p.user_state, serde_json::json!({"x": 1}));
        assert_eq!(p.visibility, PanelVisibility::Hidden);
    }
}
