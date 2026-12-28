# Astra Desktop — 工作区模型 (P1-08)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-08（工作区模型）  
**实施日期：** 2026-12-18  
**范围：** 仅 P1-08；不追求复杂 Dock 拖拽交互（§8.2）

---

## 1. 目标

P1-08 要求实现 Astra Workspace DTO：创建工作区、加载工作区、保存工作区、激活工作区、基础布局模型。

实现于新 crate `astra-workspace`，依赖 `astra-core`（ID + 错误体系）与 serde/serde_json（lock 已锁版本）。不依赖 GPUI / UI / GPUI Dock 内部状态（§1.3、§2.3；持久化用独立的 Astra Workspace Mapper，与 GPUI Dock 内部状态解耦）。

---

## 2. 设计

| 项 | 实现 |
|---|---|
| 布局节点 | `LayoutNode::{Split{id,children}, Tabs{id,panel_ids,active_index}}` |
| 布局 | `WorkspaceLayout { root, panels: HashMap<Id,String> }`（panel_id → 显示名称） |
| 工作区 DTO | `Workspace { id, name, layout, active, version }` |
| 激活/停用 | `activate()` / `deactivate()`，`is_active()` |
| 面板管理 | `add_panel(panel_id, name)`（只能在 Tabs 根节点追加）、`set_active_panel(panel_id)` |
| 持久化 | `WorkspaceMapper::save/load`（JSON，版本校验，超过当前格式版本拒绝） |
| 错误映射 | `ErrorCategory::Workspace`（WSP），编号 1=非 Tabs 节点、2=面板不存在、3=非 Tabs 设活面板、4=序列化、5=写入、6=读取、7=格式、8=版本过新 |

---

## 3. 测试

`cargo test -p astra-workspace` → 6 passed：

| 测试 | 覆盖 |
|---|---|
| `new_workspace_has_expected_defaults` | 默认值（id/name/active=false/version=1） |
| `activate_and_deactivate` | 激活状态切换 |
| `add_panel_and_set_active` | 追加面板 + 设活面板 |
| `set_active_panel_on_nonexistent_panel_fails` | 面板不存在错误号 2 |
| `save_and_load_roundtrip` | 保存→加载一致性（含激活状态与面板） |
| `future_version_is_rejected` | 版本过新错误号 8 |

临时目录由 `astra_core::new_id()` 保证唯一，测试后清理。

---

## 4. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-workspace` | ✅ 6 passed |
| `cargo test --workspace` | ✅ 54 passed |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 5. 结论与下一步

P1-08 完成：`astra-workspace` 提供 Workspace DTO 与基础 Split/Tabs 布局模型，支持创建/加载/保存/激活，持久化与 GPUI Dock 内部状态解耦，6 个单测通过，check/test/fmt/clippy 全干净。

下一步：P1-09（UI Adapter 接入）——把 P0 的 GPUI Kit 应用接入正式 Application，UI 只负责展示，Application 负责用例，UI 不直接访问存储实现与平台 API。
