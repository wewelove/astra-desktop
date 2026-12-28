# Astra Desktop — 插件管理内核 (P2)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 9 章 P2（插件管理内核）  
**实施日期：** 2026-12-21  
**范围：** P2-01 ~ P2-07；不含 P3 权限、P4 Host API、P5 Shell UI 适配、P6 进程插件  
**状态：** `completed`

---

## 1. 目标

P2 要求建立与具体运行时解耦的插件管理系统，同时服务于：

- GPUI Shell Plugin（主进程内 QuickJS）。
- Out-of-process Plugin（独立进程 + IPC）。
- Rust Built-in（编译进主进程）。

核心能力（§9.4 验收标准）：

- 能发现合法插件。
- 能拒绝非法 Manifest。
- 能检测重复插件 ID。
- 能检测版本不兼容。
- 能执行合法状态转换。
- 能拒绝非法状态转换。
- 能记录插件状态变化。
- Shell 和 Process 插件使用统一管理模型。
- 插件管理内核不依赖 GPUI。

---

## 2. 实现

全部代码位于新 crate `crates/astra-plugin`，仅依赖 `astra-core` + serde（不依赖 `serde_json`，不依赖 GPUI / 平台 API），可独立单元测试。

### 2.1 模块结构

| 模块 | 职责 | 对应 P2 子任务 |
|---|---|---|
| `id.rs` | `PluginId`（基于 `astra_core::Id` 的进程内插件 ID） | P2-01 插件模型 |
| `version.rs` | `PluginVersion`（`MAJOR.MINOR.PATCH` 解析、比较、兼容性判断） | P2-01 插件模型 |
| `runtime_type.rs` | `PluginRuntimeType`（`RustBuiltIn` / `GpuiShell` / `OutOfProcess`） | P2-01 插件模型 |
| `metadata.rs` | `PluginMetadata`（插件业务元数据） | P2-01 插件模型 |
| `state.rs` | `PluginState` 生命周期状态机、`StateTransitionRecord`、`PluginInstallRecord` | P2-04 生命周期、P2-05 安装记录 |
| `manifest.rs` | `AstraManifest`、`PluginContributions`、Manifest 校验器、`manifest_to_metadata` | P2-02 发现、P2-03 Manifest 校验 |
| `registry.rs` | `PluginRegistry`（注册、发现、重复 ID 拒绝、依赖校验、循环依赖检测、受控状态转换） | P2-02 发现、P2-06 依赖、注册表 |
| `runtime.rs` | `PluginRuntime` trait（统一运行时生命周期抽象）+` PluginRuntimeError` | P2-07 运行时接口 |

### 2.2 插件模型（P2-01）

- `PluginVersion { major, minor, patch }`：解析拒绝前导零、空段、非法段数；`is_compatible_with` 要求主版本相同且不低于要求版本。
- `PluginRuntimeType`：`RustBuiltIn` / `GpuiShell`（默认） / `OutOfProcess`；提供 `is_in_process()` / `requires_process_isolation()`。
- `PluginMetadata`：`id`（进程内 ID）、`plugin_id`（声明 ID，如 `com.astra.foo`）、`display_name`、`version`、`runtime_type`、`state`、`install_path`、`dependencies`、`permissions`、`astra_api`。

### 2.3 Astra Manifest 与校验（P2-02、P2-03）

`AstraManifest`（`astra-plugin.json`）是 Astra 自定义协议，与 GPUI Shell 的 `gpui-shell.json` 分离（§4.5），不假定 GPUI Shell 原生理解此文件。

校验项（`validate_manifest`）：

- Schema 版本（当前支持 `1`）。
- `id`：非空、小写、含至少一个点（命名空间）、仅允许 `[a-z0-9._-]`。
- `display_name` 非空。
- `version`：合法 `MAJOR.MINOR.PATCH`。
- `plugin_type`：`gpui-shell` / `rust-builtin` / `out-of-process` 之一。
- `astra_api` 非空。

`manifest_to_metadata` 将合法 Manifest 转换为 `PluginMetadata`（初始状态 `Discovered`）。

### 2.4 插件发现与注册表（P2-02、P2-06）

`PluginRegistry`：

- `register(manifest, plugin_id, install_path)`：拒绝重复声明 ID。
- `discover(manifests)`：原子批量发现，任一 Manifest 非法或重复 ID 则整个批次失败，避免部分注册。
- `get` / `state_of` / `all_metadata`：查询。
- `validate_dependencies`：检测缺失依赖、版本不兼容、依赖环（DFS 三色标记）。
- `dependencies_of` / `dependents_of`：正向与反向依赖。

### 2.5 生命周期状态机（P2-04）

状态（来自 §5.1）：

```
Discovered → Validated → PermissionPending → Approved → Installed → Loaded → Enabled → Disabled → Unloaded
```

异常态：`Rejected` / `Failed` / `Incompatible` / `Quarantined`（终止态，不接受常规转换；`Unloaded` 可被重新加载，非终止态）。

`transition(from, to, trigger)` 与 `record_transition(...)` 严格校验转换表，非法转换返回 `PluginStateError::IllegalTransition`，每次转换产生 `StateTransitionRecord`（原/目标状态、触发原因、时间戳、结果、错误）。

### 2.6 安装记录（P2-05）

`PluginInstallRecord`：`plugin_id`、`version`、`install_source`、`install_path`、`installed_at_millis`、`enabled`（默认 false）、`authorized`（默认 false）。

### 2.7 运行时抽象（P2-07）

`PluginRuntime` trait 抽象所有运行时共享的生命周期：`plugin_id()`、`state()`、`load()`、`enable()`、`disable()`、`unload()`、`label()`。

**差异能力不在此处抽象**（§9.7）：GPUI Shell QuickJS 调用、独立进程 IPC 留给后续 `astra-plugin-shell`（P5）与 `astra-plugin-process`（P6）各自 Adapter 实现。

---

## 3. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-plugin` | ✅ 50 passed |
| `cargo test --workspace` | ✅ 98 passed（含 astra-plugin 50） |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 4. 不在 P2 范围内（后续阶段）

| 能力 | 负责阶段 | 说明 |
|---|---|---|
| 权限声明/授权/策略/审计 | P3 | `astra-plugin-permissions` |
| Host API（HostModule 注册、JS-Rust 桥接） | P4 | 基于 P0 已验证的 HostModule |
| Shell 插件面板贡献、Dock 适配 | P5 | `adapters/ui-gpui` + `astra-plugin-shell` |
| 独立进程 + IPC | P6 | `apps/plugin-host` + `astra-plugin-process` |

P2 的 `PluginRuntime` trait 为 P5/P6 的运行时 Adapter 统一提供生命周期入口，不提前锁定 IPC 技术（P6-01 选型）。

---

## 5. 结论

P2 全部 7 个子任务完成：插件模型、发现、Manifest 校验、生命周期状态机、安装记录、依赖管理、运行时抽象。插件管理内核可独立单元测试，不依赖 GPUI，与 P1 的核心模块保持单向依赖（`astra-plugin` → `astra-core`），无循环依赖。

是否进入 P3（权限管理系统）？
