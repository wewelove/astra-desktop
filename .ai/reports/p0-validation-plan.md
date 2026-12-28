# Astra Desktop — P0 技术验证计划

**项目：** Astra Desktop  
**架构基线：** `实施规划.md`（第 7 章 P0：GPUI Kit 1.0 + GPUI Shell 技术验证）  
**计划日期：** 2026-12-17  
**计划人员：** Codex Agent  
**执行原则：** 仅做 P0 技术验证规划，**不**直接实施 P1–P7；不大规模修改现有项目；不引入 Rune；不虚构上游 API；不将设计标记为已实现。

---

## 1. 计划目标

验证 Astra 选择的 UI 与脚本插件技术路线（Rust + GPUI Kit 1.0 + GPUI Shell）真实可用，形成可复现的编译、运行、测试证据。P0 是整个项目的技术闸门：未通过 P0，不得大规模建设 Shell 插件系统（P2–P5）。

---

## 2. 前置条件（必须先满足）

依据仓库审计（`.ai/reports/repository-audit.md`）与依赖兼容性审计（`docs/architecture/dependency-audit.md`），在启动 P0-02 之前必须完成：

1. 锁定 `rust-toolchain.toml`（建议 ≥1.98，参考 1.100.1 已验证可编译 gpui-kit 1.0.0）。
2. `cargo check -p gpui-kit -p gpui-shell` 在锁定工具链上通过（消除 `trim_prefix_suffix` 不稳定特性错误）。
3. 仓库添加根 `Cargo.toml`（Workspace 定义）与 `Cargo.lock`。

> 若工具链升级后仍无法编译，则 P0 进入 `blocked` 状态，需提交证据与替代方案（见“风险与阻塞项”），不得强行进入 P1。

---

## 3. P0 子任务计划

P0 共 6 个子任务（对应 `实施规划.md` P0-01 ~ P0-06）。每个子任务包含目标、交付物、验收标准、状态。

### P0-01：环境和依赖核验

**目标：** 确认 Rust 工具链、Cargo、GPUI Kit 1.0、GPUI Shell 1.0 的真实版本与互兼性；确认 Windows（当前开发平台）构建可用；记录 macOS / Linux 构建状态与阻塞项。

**交付物：**
- `docs/architecture/dependency-audit.md`（已创建，随本计划同步输出）
- 仓库根 `Cargo.toml`（Workspace 定义、`[workspace.dependencies]` 锁定 gpui-kit / gpui-shell）
- `Cargo.lock`
- `rust-toolchain.toml`

**验收标准：**
- [ ] `gpui-kit = "=1.0.0"`、`gpui-shell = "=1.0.0"` 已锁定
- [ ] `cargo check --workspace` 通过（无不稳定特性错误）
- [ ] `cargo tree` 显示 gpui 仅一个版本（0.3.0），无冲突
- [ ] 当前开发平台构建状态有记录；macOS / Linux 阻塞项明确记录（不强制通过）

**状态：** `not-validated`（依赖版本已验证，编译待工具链升级后确认）

---

### P0-02：最小 GPUI Kit 桌面应用

**目标：** 在 `apps/desktop` + `adapters/ui-gpui` 中创建最小可运行桌面应用，验证 GPUI Kit 1.0 真实可用。

**交付物：**
- `apps/desktop/Cargo.toml`、`apps/desktop/src/main.rs`
- `adapters/ui-gpui/Cargo.toml`、`adapters/ui-gpui/src/lib.rs`（含 `ShellRuntimeOwner` 预留结构，不依赖 Shell 尚未实现 API）
- 最小运行截图（可选，若平台支持）
- 构建日志

**验收标准：**
- [ ] 应用能够启动，窗口正常显示
- [ ] 退出时无明显资源泄漏或崩溃
- [ ] UI 代码仅位于 UI Adapter；核心模块不依赖 GPUI
- [ ] `cargo check -p astra-desktop-app -p ui-gpui` 通过

**状态：** `not-validated`

> 限制：此处仅创建 P0 验证所需的最小 UI Adapter，不一次性建立 `crates/*` 全套核心模块（属 P1 范围）。

---

### P0-03：GPUI Shell Runtime 验证

**目标：** 创建最小 Shell Runtime，验证 Runtime 创建、JS 文件加载、JS 函数执行、脚本错误捕获、插件禁用、插件卸载。

**交付物：**
- `adapters/ui-gpui/src/shell/runtime_owner.rs`（Runtime 创建/生命周期，由 UI 层持有）
- `adapters/ui-gpui/src/shell/plugin_loader.rs`（JS 加载）
- Shell Runtime PoC 测试用例
- Runtime 生命周期测试、错误处理报告

**验收标准：**
- [ ] JS 可以执行
- [ ] 脚本异常**不会导致 Astra 主程序直接退出**
- [ ] 插件卸载后不再接受该插件调用
- [ ] Runtime 线程约束得到验证（不将 Runtime 作为普通 `Send + Sync` 跨线程共享）

**状态：** `not-validated`

> 架构约束：`ShellRuntimeOwner` 由 `adapters/ui-gpui` 内部持有，**不得**暴露给 `astra-application`；`astra-plugin` 不持有 GPUI Window / GPUI Context / Shell Runtime。

---

### P0-04：HostModule 验证

**目标：** 实现最小 HostModule，验证 JS 调用 Rust、参数传递、返回数据、错误返回、非法参数、未授权调用。

**交付物：**
- `adapters/ui-gpui/src/shell/host_bridge.rs`（最小 HostModule）
- HostModule API 验证文档
- 参数与返回值示例

**首期 HostAPI（最小）：**
```text
astra.getVersion()
astra.log()
```

**验收标准：**
- [ ] JS 可以调用 Rust Host API
- [ ] Rust 可以返回纯数据（可序列化）
- [ ] 不需要把 GPUI 对象暴露给 JS
- [ ] 未授权调用可以被拒绝

**状态：** `not-validated`

> 注意：以上 `astra.getVersion()` / `astra.log()` 为 Astra 自定义 Host API，**不是** GPUI Shell 官方现成 API，必须基于锁定版本的真实 HostModule 注册方式实现。

---

### P0-05：Dock Panel 验证

**目标：** 实现一个 JS 插件贡献的最小面板，验证加载、显示、更新、关闭、卸载、恢复。

**交付物：**
- `plugins/examples/hello-panel/`（Hello Panel 插件，JS 脚本）
- `adapters/ui-gpui/src/dock/`（Dock Panel Adapter 预留）
- Dock 集成 PoC、面板生命周期说明

**验收标准：**
- [ ] 插件能够贡献可见面板
- [ ] 面板卸载后 UI 资源被释放
- [ ] 不需要把 GPUI 内部类型传递给插件业务逻辑

**状态：** `not-validated`

---

### P0-06：技术风险评估

**目标：** 输出 Shell Preview 功能差距、Runtime 线程约束、二进制体积影响、权限模型差距、命令与快捷键贡献能力差距、跨平台差异、性能初步测量、可替代方案。

**交付物：**
- `docs/architecture/shell-runtime-validation.md`
- `docs/architecture/shell-risk-assessment.md`
- `docs/reports/p0-validation-report.md`（汇总全部 P0 验证结果）

**验收标准：**
- [ ] Shell Preview/M0 功能差距有明确记录
- [ ] Runtime 线程约束有真实验证证据
- [ ] 可替代方案（若 Shell 不可用）有分析

**状态：** `not-validated`

---

## 4. P0 验收标准（全部通过才允许进入 P1）

| # | 验收项 |
|---|---|
| 1 | GPUI Kit 1.0 编译成功 |
| 2 | GPUI Shell 1.0 兼容性确认 |
| 3 | 原生窗口成功启动 |
| 4 | JS 插件成功加载 |
| 5 | HostModule 成功调用 |
| 6 | JS 异常不会导致宿主崩溃 |
| 7 | Dock Panel 成功显示 |
| 8 | 插件卸载能够释放资源 |
| 9 | 目标平台至少完成当前开发平台验证 |
| 10 | 其他平台的阻塞项有明确记录 |

**P0 退出条件：** 形成真实编译、运行和测试证据，而不是只有设计文档。

---

## 5. 预计修改/新增文件清单（P0 范围）

> 本清单仅为 P0 技术验证所需的最小文件，**不**包含 P1–P7 的完整 Workspace 与核心模块。

| 文件 | 类型 | 所属任务 | 说明 |
|---|---|---|---|
| `Cargo.toml`（根） | 新增 | P0-01 | Workspace 定义、`[workspace.dependencies]` 锁定 gpui-kit / gpui-shell |
| `Cargo.lock` | 新增 | P0-01 | 锁定依赖 |
| `rust-toolchain.toml` | 新增 | P0-01 | 锁定 Rust 工具链（≥1.98，参考 1.100.1） |
| `.gitignore` | 新增 | P0-01 | 忽略 target/ 等 |
| `rustfmt.toml` | 新增 | P0-01 | 统一格式 |
| `clippy.toml` | 新增 | P0-01 | 统一 lint |
| `apps/desktop/Cargo.toml` | 新增 | P0-02 | 最小桌面应用 crate |
| `apps/desktop/src/main.rs` | 新增 | P0-02 | 应用入口 |
| `adapters/ui-gpui/Cargo.toml` | 新增 | P0-02 | UI Adapter crate |
| `adapters/ui-gpui/src/lib.rs` | 新增 | P0-02 | UI Adapter 库入口 |
| `adapters/ui-gpui/src/shell/runtime_owner.rs` | 新增 | P0-03 | Shell Runtime 持有者（预留） |
| `adapters/ui-gpui/src/shell/plugin_loader.rs` | 新增 | P0-03 | JS 插件加载器（预留） |
| `adapters/ui-gpui/src/shell/host_bridge.rs` | 新增 | P0-04 | HostModule 桥接（预留） |
| `adapters/ui-gpui/src/dock/` | 新增 | P0-05 | Dock Panel 适配器（预留） |
| `plugins/examples/hello-panel/` | 新增 | P0-05 | Hello Panel 插件示例 |
| `docs/architecture/dependency-audit.md` | 新增 | P0-01 | 已创建（依赖兼容性审计） |
| `docs/architecture/shell-runtime-validation.md` | 新增 | P0-03 | Shell Runtime 验证报告 |
| `docs/architecture/shell-risk-assessment.md` | 新增 | P0-06 | Shell 风险评估 |
| `docs/reports/p0-validation-report.md` | 新增 | P0-06 | P0 验证汇总报告 |
| `.ai/implementation-status.md` | 新增 | 全阶段 | 实现状态追踪（已在审计中初步建立） |

**不在本阶段创建的文件（属 P1–P7）：** `crates/*` 全套核心模块、`platform/*`、`apps/plugin-host`、`docs/` 其余子目录、`.github/` CI 流程等。

---

## 6. 验证命令

在仓库根目录（建立 Workspace 后）执行：

```bash
# 格式检查
cargo fmt --all -- --check

# 编译检查（全 Workspace，P0 阶段 Workspace 尚未完整，可先 -p 指定 crate）
cargo check -p gpui-kit -p gpui-shell
cargo check -p astra-desktop-app -p ui-gpui   # P0-02 后

# 静态检查
cargo clippy --workspace --all-targets

# 测试
cargo test --workspace

# 依赖树（检查 gpui 版本是否冲突）
cargo tree -i gpui
cargo tree -p gpui-kit
cargo tree -p gpui-shell

# 锁定依赖再检查
cargo check --locked
```

> P0-01 阶段可先在探测工程上运行 `cargo add gpui-kit@1.0.0 gpui-shell` + `cargo check` 验证依赖兼容；正式仓库建立 Workspace 后再运行上述命令。

---

## 7. 风险与阻塞项

| # | 风险/阻塞 | 等级 | 现状与证据 | 应对 |
|---|---|---|---|---|
| R1 | Rust 工具链 1.96.0 无法编译 gpui-kit 1.0.0（`trim_prefix_suffix` 不稳定） | 🔴 阻塞 | `cargo check` 真实失败（见 `docs/architecture/dependency-audit.md`） | 升级 `rust-toolchain.toml` 至 ≥1.98 / 1.100，重新 `cargo check` |
| R2 | GPUI Shell 为 M0 / Preview，脚本 API 预期变更，非稳定接口 | 🟠 高 | 官方文档 `gpui-kit.com/shell` 标注 M0；`实施规划.md` 第 4.6 节已列为关键风险 | P0 作为技术闸门，验证后再决定是否锁定 Shell 版本；勿将其视为成熟插件平台 |
| R3 | GPUI 自身为 0.x（0.3.0），API 可在小版本变更 | 🟡 中 | gpui-kit 承诺在 1.x 小版本中同步 GPUI 变更并附迁移说明 | 升级 gpui-kit 时阅读 release notes，勿盲目升级 |
| R4 | 跨平台构建未验证（当前仅 Windows 可用） | 🟡 中 | 审计仅在 Windows 上解析依赖 | P0-01 记录 macOS / Linux 阻塞项，不强制通过 |
| R5 | 编译耗时长（800+ 传递依赖） | 🟢 低 | 探测工程解析 800+ 包 | CI 中按平台分任务，分配足够构建时间 |

**阻塞判定：** 若 R1 升级工具链后 `cargo check` 仍失败，P0 状态标记为 `blocked`，需提交证据与替代方案，暂不进入 P1。

---

## 8. 下一步执行建议

1. **立即执行：** 在仓库根创建 `rust-toolchain.toml`（锁定 ≥1.98，参考 1.100.1）、根 `Cargo.toml`（Workspace + `[workspace.dependencies]`）、`Cargo.lock`、`.gitignore`、`rustfmt.toml`、`clippy.toml`。
2. **执行 `cargo check -p gpui-kit -p gpui-shell --locked`：** 若通过，R1 解除；若失败，记录错误并评估替代方案，P0 标记 `blocked`。
3. **通过后进入 P0-02：** 创建 `apps/desktop` + `adapters/ui-gpui` 最小 GPUI 应用，验证窗口启动与退出。
4. **依次执行 P0-03 ~ P0-06，** 产出 Shell Runtime、HostModule、Dock Panel PoC 与风险评估。
5. **全部 P0 验收通过后**，方可建议进入 P1（完整 Cargo Workspace 与核心模块）。

**本阶段不实施 P1–P7，不创建 `crates/*` 核心模块，不建立完整工程基座。**
