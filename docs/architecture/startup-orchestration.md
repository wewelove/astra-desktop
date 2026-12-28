# Astra Desktop — 应用启动/关闭编排 (P1-02 / P1-09)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-02（应用启动流程）、第 2.3/2.4 节  
**实施日期：** 2026-12-18（契约骨架）；2026-12-28（真实编排接入）  
**范围：** P1-02 契约 + P1-09 真实服务编排（diagnostics/config/storage/events/workspace）

---

## 1. 目标与策略

P1-02 要求定义启动阶段与关闭阶段顺序，且"启动和关闭顺序必须可以测试"。

**执行策略（经用户确认）：先定契约骨架。** 在 P1-03~P1-08 的核心服务尚未实现时，只定义阶段枚举与顺序（可单元测试），不依赖具体服务；后续子任务完成服务后再接入真实实现。这样保持规划的编号顺序，同时避免空编排或桩代码。

---

## 2. 归属与依赖

阶段编排归属 `astra-application`（规划 §2.3 其职责含 "Startup Orchestration"，架构图 line 163-167）。

| crate | 职责 | 当前依赖 |
|---|---|---|
| `astra-application` | 应用用例与服务协调；启动/关闭编排契约 | 无（按契约骨架策略，不依赖未实现的服务） |

规划中 `astra-application` 最终将依赖 `astra-core`、`astra-config`、`astra-command`、`astra-event`、`astra-storage`、`astra-workspace`、`astra-plugin`、`astra-platform-api`（§2.4）。这些依赖将在对应服务实现后逐步加入，本次不提前声明。

**架构约束符合性：** `astra-application` 不依赖 GPUI / GPUI Kit / GPUI Shell（§1.3 UI 隔离），不持有 Shell Runtime（§1.3 Shell Runtime 隔离）。

---

## 3. 阶段契约

### 3.1 启动阶段 `StartupPhase`（9 阶段）

顺序严格来自 `实施规划.md` §8.2：

```text
ProcessStart
  → InitializeDiagnostics
  → LoadConfiguration
  → InitializeStorage
  → InitializePlatformServices
  → InitializeCoreServices
  → InitializePluginMetadata
  → InitializeUI
  → ApplicationReady
```

### 3.2 关闭阶段 `ShutdownPhase`（8 阶段）

```text
ApplicationShutdown
  → StopNewOperations
  → DisablePlugins
  → ReleaseRuntimeResources
  → PersistWorkspace
  → FlushStorage
  → StopPlatformServices
  → Exit
```

顺序保证：先停新操作、再禁用插件、释放 Runtime，最后持久化并退出——与规划一致。

### 3.3 实现形式

- 两个枚举 `StartupPhase` / `ShutdownPhase`，均 `derive(Clone, Copy, Debug, PartialEq, Eq, Hash)`。
- 各自关联常量 `SEQUENCE`（完整顺序数组），作为唯一事实来源。
- 4 个单元测试：顺序首尾与长度符合规划、序列无重复。

---

## 4. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo check --workspace` | ✅ 通过（5 crate，0 警告） |
| `cargo test --workspace` | ✅ 9 tests passed（astra-application 4 + astra-core 3 + ui-gpui 2） |
| `cargo fmt --check` | ✅ 通过 |
| `cargo clippy --workspace` | ✅ 通过（无警告） |

workspace 已通过 `[workspace.lints.cargo] unused_workspace_dependencies = "allow"` 显式允许核心 crate 在集中声明后、消费者接入前的过渡状态，编译输出干净。

---

## 5. 真实编排接入（2026-12-28 完成）

P1-02 契约骨架之后，`astra-application` 新增：

- **`StartupContext`**（`src/context.rs`）：应用服务容器，持有 diagnostics / config /
  storage / events / workspace 真实实例；平台数据目录由调用方注入（§1.3 平台隔离）。
- **`run_startup(context)`**：按 `StartupPhase::SEQUENCE` 逐阶段执行真实初始化：
  - `InitializeDiagnostics`：创建日志目录并写入启动日志。
  - `LoadConfiguration`：加载配置；首次启动写入默认配置；损坏时回退默认 + 备份 + 审计日志。
  - `InitializeStorage`：五类目录 + 迁移记录。
  - `InitializeCoreServices`：事件总线 + `ApplicationStarted` 发布。
  - `InitializePluginMetadata`（P2 接入）：扫描 `plugin_dirs`（默认 `<data_root>/plugins`，可用
    `StartupContext::add_plugin_dir` 追加）中每插件目录的 `astra-plugin.json`；
    Manifest 校验、重复 ID 拒绝、Host API 兼容性检查、受控状态机推进
    `Discovered → Validated → PermissionPending`，声明权限注入共享 `PermissionManager`
    （声明 ≠ 批准），依赖校验；单个坏插件只记诊断不阻止启动。
  - `InitializePlatformServices`：有意推迟（astra-platform-api 契约未建立），日志如实记录。
  - `InitializeUI` / `ApplicationReady`：由 UI Adapter 完成（GPUI 窗口/根视图）。
- **`run_shutdown(context)`**：按 `ShutdownPhase::SEQUENCE` 执行关闭：发布
  `ApplicationStopping` 并对已注册插件按状态机执行 `Unloaded`（P2 接入）、
  持久化工作区、刷写存储；单阶段失败记为 `Degraded` 并继续。

`adapters/ui-gpui` 接入（P1-09）：

- **`AppServices`**（`shell/services.rs`）：构造时执行启动编排 + 工作区加载/创建 +
  Host API 服务注入（插件私有存储 + 命令执行器）；`shutdown()` 执行关闭编排。
- **`resolve_data_root()`**：平台数据目录解析（`ASTRA_DATA_DIR` 覆盖 → 平台标准目录 →
  临时目录回退）。当前唯一的平台感知点，位于 UI Adapter，待 `astra-platform-api`
  契约建立后迁移。
- **`app.rs`**：`run()` 构造 `AppServices`，GPUI `on_app_quit` 回调中执行关闭编排。

### 验证证据（2026-12-28）

| 验证 | 结果 |
|---|---|
| `cargo test -p astra-application` | ✅ 11 passed（启动全阶段、配置首启写入/二启加载、损坏恢复、工作区持久化重载、关闭、日志写入） |
| `cargo test --workspace` | ✅ 220 passed |
| `cargo clippy --workspace --all-targets` | ✅ 0 警告 |
| `cargo fmt --all -- --check` | ✅ 通过 |
| 实测启动（`ASTRA_DATA_DIR` 隔离） | ✅ 进程启动；数据目录生成 `config/config.json`、`logs/astra.log`（逐阶段日志）、`migration.json` |
| 实测日志内容 | ✅ 含 `process_start`、`initialize_platform_services`（deferred）、`initialize_plugin_metadata`（发现插件）、`initialize_ui` 阶段记录 |
| P2 插件发现实测（2026-12-28） | ✅ 在隔离目录放入 `process-echo` 后启动，日志含 `discovered plugin com.astra.process-echo (1.0.0) [out-of-process]` |

> 注：`Stop-Process -Force` 强杀不触发 `on_app_quit`（OS 级终止），关闭编排需正常
> 退出路径触发；关闭链路已由单测 `workspace_persists_and_reloads` /
> `shutdown_without_workspace_completes` / `shutdown_disables_plugins_via_state_machine` 覆盖。

---

## 6. 结论

P1-02 契约 + P1-09 真实编排 + P2 注册表接入完成：启动/关闭阶段按规划顺序绑定真实服务初始化与关闭用例，全部编译/测试/格式/clippy 验证通过，并经实测启动与插件发现验证（数据目录、日志、配置、迁移记录真实生成）。未创建桩代码，未引入 GPUI 依赖。平台服务阶段为有意推迟（依赖未建立），日志中如实记录。
