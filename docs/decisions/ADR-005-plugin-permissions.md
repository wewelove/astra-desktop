# ADR-005：Astra 自主管理插件权限

**Status:** Accepted  
**Date:** 2026-12-28  
**Related Modules:** `astra-plugin-permissions`、`astra-host-api`、`adapters/ui-gpui`

## Context
GPUI Shell 的 Capability 是底层运行能力控制，不替代产品级用户授权、撤销与审计（§5.3、§10.1）。Shell 的 Capability 字符串字段假设会违反规则 B。

## Decision
Astra 自建 `PermissionManager`：区分声明权限、用户批准权限、运行时可用权限；所有 Host API 执行前强制走 `check_with_audit`；撤销立即更新策略并写审计。P3-05 把已批准权限映射为 GPUI Shell 1.0.0 真实 `Capabilities` builder（双层校验）；P3-08 提供权限展示/批准/拒绝/撤销 UI。

## Alternatives
- 仅依赖 Shell Capability：无用户授权记录、无审计、无法表达工作区/通知等 Astra 业务能力。
- 仅用字符串白名单硬编码在 UI：违反 §16.3，不可审计。

## Consequences
- `Permission` 枚举 12 种能力；`PermissionManager` 在所有 HostModule 函数间共享，授权跨调用持久。
- Shell `Policy` 的 capabilities 在视图创建时冻结：撤销后已冻结视图需重载（已记录于 `docs/architecture/permission-capability-and-ui.md`）。

## Validation Evidence
- `crates/astra-plugin-permissions`：29 单测（含 ui_model）。
- `adapters/ui-gpui/src/shell/capability_bridge.rs`：4 单测，deny-by-default + 撤销后能力收回。
- `adapters/ui-gpui/tests/permissions_view.rs`：2 集成测试。
