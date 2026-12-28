# Astra Desktop — Shell UI 插件与工作区集成 (P5)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 12 章 P5（Shell UI 插件与工作区集成）  
**实施日期：** 2026-12-21  
**范围：** P5-01 ~ P5-06（UI 贡献协议、Dock Panel Adapter、工作区持久化、命令和快捷键贡献、插件 UI 生命周期、示例插件）  
**状态：** `completed`（Rust 侧模型与生命周期；GPUI View 实际挂载由已验证的 Shell DockArea JS API 完成）

---

## 1. 目标

让脚本插件能够为 Astra 提供实际面板，并建立 Astra 自己的 UI 贡献协议与工作区持久化格式，GPUI Dock 内部状态不成为 Astra 持久化格式（§12.4）。

---

## 2. 实现

### 2.1 分层

| 层 | 职责 | 位置 | 依赖 GPUI |
|---|---|---|---|
| UI 贡献 DTO / 持久化 / 命令注册表 / 面板生命周期 | 定义 Astra 自己的模型 | `crates/astra-shell-ui` | 否 |
| Shell 面板桥接 | 组合贡献注册表与命令注册表，提供身份绑定/卸载清理 | `adapters/ui-gpui/src/shell/panel_bridge.rs` | 否（只组合 crate） |
| JS Dock View 挂载 | 插件通过 `DockArea` 贡献真实面板 | `plugins/examples/*`（P0-05 已验证 API） | 是（Shell Runtime） |
| 示例插件 | Hello Panel / Workspace Inspector / Command Demo / Storage Demo | `plugins/examples/p5-*` | — |

### 2.2 P5-01 UI 贡献协议

`PanelContribution`：`panel_id`、`plugin_id`（身份绑定）、`display_name`、`location`、`visibility`、`state`、用户可配置状态 `user_state`（纯 JSON）。首期只支持 Dock Panel；不支持完整自定义窗口/任意全局布局替换（§12.2）。

`PanelLocation`：Left/Right/Bottom/Center；`PanelVisibility`：Visible/Hidden；`PanelState`：Registered/Created/Opened/Closed。

### 2.3 P5-02 / P5-05 Dock Panel Adapter 与生命周期

`PanelRegistry`（`crates/astra-shell-ui`）：register → create → open → close；非法转换拒绝；`disable_plugin()` 停止活动面板（状态回 Registered）；`unload_plugin()` 移除面板释放资源。

`ShellPanelBridge`（`adapters/ui-gpui`）：把面板注册表与命令注册表组合为 Astra 侧状态中心；插件身份绑定；卸载时同时清理面板、命令、快捷键。GPUI Dock 中 View 的实际挂载由插件通过已验证的 `DockArea.register_panel/add_panel/remove_panel` 完成（P0-05），Rust 侧不虚构 Shell Dock 注册 API。

### 2.4 P5-03 工作区持久化

`PanelLayoutSnapshot`（version/workspace_id/name/panels）+ `PanelWorkspaceMapper::save/load`。`restore(snapshot, available_plugins)`：先验证插件存在；缺失插件面板进入 `missing`（可恢复记录），其余加入 `astra_workspace::Workspace`；不破坏整个工作区（§12.4）。持久化格式为 Astra 自己的 JSON，不含 GPUI Dock 内部状态。

### 2.5 P5-04 命令和快捷键贡献

`PluginCommandRegistry`：插件命令注册表、快捷键注册表、命令权限（`permission` 字段）、冲突检测（命令 ID 冲突、快捷键冲突）、`unregister_plugin()` 卸载清理。不依赖 GPUI Shell 尚未完成的插件命令注册功能。

### 2.6 P5-06 示例插件

- `plugins/examples/p5-hello-panel/`：计数器面板（P0-03 已验证 View/Button/event_cx 模式）。
- `plugins/examples/p5-workspace-inspector/`：调用 P4 `astra.getVersion()` / `pluginGetInfo()`。
- `plugins/examples/p5-command-demo/`：调用 P4 `astra.commandExecute()`。
- `plugins/examples/p5-storage-demo/`：调用 P4 `astra.storageSet()` / `storageGet()`。

每个示例含 `main.js` + `jsconfig.json`；`gpui-kit.d.ts` 由 Shell Runtime 运行时自动生成（不在仓库提交）。

---

## 3. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-shell-ui` | ✅ 19 passed |
| `cargo test --workspace` | ✅ 171 passed（ui-gpui 10，含 shell-ui 19） |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 4. 遗留 / 范围边界

- `astra.workspace.getCurrent()` / `openPanel()` / `notification.show()` 在 P4 已声明权限，真实执行体需后续 UI 层进一步接入；当前示例未使用未验证/未实现的 API。
- 示例插件的端到端 GUI 运行（点击、面板可见）需用户手动 `cargo run -p astra-desktop-app` 并加载对应目录确认；本轮未做手动 GUI 验收。
- `shell_capability_for()` 仍返回 `None`（P3-05 决定）。

---

## 5. 下一步

P6（独立进程插件与 IPC）：IPC 技术选型、进程生命周期、消息边界、权限与隔离。
