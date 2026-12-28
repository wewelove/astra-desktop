//! Astra Desktop 工作区模型。
//!
//! 提供 Astra Workspace DTO 与基础布局节点模型（Split/Tabs），支持创建、
//! 加载、保存、激活。持久化用独立的 Astra Workspace Mapper（与 GPUI Dock
//! 内部状态解耦），不追求复杂的 Dock 拖拽交互（§8.2 P1-08）。

use std::collections::HashMap;
use std::path::Path;

use astra_core::{AstraError, ErrorCategory, ErrorCode, Id};
use serde::{Deserialize, Serialize};

const WORKSPACE_FORMAT_VERSION: u32 = 1;

fn workspace_error(
    number: u16,
    user_message: impl Into<String>,
    diagnostic: impl Into<String>,
) -> AstraError {
    AstraError::new(
        ErrorCode::new(ErrorCategory::Workspace, number),
        user_message,
        diagnostic,
    )
}

/// 工作区布局节点：Split（容器）或 Tabs（叶，持 panel 列表）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LayoutNode {
    /// 分割容器，`id` 为节点 ID，`children` 为子节点。
    Split {
        /// 节点 ID。
        id: Id,
        /// 子节点列表。
        children: Vec<LayoutNode>,
    },
    /// 标签页容器，`id` 为节点 ID，`panel_ids` 为面板 ID 列表，`active_index` 为激活索引。
    Tabs {
        /// 节点 ID。
        id: Id,
        /// 面板 ID 列表。
        panel_ids: Vec<Id>,
        /// 激活面板的索引。
        active_index: usize,
    },
}

/// 工作区布局：根节点 + 面板状态快照。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceLayout {
    root: LayoutNode,
    /// panel_id -> 面板显示名称（持久化时的轻量元数据，供 UI 恢复标签）。
    panels: HashMap<Id, String>,
}

impl WorkspaceLayout {
    /// 返回面板显示名称的只读引用。
    pub fn panels(&self) -> &HashMap<Id, String> {
        &self.panels
    }
}

/// Astra 工作区 DTO：工作区标识、名称、布局、激活状态。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    id: Id,
    name: String,
    layout: WorkspaceLayout,
    active: bool,
    version: u32,
}

impl Workspace {
    /// 创建一个默认布局的工作区。
    pub fn new(id: Id, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            layout: WorkspaceLayout {
                root: LayoutNode::Tabs {
                    id,
                    panel_ids: Vec::new(),
                    active_index: 0,
                },
                panels: HashMap::new(),
            },
            active: false,
            version: WORKSPACE_FORMAT_VERSION,
        }
    }

    /// 返回工作区 ID。
    pub fn id(&self) -> Id {
        self.id
    }

    /// 返回工作区名称。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 返回布局。
    pub fn layout(&self) -> &WorkspaceLayout {
        &self.layout
    }

    /// 返回面板数量（供测试/诊断使用）。
    pub fn panel_count(&self) -> usize {
        self.layout.panels.len()
    }

    /// 返回是否为当前激活的工作区。
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// 返回格式版本。
    pub fn version(&self) -> u32 {
        self.version
    }

    /// 激活该工作区。
    pub fn activate(&mut self) {
        self.active = true;
    }

    /// 停用该工作区。
    pub fn deactivate(&mut self) {
        self.active = false;
    }

    /// 向根 Tabs 节点追加一个面板。
    pub fn add_panel(
        &mut self,
        panel_id: Id,
        display_name: impl Into<String>,
    ) -> Result<(), AstraError> {
        match &mut self.layout.root {
            LayoutNode::Tabs { panel_ids, .. } => {
                panel_ids.push(panel_id);
                self.layout.panels.insert(panel_id, display_name.into());
                Ok(())
            }
            _ => Err(workspace_error(
                1,
                "布局不是标签页容器",
                "cannot add panel to a Split node",
            )),
        }
    }

    /// 将指定面板设为活动面板。
    pub fn set_active_panel(&mut self, panel_id: Id) -> Result<(), AstraError> {
        match &mut self.layout.root {
            LayoutNode::Tabs {
                panel_ids,
                active_index,
                id: _,
            } => {
                if let Some(index) = panel_ids.iter().position(|pid| *pid == panel_id) {
                    *active_index = index;
                    Ok(())
                } else {
                    Err(workspace_error(
                        2,
                        "面板不存在",
                        format!("panel {panel_id} not in tabs"),
                    ))
                }
            }
            _ => Err(workspace_error(
                3,
                "布局不是标签页容器",
                "cannot set active panel on a Split node",
            )),
        }
    }
}

/// 工作区保存/加载结果。
#[derive(Debug)]
pub enum WorkspaceIoResult {
    /// 工作区已保存。
    Saved,
    /// 工作区已加载。
    Loaded(Workspace),
}

/// 工作区持久化 Mapper：将 Workspace 序列化为 JSON 文件（与 GPUI Dock 内部状态解耦）。
pub struct WorkspaceMapper;

impl WorkspaceMapper {
    /// 将工作区保存到文件。
    pub fn save(workspace: &Workspace, path: &Path) -> Result<WorkspaceIoResult, AstraError> {
        let json = serde_json::to_string_pretty(workspace)
            .map_err(|err| workspace_error(4, "无法序列化工作区", err.to_string()))?;
        std::fs::write(path, json)
            .map_err(|err| workspace_error(5, "无法写入工作区文件", err.to_string()))?;
        Ok(WorkspaceIoResult::Saved)
    }

    /// 从文件加载工作区。
    pub fn load(path: &Path) -> Result<WorkspaceIoResult, AstraError> {
        let text = std::fs::read_to_string(path)
            .map_err(|err| workspace_error(6, "无法读取工作区文件", err.to_string()))?;
        let workspace: Workspace = serde_json::from_str(&text)
            .map_err(|err| workspace_error(7, "工作区文件格式错误", err.to_string()))?;
        if workspace.version > WORKSPACE_FORMAT_VERSION {
            return Err(workspace_error(
                8,
                "工作区版本过新",
                format!("version={} > {WORKSPACE_FORMAT_VERSION}", workspace.version),
            ));
        }
        Ok(WorkspaceIoResult::Loaded(workspace))
    }
}

#[cfg(test)]
mod tests {
    use astra_core::new_id;

    use super::*;

    #[test]
    fn new_workspace_has_expected_defaults() {
        let id = Id::from_u64(7);
        let workspace = Workspace::new(id, "default");
        assert_eq!(workspace.id(), id);
        assert_eq!(workspace.name(), "default");
        assert!(!workspace.is_active());
        assert_eq!(workspace.version(), WORKSPACE_FORMAT_VERSION);
    }

    #[test]
    fn activate_and_deactivate() {
        let mut workspace = Workspace::new(Id::from_u64(1), "ws");
        assert!(!workspace.is_active());
        workspace.activate();
        assert!(workspace.is_active());
        workspace.deactivate();
        assert!(!workspace.is_active());
    }

    #[test]
    fn add_panel_and_set_active() {
        let mut workspace = Workspace::new(Id::from_u64(1), "ws");
        workspace
            .add_panel(Id::from_u64(10), "panel-a")
            .expect("add panel");
        workspace
            .add_panel(Id::from_u64(11), "panel-b")
            .expect("add panel");
        workspace
            .set_active_panel(Id::from_u64(11))
            .expect("set active");
        match &workspace.layout().root {
            LayoutNode::Tabs {
                panel_ids,
                active_index,
                id: _,
            } => {
                assert_eq!(panel_ids.len(), 2);
                assert_eq!(*active_index, 1);
            }
            _ => panic!("expected Tabs root"),
        }
    }

    #[test]
    fn set_active_panel_on_nonexistent_panel_fails() {
        let mut workspace = Workspace::new(Id::from_u64(1), "ws");
        let err = workspace
            .set_active_panel(Id::from_u64(999))
            .expect_err("nonexistent panel");
        assert_eq!(err.code().number(), 2);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("astra-workspace-{}", new_id().as_u64()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("ws.json");
        let mut workspace = Workspace::new(Id::from_u64(42), "roundtrip");
        workspace.activate();
        workspace
            .add_panel(Id::from_u64(1), "home")
            .expect("add panel");
        WorkspaceMapper::save(&workspace, &path).expect("save");
        match WorkspaceMapper::load(&path).expect("load") {
            WorkspaceIoResult::Loaded(loaded) => {
                assert_eq!(loaded.id(), Id::from_u64(42));
                assert!(loaded.is_active());
                assert_eq!(loaded.layout().panels().len(), 1);
            }
            WorkspaceIoResult::Saved => panic!("expected loaded"),
        }
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn future_version_is_rejected() {
        let dir =
            std::env::temp_dir().join(format!("astra-workspace-future-{}", new_id().as_u64()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("ws.json");
        let mut workspace = Workspace::new(Id::from_u64(1), "future");
        // 直接覆盖为未来版本，模拟迁移未跟上的旧文件。
        workspace.version = 999;
        WorkspaceMapper::save(&workspace, &path).expect("save future workspace");
        let err = WorkspaceMapper::load(&path).expect_err("future version must fail");
        assert_eq!(err.code().number(), 8);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }
}
