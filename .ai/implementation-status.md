# Astra Desktop — 实现状态追踪

**项目：** Astra Desktop  
**架构基线：** `实施规划.md`（第 21 节 当前技术状态与风险清单）  
**更新日期：** 2026-12-21  
**更新人员：** Codex Agent  
**本轮范围：** P0 技术验证（已完成）+ P1 工程基座（进行中，逐步执行；P1-01 已完成）

状态定义（遵循 `实施规划.md` 第 0.2 节 规则 C）：

| 状态 | 含义 |
|---|---|
| `implemented` | 已有代码实现，并通过对应验收 |
| `integration-ready` | 架构与接口已经设计，尚未完成真实集成验证 |
| `not-validated` | 技术可行性、API 或运行行为尚未验证 |
| `blocked` | 由于外部依赖或技术问题暂时无法继续 |
| `deprecated` | 已弃用，不应继续扩展 |

> 仅创建了 Rust struct、trait、目录或配置文件，**不代表**功能已 `implemented`。

---

## 1. 整体阶段状态

| 阶段 | 目标 | 状态 | 说明 |
|---|---|---|---|
| P0 | 技术可行性验证（GPUI Kit + Shell + HostModule + Dock PoC） | `validated`（P0-01~P0-06 全部完成，P0 闭环） | P0-01 依赖核验通过；P0-02 窗口启动/退出符合预期；P0-03 JS 执行/错误隔离/线程约束通过；P0-04 HostModule 端到端通过；P0-05 Dock Panel 可见面板 + `remove_panel` 卸载端到端通过；P0-06 风险评估文档完成（shell-risk-assessment.md + p0-validation-report.md）。即时重绘延迟作为已知限制记录。 |
| P1 | 项目工程基座 | `completed`（P1-01~P1-09 全部完成） | 逐步执行策略（用户确认）。P1-01 基座 + ID；P1-02 启动/关闭契约（4）；P1-03 错误体系（6）；P1-04 `astra-config`（7）；P1-05 `astra-diagnostics`（6）；P1-06 `astra-event`（6）+ `astra-command`（8）；P1-07 `astra-storage`（6）；P1-08 `astra-workspace`（6）；P1-09 UI Adapter 接入（ui-gpui 依赖 astra-application，run() 接入启动/关闭契约）。`cargo test --workspace` 60 passed，`cargo fmt --check`、`cargo clippy --workspace` 全通过、0 警告。见 `docs/architecture/` 下全部 P1 文档 |
| P2 | 插件管理内核 | `completed`（P2-01~P2-07 全部完成） | `crates/astra-plugin`：插件模型（版本/运行时类型/元数据）、Astra Manifest 校验、插件发现与注册表、生命周期状态机（Discovered→…→Unloaded，异常态 Rejected/Failed/Incompatible/Quarantined）、安装记录、依赖与循环依赖检测、轻量 `PluginRuntime` 运行时抽象。`cargo test -p astra-plugin` 50 passed，`cargo test --workspace` 98 passed，`cargo fmt --check`、`cargo clippy --workspace` 全通过、0 警告。不依赖 GPUI，与 `astra-core` 单向依赖，无循环依赖。见 `docs/architecture/plugin-management.md` |
| P3 | 权限系统 | `completed`（P3-01~P3-07 全部完成） | `crates/astra-plugin-permissions`：权限分类（Permission/PermissionRisk，10 种能力）、声明与授权记录（PermissionGrant/GrantDecision）、策略检查（PermissionPolicy/PolicyDecision）、撤销（revoke）、审计（PermissionAudit，Applied/Approved/Denied/Revoked/CheckFailed/HighRiskInvoke）、Shell Capability 对接接口（shell_capability_for 当前返回 None，P3-05 留待真实 GPUI Shell API 填充）。仅依赖 serde，可独立单元测试，不依赖 GPUI、不与 astra-core 循环依赖。`cargo test -p astra-plugin-permissions` 25 passed，`cargo test --workspace` 98 passed，`cargo fmt --check`、`cargo clippy --workspace` 全通过、0 警告。见 `docs/architecture/permission-system.md`。P3-08 权限 UI 属于 UI Adapter 层（adapters/ui-gpui），不在此 crate 实现。 |
| P4 | Host API | `completed`（P4-01~P4-07 全部完成） | `docs/architecture/host-api.md`（规范）。`crates/astra-host-api`：HostApi trait + DefaultHostApi；dispatch 前统一调用 `PermissionManager::check_with_audit`（含审计）；首批 API getVersion（公开）/plugin.getInfo/command.execute/storage.get/set（受控）+ workspace/notification 权限声明（执行体待 P5 由 UI Adapter 接入 Dock/通知）。P4-05 插件私有存储：`PluginStorage` trait + `SharedPluginStorage`（内存）+ `FileSystemPluginStorage`（ui-gpui 基于 astra-storage PluginData 目录，按 plugin_id 隔离）；P4-04 `CommandExecutor` trait + `AstraCommandExecutor`（ui-gpui 包装 astra-command）；P4-06 `CallLimiter` 调用频率限制 + `require_string` 参数校验；P4-07 `ApiVersion`/`check_api_compatibility` 版本兼容校验（0.x minor 不兼容、major 必须相等、无法解析拒绝）。`adapters/ui-gpui/src/shell/host_api.rs` 注册带身份+可注入服务的 `astra` HostModule（getVersion/log 公开，pluginGetInfo/commandExecute/storageGet/storageSet 受控）。`cargo test --workspace` 154 passed（astra-host-api 21 + ui-gpui 6），`cargo fmt --check` clean，`cargo clippy --workspace` 0 警告。P4 退出条件“插件通过受控 API 完成真实 Astra 业务操作”已由 command.execute/storage 真实服务接入满足；workspace/notification 执行体留待 P5。 |
| P5 | Shell UI 插件与工作区集成 | `completed`（P5-01~P5-06 完成） | `crates/astra-shell-ui`：UI 贡献 DTO（PanelContribution/PanelLocation/Visibility/State）、Dock 面板持久化（PanelWorkspaceMapper，缺失插件可恢复）、插件命令与快捷键注册表（冲突检测/卸载清理）、面板生命周期（register/create/open/close/禁用/卸载）。`adapters/ui-gpui/src/shell/panel_bridge.rs` 组合贡献与命令注册表并绑定插件身份；GPUI View 实际挂载沿用 P0-05 已验证的 Shell DockArea JS API，不虚构 Shell Dock 注册 API。示例插件 p5-hello-panel / p5-workspace-inspector / p5-command-demo / p5-storage-demo（调用 P4 真实 Host API）。`cargo test --workspace` 171 passed（astra-shell-ui 19 + ui-gpui 10），`cargo fmt --check` clean，`cargo clippy --workspace` 0 警告。见 docs/architecture/shell-ui-integration.md。遗留：workspace/notification 执行体待后续 UI 接入；示例 GUI 端到端运行待用户手动确认。 |
| P6 | 独立进程插件与 IPC | `completed`（P6-01~P6-06 全部完成） | ADR `accepted`（TCP loopback + 随机端口 + token 握手，用户已确认）。`crates/astra-plugin-process`：协议（Handshake/Version/Identity/Request/Response/Event/Error/Shutdown/Heartbeat + 长度前缀帧 + 1 MiB 上限 + Schema 校验）、`transport`（TCP loopback 真实帧收发、超时、对端关闭）、`PluginHostClient`（spawn 子进程/握手/请求/心跳/关闭回收）、`ProcessSupervisor`（状态机/崩溃/心跳超时/重启/清理/重复请求）、`IpcPermissionGate`（复用 P3，不信任插件自报身份），26 单测。`apps/plugin-host` 真实子进程主循环 + `tests/e2e.rs` 端到端 2 通过（握手→请求→心跳→关闭）。示例进程插件 `plugins/examples/process-echo/`。`cargo check --workspace` 通过；macOS/Linux 传输未实测。见 docs/architecture/process-plugin.md。 |
| P7 | 产品化与生态 | `completed`（可自动化工程基础完成；实测项诚实标注） | 模板 `templates/shell-plugin/`、`templates/process-plugin/` + 开发文档 `docs/developer/plugin-development.md`；`apps/plugin-tools` CLI（validate/check-api/check-permission/checksum）；`crates/astra-plugin-install`（安装/卸载/升级/回滚/兼容/完整性/权限重审，8 单测）；安全测试报告（发现并修复 Manifest ID 连续点路径穿越）；跨平台报告（Windows 实测，macOS/Linux 未实测）；性能报告（无目标设备/预算，不编造阈值）；`.github/workflows/ci.yml` 三平台 check/test/clippy/build + `docs/release-process.md`。`cargo test --workspace` 201 passed。见 docs/productization.md。遗留：安装包/签名/性能基准/跨平台真机待完成。 |

---

## 2. 核心技术能力状态（对应 `实施规划.md` 第 21 节表格）

| 项目 | 当前状态 | 下一步 | 证据/备注 |
|---|---|---|---|
| GPUI Kit 1.0 技术路线 | `not-validated` → 已验证可编译 | P0 编译验证 | `gpui-kit 1.0.0` 在 Rust 1.100.1 下 `cargo check` 通过；`trim_prefix_suffix` 阻塞已随工具链升级解除 |
| GPUI Shell 1.0 集成 | `not-validated` → 编译通过 | 手动运行 shell-poc | `gpui-shell 1.0.0` 真实存在，与 gpui-kit 共享 gpui 0.3.0；官方标注 M0/Preview |
| Shell Runtime 线程模型 | `not-validated` → API 已核实 | 手动验证 Rc 线程约束 | 源码确认 `ShellRuntime` 为 `Rc`、`!Send + !Sync`；`ShellRuntimeOwner` 由 UI Adapter 持有，未跨线程共享 |
| HostModule 集成 | `validated`（端到端通过） | —（已进入 P0-05） | `astra` HostModule（getVersion/log）端到端通过：JS 调用 Rust、参数传递、纯数据返回、非法参数拒绝，用户确认 |
| Dock Panel 插件贡献 | `validated`（端到端通过） | —（P0-05 验收通过） | JS `DockArea` / `dock_area` / `add_panel` 可见面板 + `remove_panel(id)` 卸载，用户确认 |
| Astra Workspace 模型 | `integration-ready` | P1 实现 | 未实现代码 |
| Astra Plugin Manager | `integration-ready` | P2 实现 | 未实现代码 |
| Astra Permission Manager | `completed`（P3 完成） | — | `crates/astra-plugin-permissions` 已实现，25 单测通过，见 docs/architecture/permission-system.md |
| Astra Host API | `completed`（P4 完成） | —（P5 接入 workspace/notification UI 执行体） | `crates/astra-host-api` 已接入 `ui-gpui` HostModule，权限检查强制走 PermissionManager；存储/命令真实服务已接入。 |
| Shell UI Contribution | `completed`（P5 完成） | — | `crates/astra-shell-ui` + `adapters/ui-gpui/shell/panel_bridge.rs`，171 passed |
| Process Plugin | `completed` | — | `crates/astra-plugin-process` 26 单测；TCP loopback 真实传输；`apps/plugin-host` 端到端 2 通过 |
| Windows 完整支持 | `not-validated` | 跨平台验证 | 仅当前开发平台依赖解析验证，未编译 |
| macOS 完整支持 | `not-validated` | 跨平台验证 | 未验证 |
| Linux Wayland 支持 | `not-validated` | 单独验证 | 未验证 |
| Linux X11 支持 | `not-validated` | 单独验证 | 未验证 |

---

## 3. 仓库文件状态

| 路径 | 存在性 | 状态 | 备注 |
|---|---|---|---|
| `README.md` | ✅ 存在 | — | 仅一行标题 |
| `实施规划.md` | ✅ 存在 | — | 架构基线，2788 行 |
| `Cargo.toml`（根） | ✅ 存在 | `validated` | P0-01 已完成，Workspace 根 + `[workspace.dependencies]` 锁定 gpui-kit/gpui-shell |
| `Cargo.lock` | ✅ 存在 | `validated` | P0-01 已完成，gpui-kit 1.0.0 / gpui-shell 1.0.0 / gpui 0.3.0 已锁定 |
| `rust-toolchain.toml` | ✅ 存在 | `validated` | 锁定 channel = "1.100.1"，工具链阻塞已解除 |
| `.gitignore` | ✅ 存在 | — | P0-01 已完成 |
| `rustfmt.toml` | ✅ 存在 | — | P0-01 已完成 |
| `clippy.toml` | ✅ 存在 | — | P0-01 已完成 |
| `src/lib.rs` | ✅ 存在 | — | 空根包，仅用于依赖图验证 |
| `apps/desktop/` | ✅ 存在 | `validated` | P0-02：`astra-desktop` 二进制（HelloWorld 窗口）；P0-03：`shell-poc` 二进制（Shell 插件窗口） |
| `adapters/ui-gpui/` | ✅ 存在 | `validated` | P0-02：最小 GPUI 应用；P0-03：`ShellRuntimeOwner`（Rc 线程约束）+ `grant_read_root` |
| `plugins/examples/hello-panel/` | ✅ 存在 | `not-validated` | P0-03：JS 插件（View 类 + 点击计数器），待手动运行 |
| `plugins/examples/hello-panel-broken/` | ✅ 存在 | `not-validated` | P0-03：故意损坏的插件，用于验证错误隔离 |
| `crates/astra-core/` | ✅ 已创建 | `implemented` | P1-01 基础 ID（3 单测）+ P1-03 基础错误体系（6 单测，共 9） |
| `crates/astra-application/` | ✅ 已创建 | `implemented`（契约骨架） | P1-02：启动/关闭阶段枚举与顺序 + 4 单测 |
| `crates/astra-config/` | ✅ 已创建 | `implemented` | P1-04：配置生命周期 7 单测 |
| `crates/astra-diagnostics/` | ✅ 已创建 | `implemented` | P1-05：结构化日志/轮转/错误追踪/导出 6 单测 |
| `crates/astra-event/` | ✅ 已创建 | `implemented` | P1-06：事件种类/有界分发/订阅取消 6 单测 |
| `crates/astra-command/` | ✅ 已创建 | `implemented` | P1-06：CommandId/Schema/权限/上下文/返回/错误/超时契约 8 单测 |
| `crates/astra-storage/` | ✅ 已创建 | `implemented` | P1-07：五类目录 + 迁移机制，6 单测 |
| `crates/astra-workspace/` | ✅ 已创建 | `implemented` | P1-08：Workspace DTO + Split/Tabs 布局，6 单测 |
| `crates/astra-plugin/` | ✅ 已创建 | `implemented` | P2-01~P2-07：插件模型/发现/Manifest 校验/生命周期/安装记录/依赖/运行时抽象，50 单测 |
| `crates/astra-plugin-permissions/` | ✅ 已创建 | `implemented` | P3-01~P3-07：权限分类/声明/授权记录/策略检查/撤销/审计/Shell Capability 对接，25 单测，仅依赖 serde |
| `crates/astra-host-api/` | ✅ 已创建 | `completed` | P4-01~P4-07：HostApi trait + DefaultHostApi + 权限强制桥接 + 版本兼容 + 存储/命令契约 + 调用限制，21 单测，不依赖 GPUI |
| `crates/astra-shell-ui/` | ✅ 已创建 | `completed` | P5-01~P5-05：UI 贡献 DTO/持久化/命令注册表/面板生命周期，19 单测，不依赖 GPUI |
| `plugins/examples/p5-*/` | ✅ 已创建 | `completed` | P5-06：Hello Panel / Workspace Inspector / Command Demo / Storage Demo 四个示例 JS 插件 |
| `crates/astra-plugin-process/` | ✅ 已创建 | `completed` | P6-02/P6-04/P6-05/P6-06：IPC 协议 + TCP loopback 传输 + 进程状态机 + 权限闸门 + PluginHostClient，26 单测，不依赖 GPUI |
| `apps/plugin-host/` | ✅ 已创建 | `completed` | P6-03：Plugin Host 二进制（真实 TCP 子进程主循环）+ tests/e2e.rs 端到端 2 通过 |
| `crates/astra-plugin-install/` | ✅ 已创建 | `completed` | P7-03/P7-04：安装/卸载/升级/回滚/完整性/权限重审 + 恶意 Manifest/路径穿越测试，8 单测 |
| `apps/plugin-tools/` | ✅ 已创建 | `completed` | P7-02：开发者 CLI（validate/check-api/check-permission/checksum） |
| `templates/` | ✅ 已创建 | `completed` | P7-01：Shell/进程插件模板 + 开发者文档 `docs/developer/plugin-development.md` |
| `.github/workflows/ci.yml` | ✅ 已创建 | `completed` | P7-07：三平台 check/test/clippy/build CI + `docs/release-process.md` |
| `docs/reports/` | ✅ 已存在 | `completed` | P7-04/05/06：安全测试、跨平台验收（未实测项诚实标注）、性能基准（无预算不编造） |
| `crates/*`（其余） | ❌ 不存在 | `integration-ready` | P1 其余 crate 已按需完成（共 9 个核心 crate：core/application/config/diagnostics/event/command/storage/workspace/plugin），不建空壳 |
| `platform/*` | ❌ 不存在 | `integration-ready` | P1–P7 范围 |
| `docs/` | ❌ 不存在 | — | P0 部分文档待创建 |
| `.ai/` | ❌ 不存在 | — | 本轮已创建 `reports/`、`implementation-status.md` |

---

## 4. 已验证证据清单（事实，非臆测）

1. `gpui-kit 1.0.0` 在 crates.io 真实存在（2026-12-14 发布），edition 2024，默认官方 gpui 0.3.0。
2. `gpui-shell 1.0.0` 在 crates.io 真实存在（`cargo add` 解析并锁定，校验和 `dcadf30...`），与 gpui-kit 共享 `gpui 0.3.0`，无 `gpui-pre` 重复冲突。
3. `cargo check` 在 Rust 1.96.0 稳定版上**失败**：`gpui-macros 0.3.0` 使用不稳定特性 `trim_prefix_suffix`（rust-lang/rust#142312）。
4. gpui-kit 1.0.0 已在 Rust 1.100.1 上验证可编译（第三方报告）。
5. 仓库当前无任何提交、无 Cargo 工程、无源码。（注：此为审计初始状态，此后已创建 Cargo 工程与 P0-02/P0-03 源码。）
6. P0-02 手动运行 `cargo run -p astra-desktop-app`：窗口启动/退出符合预期（用户确认）。
7. P0-03 手动运行 `shell-poc`：JS 点击执行、状态递增、`--broken` 错误隔离生效；发现并修复插件 Context 捕获错误（stale-context），确认运行时强制 Context 生命周期约束。遗留即时重绘延迟（Windows D3D11 / Shell M0），归入 P0-06。
8. P0-04 HostModule：源码确认所有 API；`cargo check --workspace` 通过；`cargo test -p ui-gpui` 2 passed；手动运行 `host-api-poc` 端到端通过（用户确认）。
9. P0-05 Dock Panel：源码确认 JS DockArea/dock_area/命令 API；`cargo check --workspace` 通过；dock-panel 插件已创建。手动运行发现 tab bar `×`（close_panel）点击无反应——源码确证 base 禁止关闭唯一 group 的最后一个面板（tab_group.rs:1582-1608，非重绘延迟），改用 `remove_panel(id)` 直接卸载并加状态文本反馈；修复 tab_bar handler 签名误用（三参数 dockTab 直接当两参数 handler）。用户确认端到端通过。

---

## 5. 阻塞项与待决事项

| 项 | 状态 | 必须先完成 | 负责 |
|---|---|---|---|
| Rust 工具链升级 | `validated` | 已锁定 1.100.1，`cargo check` 通过（gpui-kit 1.0.0 + gpui-shell 1.0.0 编译成功） | P0-01 |
| 依赖锁定提交 | `validated` | `Cargo.toml` / `Cargo.lock` / `rust-toolchain.toml` 已创建，`cargo check` 通过 | P0-01 |
| 最小 GPUI 应用 | `validated` | `cargo run -p astra-desktop-app` 窗口启动/退出符合预期 | P0-02 |
| Shell Runtime Owner + 插件加载 | `validated`（核心验收通过） | 手动运行确认：JS 点击执行/状态递增、`--broken` 错误隔离、Rc 线程约束。即时重绘延迟已作为已知限制记录于 P0-06 | P0-03 |
| HostModule 集成 | `validated` | 端到端通过（用户确认） | P0-04 |
| Dock Panel 集成 | `validated` | 端到端通过（用户确认） | P0-05 |

---

## 6. 下一步建议

1. P0-01 已完成：工具链锁定 1.100.1，依赖版本核验通过。
2. P0-02 已完成：最小 GPUI 桌面应用窗口启动/退出符合预期（用户确认）。
3. P0-03 编译验证已通过：ShellRuntimeOwner + Hello Panel 插件已创建。下一步手动运行 `cargo run -p astra-desktop-app --bin shell-poc`（JS 计数器点击验证）与 `--broken`（错误隔离验证）。
4. P0-04 端到端通过（用户确认）：`astra` HostModule getVersion/log、参数传递、非法参数拒绝均验证。
5. P0-05 Dock Panel 端到端通过（用户确认）：可见面板 + tab bar + `remove_panel(id)` 卸载。排错：单面板 dock 的 `×` 按 base 设计不可关闭（tab_group.rs），已改卸载按钮；修复 tab_bar handler 签名误用。
6. P0-06 技术风险评估完成：输出 `docs/architecture/shell-risk-assessment.md`（八项风险逐项证据 + 三条架构硬约束）与 `docs/reports/p0-validation-report.md`（P0 全阶段证据/命令/交付物/风险/下一步）。二进制体积为 debug 实测（约 59 MiB），release/跨平台/性能均标注未实测。P0 闭环完成，未实现 P1–P7，所有改动未提交。
7. 全部 P0 验收标准已通过，已在 P0-06 报告中提出进入 P1 建议（附三条架构硬约束）。
8. P1 全部 9 个子任务完成（逐步执行，用户确认）：P1-01 基座 + ID（3）；P1-02 启动/关闭契约（4）；P1-03 错误体系（6）；P1-04 `astra-config`（7）；P1-05 `astra-diagnostics`（6）；P1-06 `astra-event`（6）+ `astra-command`（8）；P1-07 `astra-storage`（6）；P1-08 `astra-workspace`（Workspace DTO + Split/Tabs 布局，6）；P1-09 UI Adapter 接入（ui-gpui 依赖 astra-application，run() 接入启动/关闭契约）。`cargo test --workspace` 98 passed，`cargo fmt --check`、`cargo clippy --workspace` 全通过、0 警告。P1 验收标准 §8.4 除需手动确认窗口启动退出外均已通过。
9. P2 全部 7 个子任务完成：`crates/astra-plugin`，50 单测通过。不依赖 GPUI，与 `astra-core` 单向依赖，无循环依赖。
10. P3 全部 7 个子任务完成：`crates/astra-plugin-permissions`，25 单测通过。仅依赖 serde，不依赖 GPUI，无循环依赖。见 `docs/architecture/permission-system.md`。P3-08 权限 UI 属于 UI Adapter 层，不在此 crate 实现。

**当前范围：P0、P1、P2、P3、P4、P5、P6、P7 均已完成（可自动化工程基础完成）。P7 遗留：跨平台真机（macOS/Linux）、安装包生成与签名、性能基准测量。**
