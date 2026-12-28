# ADR-007：Shell Runtime 由 UI Adapter 持有

**Status:** Accepted  
**Date:** 2026-12-28  
**Related Modules:** `adapters/ui-gpui/src/shell/runtime_owner.rs`、`astra-application`

## Context
`gpui-shell 1.0.0` 的 `ShellRuntime::new(cx) -> Rc<Self>` 是 `Rc`、`!Send + !Sync`，依赖拥有 GPUI `App` 的线程与执行上下文；不能作为普通 `Send + Sync` 服务跨线程共享（§1.3、§4.3）。

## Decision
`ShellRuntimeOwner` 位于 `adapters/ui-gpui`，只在该层创建、持有、加载与释放 Runtime；`astra-application` 与核心 crate 永不接触 Runtime，只通过纯数据消息与桥接接口协调。

## Alternatives
- 把 Runtime 放进 `Arc<Mutex<...>>` 全局服务：编译不通过（`!Send`），且违反上游线程约束。
- 由 `astra-plugin` 持有 Runtime：违反 §2.4 依赖边界，且核心 crate 会依赖 GPUI。

## Consequences
- 线程约束由类型系统保证，单测 `runtime_owner_type_exists_and_is_thread_bound` 记录契约。
- P0-03 手动运行 `shell-poc` 实证 stale-context 错误与单 App 线程约束。

## Validation Evidence
- `adapters/ui-gpui/src/shell/runtime_owner.rs`。
- `docs/architecture/shell-runtime-validation.md`、`docs/reports/p0-validation-report.md`。
