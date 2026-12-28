# AGENTS.md

本文件为 Code Agent 在 Astra Desktop 仓库工作的首要规则来源。  
架构基线：`实施规划.md`；当前真实状态：`.ai/implementation-status.md`。

## 开始任何任务前（必须执行）

1. 读取 `实施规划.md`（特别是 §0.2 执行规则、§1.3 架构约束、§21 风险清单）。
2. 读取 `.ai/project-context.md`、`.ai/architecture-rules.md`、`.ai/implementation-status.md`。
3. 查看 `docs/decisions/` 下 ADR 与 `docs/architecture/` 相关设计文档。
4. 检查 `Cargo.toml`、`rust-toolchain.toml`、`Cargo.lock` 与现有源码，**禁止在未检查仓库的情况下重建项目**。

## 不可违反的硬约束

- **规则 B：不虚构 API**。依赖 `gpui-kit`、`gpui-shell`、`gpui` 的代码必须以锁定版本真实 API 为依据：查 `docs/gpui-kit/` 源码或 crates.io 源码 → 最小 PoC → `cargo check`/`cargo test` → 再纳入架构。
- **规则 C：标明实现状态**。只用 `implemented` / `integration-ready` / `not-validated` / `blocked` / `deprecated`。仅创建 struct/trait/目录/配置不代表 `implemented`；阶段完成要求能力串联并有测试/运行证据。
- **规则 D：小步交付**。先最小可运行实现，再 `cargo fmt --all`、`cargo clippy --workspace --all-targets`、`cargo test --workspace`，最后更新文档并汇报。
- **规则 E：不擅自改变架构**。发现设计不可行时，说明原因 + 证据 + 替代方案 + 影响，等待确认，重要变更写 ADR。
- **UI 隔离**：`astra-core`、`astra-application`、`astra-config`、`astra-diagnostics`、`astra-event`、`astra-command`、`astra-storage`、`astra-workspace`、`astra-plugin*`、`astra-host-api`、`astra-shell-ui` 均不得依赖 GPUI / GPUI Kit / GPUI Shell。所有 GPUI 代码只在 `adapters/ui-gpui`。
- **Shell Runtime 归属**：`Rc<ShellRuntime>`（`!Send + !Sync`）只由 `adapters/ui-gpui::shell::ShellRuntimeOwner` 创建与持有，不得跨线程共享或暴露给 Application 层（ADR-007）。
- **不引入 Rune**，不建 Rune 兼容层。
- **双重权限校验**：所有 Host API 必经 `astra_host_api::HostApi::check_permission`（`PermissionManager::check_with_audit`）；Shell 侧能力由 `capability_bridge` 从已批准授权映射（ADR-005）。
- **沙箱边界诚实**：同进程 QuickJS 沙箱 ≠ OS 级进程隔离；高风险插件走独立进程（ADR-008）。
- **工作区持久化**：Astra 自有 DTO + `WorkspaceMapper`，不得序列化 GPUI Dock 内部对象（ADR-006）。
- **工程质量**：禁止无理由 `unwrap()`、吞错误、核心模块依赖 UI、不受控全局单例、权限硬编码在 UI、把测试跳过当测试通过、未经验证宣称全平台支持。

## 常用命令

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo check --workspace
```

手动验证二进制（PoC，见 `docs/reports/p0-validation-report.md`）：

```powershell
cargo run -p astra-desktop-app --bin astra-desktop
cargo run -p astra-desktop-app --bin shell-poc
cargo run -p astra-desktop-app --bin shell-poc -- --broken
cargo run -p astra-desktop-app --bin shell-poc -- --dock
cargo run -p astra-desktop-app --bin host-api-poc
```

设置 `ASTRA_DATA_DIR` 可隔离运行期数据目录（config/logs/workspaces），用于测试与手动验证。

## 仓库结构速览

- `apps/desktop`：Composition Root（`main.rs` → `ui_gpui::run()`）。
- `adapters/ui-gpui`：GPUI UI、ShellRuntimeOwner、HostModule、权限 UI、服务装配。
- `crates/`：14 个纯 Rust 核心/插件/工具 crate，详见 `实施规划.md` §2.3 与 `.ai/project-context.md` 的命名偏离记录。
- `apps/plugin-host`、`apps/plugin-tools`：进程插件宿主与开发者 CLI。
- `plugins/examples/`、`templates/`：示例插件与模板。
- `docs/decisions/`：ADR-001~009 + `docs/architecture/ipc-adr.md`。

## 汇报格式

按 `实施规划.md` §19.4：Task / Changes / Architecture / Validation / Status / Known Issues / Next Steps / Architecture Deviations。
