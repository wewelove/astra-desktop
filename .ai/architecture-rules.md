# Astra Desktop — 架构规则速查

摘要自 `实施规划.md` §0.2、§1.3、§2.4、§16.3 与 `AGENTS.md`；完整基线以 `实施规划.md` 为准。

## 依赖方向
```text
UI / Platform / Runtime Adapter → Application → Domain / Contracts
```
- 核心 crate 不得依赖 GPUI / GPUI Kit / GPUI Shell / GPUI Window / Context / View。
- 核心 crate 不得直接调用 Windows / Cocoa / AppKit / Wayland / X11 原生 API。
- `astra-plugin-api` / `astra-host-api` 不得依赖 GPUI；`astra-plugin` 不得依赖 `ui-gpui`；`astra-application` 不得依赖具体平台实现。
- 禁止循环依赖；每个阶段用依赖图检查。

## Runtime 与线程
- `ShellRuntime` 为 `Rc`、`!Send + !Sync`，仅由 `adapters/ui-gpui::shell::ShellRuntimeOwner` 持有（ADR-007）。
- 不得把它当作普通 `Send + Sync` 服务跨线程共享或放入全局单例。
- 不得把同进程脚本沙箱描述为 OS 级隔离；高风险插件走独立进程（ADR-004/008）。

## 插件与权限
- 插件生命周期与元数据由 `astra-plugin` 决策；不持有 Runtime。
- 权限区分：声明权限 → 用户批准权限 → 运行时可用权限；声明 ≠ 批准。
- 所有 Host API 经 `PermissionManager::check_with_audit`；Shell Capability 由已批准授权映射（ADR-005），不假设未验证的 Shell 字段。
- 权限判定不得硬编码在 UI；UI 只负责展示与转发决策。
- 不依赖 GPUI Shell 未完成的命令/快捷键/权限审批能力；由 Astra 自建。

## 工作区与持久化
- Astra 自有 `Workspace` DTO + `WorkspaceMapper`（ADR-006）；GPUI Dock 内部状态不得作为持久化格式。
- 不存在的插件面板应作为可恢复缺失记录，不破坏整个工作区。

## 工程质量
- 禁止无理由 `unwrap()`、吞掉错误、跨模块滥用公共可变状态、不受控全局单例、用户数据与插件数据混放。
- 禁止提交生成但未经验证的 API；禁止把测试跳过当成测试通过；禁止未经验证宣称 Windows/macOS/Linux 全部支持。
- 每次交付执行：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets`、`cargo test --workspace`，按 `实施规划.md` §19.4 格式汇报。

## 状态标注（规则 C）
`implemented`（代码实现 + 验收通过）/ `integration-ready`（设计完成但未集成验证）/ `not-validated`（可行性/API/行为未验证）/ `blocked` / `deprecated`。

重要变更必须新增或更新 `docs/decisions/` 下 ADR（Title/Status/Context/Decision/Alternatives/Consequences/Validation Evidence/Related Modules），状态只能为 Proposed / Accepted / Superseded / Rejected；技术验证未完成不得将 Proposed 写成 Accepted。
