# Astra Desktop — 实现状态追踪

**项目：** Astra Desktop  
**架构基线：** `实施规划.md`（第 21 节 当前技术状态与风险清单）  
**更新日期：** 2026-12-28  
**更新人员：** Claude（代码审查后修正 + 应用集成层实施）  
**本轮范围：** 依据 `实施规划.md` 规则 C 对全仓库代码审查后，修正此前过度声明的状态；随后完成 P1 应用集成层（`astra-application` 启动/关闭真实编排 + `ui-gpui` 服务装配）。

状态定义（遵循 `实施规划.md` 第 0.2 节 规则 C）：

| 状态 | 含义 |
|---|---|
| `implemented` | 已有代码实现，并通过对应验收 |
| `integration-ready` | 架构与接口已经设计，尚未完成真实集成验证 |
| `not-validated` | 技术可行性、API 或运行行为尚未验证 |
| `blocked` | 由于外部依赖或技术问题暂时无法继续 |
| `deprecated` | 已弃用，不应继续扩展 |

> 仅创建了 Rust struct、trait、目录或配置文件，**不代表**功能已 `implemented`。
>
> **2026-12-28 修正说明：** 此前版本将 P1–P7 各阶段标记为 `completed`，依据是各模块
> 单测通过。但按规则 C 与 §20「项目完成定义」，阶段完成要求能力串联（应用能真正
> 使用这些模块），而非模块各自独立通过单测。经审查，多数核心 crate 尚未接入应用
> 运行路径，故将相应状态降级为如实描述。单测数量、验证命令等事实性证据保留。

---

## 1. 整体阶段状态

| 阶段 | 目标 | 状态 | 说明 |
|---|---|---|---|
| P0 | 技术可行性验证（GPUI Kit + Shell + HostModule + Dock PoC） | `implemented` | P0-01~P0-06 均有真实编译/运行证据（详见 `docs/reports/p0-validation-report.md`）。窗口启动/退出、JS 执行、错误隔离、HostModule、Dock Panel 均经用户手动确认。已知限制：即时重绘延迟（Windows D3D11）、debug 体积约 59 MiB、release/跨平台/性能未实测。 |
| P1 | 项目工程基座 | `implemented`（2026-12-28 集成层完成） | 9 个子任务模块均创建且单测通过（core 9 / application 4+7 / config 7 / diagnostics 6 / event 6 / command 8 / storage 6 / workspace 6）。**2026-12-28 应用集成层完成：** `astra-application` 新增 `StartupContext` + `run_startup`/`run_shutdown` 真实编排（diagnostics → config → storage → events → workspace 逐阶段初始化；关闭阶段持久化工作区、刷写存储）；`ui-gpui` 新增 `AppServices`（启动编排 + Host API 服务注入 + 平台数据目录解析 `resolve_data_root`），`app.rs` 接入真实启动/关闭编排（`on_app_quit` 回调）。实测：应用启动后数据目录生成 `config/config.json`、`logs/astra.log`（含逐阶段日志）、`migration.json`；配置首次启动写入默认值、二次启动加载；损坏配置回退默认并备份。§8.4「配置可保存恢复」「工作区可保存加载」「日志定位启动错误」均有测试与实测证据。平台服务/插件元数据阶段为有意推迟（astra-platform-api 契约未建立、astra-plugin 注册表未接入），日志中如实记录。 |
| P2 | 插件管理内核 | `implemented`（2026-12-28 P2 接入应用完成） | `crates/astra-plugin` 50 单测；**已接入 `StartupContext::initialize_plugin_metadata()` 与 `AppServices`**：按阶段扫描 `<data_root>/plugins` 下 `astra-plugin.json`（`add_plugin_dir` 可加目录），校验 Manifest、拒绝非法/重复 ID、API 兼容性检查（`Incompatible`）、受控状态机推进 `Discovered→Validated→PermissionPending`、声明权限注入共享 `PermissionManager`、依赖校验；关闭阶段 `DisablePlugins` 按状态机执行 `Unloaded`。权限 UI 显示真实发现插件的声明权限。实测启动日志含 `discovered plugin com.astra.process-echo (1.0.0) [out-of-process]`。 |
| P3 | 权限系统 | `implemented`（2026-12-28 P3-05/P3-08 完成） | `crates/astra-plugin-permissions` 29 单测。**P3-05 Shell Capability 对接已实现**：核实 gpui-shell 1.0.0 真实 `Capabilities` builder + `policy::set_default`，`shell_capability_for` 返回 6 项能力键；`adapters/ui-gpui/src/shell/capability_bridge.rs` 把 Astra 已批准授权映射为 `Capabilities`（deny-by-default，4 单测）。**P3-08 权限 UI 已实现**：`ui_model.rs` 纯数据模型（4 单测）+ `views/permissions.rs`（风险提示/批准/拒绝/撤销/状态提示+Shell 策略同步）+ 集成测试 2 项；主窗口挂载 `PermissionsView`。 |
| P4 | Host API | `implemented`（2026-12-28 补齐全部首批 API） | `crates/astra-host-api`（HostApi trait + DefaultHostApi + 权限强制 + 版本兼容 + 调用限制，25 单测）与 ui-gpui `host_api.rs` 已实现。**全部 9 个规划 API 已注册：** getVersion/log（公开）、pluginGetInfo/commandExecute/storageGet/storageSet/workspaceGetCurrent/workspaceOpenPanel/eventSubscribe/notificationShow（受控，均经 `PermissionManager::check_with_audit`）。服务契约 `WorkspaceProvider`/`EventSubscriber`/`Notifier` 由 ui-gpui 注入真实实现（工作区纯 JSON 快照与面板记录、白名单事件订阅+上限、日志通知）；权限管理器跨调用共享（修复此前每次调用重置的问题）。`Permission` 枚举扩展 `notification.show`/`event.subscribe`。 |
| P5 | Shell UI 插件与工作区集成 | `implemented`（2026-12-28 示例插件端到端确认） | `crates/astra-shell-ui`（19 单测）+ `panel_bridge`；**四个 P5 示例插件已在真实 Shell Runtime + Astra HostModule 下端到端验证**：`p5-hello-panel` JS View/按钮渲染与点击；`p5-workspace-inspector` `getVersion`/`pluginGetInfo` ok；`p5-command-demo` `commandExecute("demo.noop")` ok（补注册 `demo.noop`）；`p5-storage-demo` `storageSet`/`storageGet` ok。验证二进制 `apps/desktop/src/bin/p5-verify.rs`；报告 `docs/reports/p5-example-validation.md`。遗留：主窗口尚未装配 Shell 插件 Dock 面板（沿用 P0-05 JS DockArea PoC）；Windows D3D11 重绘延迟已知。 |
| P6 | 独立进程插件与 IPC | `implemented`（2026-12-29 主进程管理器接入） | `crates/astra-plugin-process` 28 单测 + 新增 `ProcessPluginManager`（`instance_id → plugin_id` 权威映射 + `IpcPermissionGate` + `ProcessSupervisor` + 真实 spawn/握手/请求/心跳/shutdown_all）；`apps/plugin-host/tests/e2e.rs` 3 项端到端通过（含未授权拒绝与授权请求）；`AppServices` 接入并定位 `astra-plugin-host`，退出时回收全部进程插件。遗留：仅 Windows 实测，macOS/Linux 传输未验证 |
| P7 | 产品化与生态 | `integration-ready`（性能基线与 Windows 安装包已实测；签名/真机 GUI 待完成） | 已完成：模板、开发者 CLI、安装/升级/回滚（`astra-plugin-install`，8 单测）、安全测试报告、三平台 CI 全绿、发布流程文档、性能基线真实测量（见 `docs/reports/performance-baseline.md`）、**Windows NSIS 安装包实测生成与 SHA-256 校验**（`astra-desktop_0.1.0_x64-setup.exe` 8,246,691 bytes，SHA-256 `29b79df...`；`verify-package.bat`/`.sh` 已修正为兼容 cargo-packager 0.11 根目录产物）。**未完成：** macOS/Linux 安装包真机生成、代码签名/公证、目标设备与性能预算、跨平台 GUI 冒烟、在线市场/供应链安全。 |

---

## 2. 核心技术能力状态（对应 `实施规划.md` 第 21 节表格）

| 项目 | 当前状态 | 下一步 | 证据/备注 |
|---|---|---|---|
| GPUI Kit 1.0 技术路线 | `implemented`（P0 验证） | — | `gpui-kit 1.0.0` 在 Rust 1.100.1 下编译通过；窗口启动/退出用户确认 |
| GPUI Shell 1.0 集成 | `implemented`（P0 验证） | — | `gpui-shell 1.0.0` 与 gpui-kit 共享 gpui 0.3.0；官方标注 M0/Preview；shell-poc 端到端用户确认 |
| Shell Runtime 线程模型 | `implemented`（约束已核实并遵守） | — | 源码确认 `ShellRuntime` 为 `Rc`、`!Send + !Sync`；`ShellRuntimeOwner` 由 UI Adapter 持有 |
| HostModule 集成 | `implemented`（P0-04 端到端） | 补齐 workspace/event/notification API | `astra` HostModule 6 个 API 已注册，非法参数拒绝验证 |
| Dock Panel 插件贡献 | `implemented`（P0-05 端到端） | P5 示例插件端到端确认 | JS `DockArea`/`add_panel`/`remove_panel` 用户确认 |
| Astra Workspace 模型 | `integration-ready` | 接入应用持久化链路 | DTO + Split/Tabs 布局，6 单测；未被应用使用 |
| Astra Plugin Manager | `implemented`（P2 接入） | 50 单测 + 应用启动/关闭编排集成，实测发现示例插件 |
| Astra Permission Manager | `implemented`（P3 完成） | 29 单测；P3-05 映射 + P3-08 UI 已落地，见 docs/architecture/permission-capability-and-ui.md |
| Astra Host API | `implemented`（P4 完成） | —（P5 示例插件端到端确认） | `crates/astra-host-api` 25 单测；9 个 API 全部注册并接入真实服务，权限检查强制走共享 `PermissionManager` |
| Shell UI Contribution | `implemented`（示例插件验证通过） | 19 单测 + panel_bridge；P5 示例端到端见 docs/reports/p5-example-validation.md |
| Process Plugin | `implemented`（Windows 实测） | 28 单测 + e2e 3（含主进程管理器与权限闸门）；已接入 `AppServices`；macOS/Linux 传输未实测 |
| Windows 完整支持 | `integration-ready`（CI 编译/测试/release 通过；GUI 实测见 §4） | 跨平台 GUI 验收 | Windows 本地 GUI 与 CI 全通过 |
| macOS 完整支持 | `integration-ready`（CI 全绿；无真机 GUI） | macOS GUI 验收 | CI run `52417388091` Check/Test/Lint + release build 均通过（macos-15-intel） |
| Linux Wayland 支持 | `integration-ready`（CI 全绿；无 GUI） | Wayland 运行时单独验证 | Ubuntu CI run `52417388091` Check/Test/Lint + release build 通过 |
| Linux X11 支持 | `integration-ready`（CI 全绿；无 GUI） | X11 运行时单独验证 | 同上；未区分 Wayland/X11 做 GUI 验证 |

---

## 3. 仓库文件状态

| 路径 | 存在性 | 状态 | 备注 |
|---|---|---|---|
| `README.md` | ✅ 存在 | — | 仅一行标题，待补充 |
| `实施规划.md` | ✅ 存在 | — | 架构基线 |
| `Cargo.toml`（根） | ✅ 存在 | `implemented` | Workspace 根 + 锁定 gpui-kit/gpui-shell 1.0.0 |
| `Cargo.lock` | ✅ 存在 | `implemented` | gpui 0.3.0 无重复冲突 |
| `rust-toolchain.toml` | ✅ 存在 | `implemented` | 锁定 1.100.1 |
| `AGENTS.md` | ✅ 存在 | — | §19.1 Code Agent 首要规则来源 |
| `apps/desktop/` | ✅ 存在 | `implemented` | main.rs 委托 `ui_gpui::run()`；run() 走完整启动/关闭编排（AppServices + on_app_quit） |
| `adapters/ui-gpui/` | ✅ 存在 | `implemented` | ShellRuntimeOwner / host_api / panel_bridge / services / capability_bridge / PermissionsView；暴露真实注册表与共享权限管理器 |
| `crates/astra-core/` | ✅ 存在 | `implemented` | ID + 错误体系，9 单测 |
| `crates/astra-application/` | ✅ 存在 | `implemented` | 启动/关闭真实编排（StartupContext + run_startup/run_shutdown），11 单测；config/storage/events/workspace 全部接入 |
| `crates/astra-config/` | ✅ 存在 | `implemented` | 7 单测；已接入启动编排（加载/恢复/首次写入） |
| `crates/astra-diagnostics/` | ✅ 存在 | `implemented` | 6 单测；已接入启动编排（逐阶段日志） |
| `crates/astra-event/` | ✅ 存在 | `implemented` | 6 单测；已接入（ApplicationStarted/Stopping 发布） |
| `crates/astra-command/` | ✅ 存在 | `implemented` | 8 单测；经 ui-gpui services 注入 Host API |
| `crates/astra-storage/` | ✅ 存在 | `implemented` | 6 单测；已接入（五类目录 + 迁移记录） |
| `crates/astra-workspace/` | ✅ 存在 | `implemented` | 6 单测；已接入（加载/创建/持久化） |
| `crates/astra-plugin/` | ✅ 存在 | `implemented` | 50 单测；已接入应用启动/关闭编排 |
| `crates/astra-plugin-permissions/` | ✅ 存在 | `implemented` | P3-01~P3-08：权限分类/声明/授权记录/策略检查/撤销/审计/Shell Capability 映射/UI 模型，29 单测，仅依赖 serde |
| `crates/astra-host-api/` | ✅ 存在 | `implemented` | 25 单测；9 个 API + 权限强制 + 版本兼容 + 服务契约（WorkspaceProvider/EventSubscriber/Notifier） |
| `crates/astra-shell-ui/` | ✅ 存在 | `implemented`（模块级） | 19 单测；端到端未验证 |
| `crates/astra-plugin-process/` | ✅ 存在 | `implemented` | 28 单测 + `ProcessPluginManager` 主进程管理；已接入 AppServices |
| `crates/astra-plugin-install/` | ✅ 存在 | `implemented`（模块级） | 8 单测 + 安全测试 |
| `apps/plugin-host/` | ✅ 存在 | `implemented` | e2e 3 通过（含主进程管理器授权/回收） |
| `apps/plugin-tools/` | ✅ 存在 | `implemented` | CLI：validate/check-api/check-permission/checksum |
| `plugins/examples/` | ✅ 存在 | `implemented` | P0 四个插件已手动确认；p5-* 四个已端到端确认，见 `docs/reports/p5-example-validation.md` |
| `templates/` | ✅ 存在 | `implemented` | shell-plugin / process-plugin 模板 |
| `.github/workflows/ci.yml` | ✅ 存在 | `implemented`（三平台 CI 实跑通过） | Windows/macOS/Linux 的 fmt/clippy/test/release build 均已取得通过记录；Ubuntu 增加系统依赖安装步骤（commit `99c6da6`），见 `docs/reports/platform-validation.md` |
| `docs/architecture/` | ✅ 存在 | — | 21 份文档（P0 验证 + 各模块设计） |
| `docs/reports/` | ✅ 存在 | — | p0-validation-report / security / platform / performance |
| `docs/decisions/` | ✅ 存在 | — | ADR-001~009（§18 要求）；IPC 详细论证另见 `docs/architecture/ipc-adr.md` |
| `docs/security/` | ❌ 不存在 | — | threat-model / capability-model 待创建 |
| `docs/testing/` | ❌ 不存在 | — | test-strategy / platform-matrix 待创建 |
| `platform/` | ❌ 不存在 | — | 含 `astra-platform-api` 契约 crate（§2.3 表中有）；按需创建原则下可接受，但契约缺失 |
| `resources/` | ❌ 不存在 | — | icons/themes/locales 待创建 |
| `.ai/project-context.md` | ✅ 存在 | — | 项目上下文 + 与规划的命名偏离记录（§4） |
| `.ai/architecture-rules.md` | ✅ 存在 | — | 架构规则速查 |
| `.ai/task-plans/` | ✅ 存在 | — | 索引 README；阶段计划在项目基线中 |

---

## 4. 已验证证据清单（事实，非臆测）

1. `cargo fmt --all -- --check` 通过（2026-12-28 复核）。
2. `cargo test --workspace` **239 项全部通过**（2026-12-28 复核），含 `astra-plugin-host` e2e 2 项。分布：core 9 / application 13 / config 7 / diagnostics 6 / event 6 / command 8 / storage 6 / workspace 6 / plugin 50 / permissions 29 / host-api 25 / shell-ui 19 / plugin-process 26 / plugin-install 8 / ui-gpui 21 / plugin-host e2e 2。
3. `cargo clippy --workspace --all-targets`：**0 警告**（2026-12-28 复核；此前 `astra-plugin/registry.rs:372` unused_mut 已修复）。
4. P0-02~P0-05 手动端到端验证经用户确认（窗口、JS 执行、错误隔离、HostModule、Dock Panel），记录于 `docs/reports/p0-validation-report.md`。
5. 安全测试：Manifest 路径穿越漏洞已发现并修复（`astra-plugin::is_valid_plugin_id` 拒绝空段/连续点），记录于 `docs/reports/security-test-report.md`。
6. 依赖边界：14 个核心 crate 均不依赖 GPUI（grep 复核）；无循环依赖。
7. GPUI Kit / GPUI Shell / gpui 版本锁定无冲突（Cargo.lock 复核）。

---

## 5. 阻塞项与待决事项

| 项 | 状态 | 说明 |
|---|---|---|
| ~~应用集成层缺失~~ | ✅ 已解决（2026-12-28） | `astra-application` 真实编排 + `ui-gpui` AppServices 接入；P1 闭环 |
| Host API 缺口 | ✅ 已解决（2026-12-28） | 9 个 API 全部注册并接入真实服务；`PermissionManager` 跨调用共享 |
| Shell Capability 映射 | ✅ 已解决（2026-12-28） | `capability_bridge.rs` 映射已批准授权到真实 `gpui_shell::Capabilities`；撤销后需重载已冻结视图 |
| 权限 UI（P3-08） | ✅ 已解决（2026-12-28） | `ui_model.rs` + `PermissionsView` + 集成测试，主窗口已挂载 |
| 示例插件端到端 | ✅ 已解决（2026-12-28） | 四个 p5-* 插件真实 GUI + Host API 分发验证，见 docs/reports/p5-example-validation.md |
| astra-plugin 注册表接入 | ✅ 已解决（2026-12-28） | `InitializePluginMetadata` 已执行真实发现/校验/状态推进/权限声明注入；`DisablePlugins` 已执行状态机卸载 |
| ADR / AGENTS.md / .ai 上下文文件 | ✅ 已解决（2026-12-28） | ADR-001~009 + `AGENTS.md` + `.ai/project-context.md` / `architecture-rules.md` / `task-plans/README.md`；命名偏离见 project-context §4 |
| crate 命名偏离 | ✅ 已记录（2026-12-28） | 详见 `.ai/project-context.md` §4（规则 E 偏离记录） |
| 跨平台真机 | 🟡 中 | CI 编译/测试/release 三平台均通过；GUI 运行时（macOS 真机、Linux Wayland/X11）未验证 |
| ~~clippy 警告~~ | ✅ 已解决（2026-12-28） | registry.rs:372 unused_mut 已修复，clippy 0 警告 |
| 安装包/签名/目标设备预算 | 🟡 中 | Windows NSIS 已实测生成+校验；macOS/Linux 安装包、签名/公证、目标设备与预算待完成 |

---

## 6. 下一步建议（按优先级）

1. ~~修正状态文档~~（已完成）。
2. ~~补应用集成层~~（已完成，2026-12-28）。
3. ~~补 Host API 缺口~~（已完成，2026-12-28）。
4. ~~补 P3-05 Shell Capability 映射与 P3-08 权限 UI~~（已完成，2026-12-28）。
5. ~~补 ADR-001~009 与 AGENTS.md / .ai 上下文文件~~（已完成，2026-12-28）。
6. ~~接入 P2 插件注册表~~（已完成，2026-12-28）。
7. ~~手动确认 p5-* 示例插件~~（已完成，2026-12-28）。
8. ~~修掉 clippy 警告~~（已完成）。
9. 跨平台：在 macOS/Linux 跑 CI 同一组验证，记录真实结果。