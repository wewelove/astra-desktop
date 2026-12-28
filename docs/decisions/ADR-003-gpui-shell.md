# ADR-003：采用 GPUI Shell 作为脚本扩展运行时

**Status:** Accepted（附 Preview/M0 风险约束）  
**Date:** 2026-12-28  
**Related Modules:** `adapters/ui-gpui/src/shell/`、`astra-host-api`

## Context
Astra 需要为 JavaScript/TypeScript 扩展提供同进程 QuickJS Runtime，以贡献面板并调用受控 Host API（§1.4、§4.6）。GPUI Shell 1.0.0 官方标注 Preview / M0，部分贡献注册与管理能力仍未完成。

## Decision
采用 `gpui-shell = "=1.0.0"` 作为 Shell 插件运行时；不假设未实现的命令/快捷键/权限审批能力，Astra 自建插件管理、权限、命令与卸载清理。不引入 Rune，不留 Rune 兼容层。

## Alternatives
- Rune Language：规划明确排除。
- 独立进程运行所有插件：失去轻量同进程面板与低延迟 Host API 能力，仅用于高风险插件。

## Consequences
- `ShellRuntime` 为 `Rc`、`!Send + !Sync`，只能由 UI 层持有（见 ADR-007）。
- 同进程沙箱不等于 OS 级进程隔离，高风险插件须使用进程插件（ADR-008）。
- P0 发现并记录了即时重绘延迟与 Dock 单面板关闭约束。

## Validation Evidence
- `docs/reports/p0-validation-report.md`：P0-03 JS 执行/错误隔离、P0-04 HostModule、P0-05 Dock Panel 端到端用户确认。
- `docs/architecture/shell-risk-assessment.md`：八项风险逐项证据。
