//! 工作区面板持久化（P5-03）。
//!
//! 保存 Astra 自己的面板布局模型（面板 ID、插件 ID、位置、是否打开、用户状态），
//! 使用 `astra-workspace::Workspace` 作为布局容器；**不把 GPUI Dock 内部状态**
//! 作为持久化格式（§12.4 验收标准）。恢复时先验证插件是否存在且兼容，
//! 不存在的插件面板成为可恢复的缺失记录，而不是破坏整个工作区。

use std::collections::HashSet;
use std::path::Path;

use astra_core::{AstraError, ErrorCategory, ErrorCode};
use astra_workspace::Workspace;
use serde::{Deserialize, Serialize};

use crate::contribution::PanelContribution;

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

/// Astra 面板布局快照（持久化格式，与 GPUI Dock 内部状态解耦）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PanelLayoutSnapshot {
    /// 格式版本。
    pub version: u32,
    /// 工作区名称。
    pub workspace_name: String,
    /// 工作区 ID（裸 u64，便于 serde）。
    pub workspace_id: u64,
    /// 所有面板贡献。
    pub panels: Vec<PanelContribution>,
}

/// 面板工作区恢复结果。
#[derive(Debug)]
pub struct PanelRestoreResult {
    /// 恢复出的 Astra Workspace（只含存在的插件面板）。
    pub workspace: Workspace,
    /// 缺失或被拒绝的插件面板（可恢复记录，调用方可稍后重新发现插件再恢复）。
    pub missing: Vec<PanelContribution>,
    /// 因兼容性问题被拒绝的面板。
    pub incompatible: Vec<PanelContribution>,
}

/// 面板工作区 Mapper：保存/恢复 Astra 面板布局。
pub struct PanelWorkspaceMapper;

impl PanelWorkspaceMapper {
    /// 保存面板布局快照到 JSON 文件。
    pub fn save(snapshot: &PanelLayoutSnapshot, path: &Path) -> Result<(), AstraError> {
        let json = serde_json::to_string_pretty(snapshot)
            .map_err(|e| workspace_error(10, "无法序列化面板布局", e.to_string()))?;
        std::fs::write(path, json)
            .map_err(|e| workspace_error(11, "无法写入面板布局文件", e.to_string()))
    }

    /// 从 JSON 文件加载面板布局快照。
    pub fn load(path: &Path) -> Result<PanelLayoutSnapshot, AstraError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| workspace_error(12, "无法读取面板布局文件", e.to_string()))?;
        let snapshot: PanelLayoutSnapshot = serde_json::from_str(&text)
            .map_err(|e| workspace_error(13, "面板布局文件格式错误", e.to_string()))?;
        if snapshot.version > 1 {
            return Err(workspace_error(
                14,
                "面板布局版本过新",
                format!("version={} > 1", snapshot.version),
            ));
        }
        Ok(snapshot)
    }

    /// 将快照恢复为 Astra Workspace，并按“可用插件集合”过滤。
    ///
    /// `available_plugins`：当前已发现且兼容的插件声明 ID 集合。
    /// 不在集合中的面板进入 `missing`，不参与恢复；其余面板添加到 Workspace。
    pub fn restore(
        snapshot: PanelLayoutSnapshot,
        available_plugins: &HashSet<String>,
    ) -> PanelRestoreResult {
        let mut workspace = Workspace::new(
            astra_core::Id::from_u64(snapshot.workspace_id),
            snapshot.workspace_name.clone(),
        );
        let mut missing = Vec::new();
        let incompatible = Vec::new();

        for panel in snapshot.panels {
            if !available_plugins.contains(&panel.plugin_id) {
                missing.push(panel);
                continue;
            }
            let _ = workspace.add_panel(panel.panel_id, panel.display_name.clone());
        }

        PanelRestoreResult {
            workspace,
            missing,
            incompatible,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contribution::PanelLocation;
    use astra_core::new_id;

    fn snapshot_with(plugin_ids: &[&str]) -> PanelLayoutSnapshot {
        let panels = plugin_ids
            .iter()
            .enumerate()
            .map(|(i, pid)| {
                PanelContribution::new(
                    astra_core::Id::from_u64((i + 1) as u64),
                    *pid,
                    format!("Panel {i}"),
                    PanelLocation::Right,
                )
            })
            .collect();
        PanelLayoutSnapshot {
            version: 1,
            workspace_name: "default".to_string(),
            workspace_id: 42,
            panels,
        }
    }

    #[test]
    fn save_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("astra-panel-ws-{}", new_id().as_u64()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("panels.json");
        let snapshot = snapshot_with(&["com.astra.a", "com.astra.b"]);
        PanelWorkspaceMapper::save(&snapshot, &path).expect("save");
        let loaded = PanelWorkspaceMapper::load(&path).expect("load");
        assert_eq!(snapshot, loaded);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn restore_filters_missing_plugins_without_failing() {
        let snapshot = snapshot_with(&["com.astra.a", "com.astra.gone"]);
        let available: HashSet<String> = ["com.astra.a".to_string()].into_iter().collect();
        let result = PanelWorkspaceMapper::restore(snapshot, &available);
        assert_eq!(result.workspace.panel_count(), 1);
        assert_eq!(result.missing.len(), 1);
        assert_eq!(result.missing[0].plugin_id, "com.astra.gone");
        assert!(result.incompatible.is_empty());
    }

    #[test]
    fn restore_all_missing_yields_empty_workspace() {
        let snapshot = snapshot_with(&["com.astra.gone"]);
        let available: HashSet<String> = HashSet::new();
        let result = PanelWorkspaceMapper::restore(snapshot, &available);
        assert_eq!(result.workspace.panel_count(), 0);
        assert_eq!(result.missing.len(), 1);
    }

    #[test]
    fn future_version_rejected() {
        let dir = std::env::temp_dir().join(format!("astra-panel-future-{}", new_id().as_u64()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("panels.json");
        let mut snapshot = snapshot_with(&[]);
        snapshot.version = 2;
        PanelWorkspaceMapper::save(&snapshot, &path).expect("save");
        assert!(PanelWorkspaceMapper::load(&path).is_err());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }
}
