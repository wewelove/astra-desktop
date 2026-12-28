# ADR-004：采用三种插件运行模式

**Status:** Accepted  
**Date:** 2026-12-28  
**Related Modules:** `astra-plugin`、`adapters/ui-gpui`、`astra-plugin-process`、`apps/plugin-host`

## Context
不同扩展对信任级别、隔离需求、性能与依赖的要求差异很大（§1.4）。单一运行模式无法同时满足轻量脚本面板与高风险隔离。

## Decision
最终采用三种模式：
1. **Rust Built-in**：主进程编译进程序，可信系统级功能。
2. **GPUI Shell Plugin**：主进程 QuickJS Runtime，普通扩展/脚本面板/轻量业务插件。
3. **Out-of-process Plugin**：独立进程 + IPC，高风险、重依赖、需要崩溃隔离的插件。

`astra-plugin` 管理统一元数据/状态/生命周期决策，不持有任何 Runtime。

## Alternatives
- 仅 Shell 插件：无法提供 OS 级隔离。
- 全部独立进程：普通面板延迟与开发成本过高。

## Consequences
- `PluginRuntimeType` 统一抽象共同生命周期，差异能力由各自 Adapter 实现（`PluginRuntime` 轻量抽象）。
- Shell 与 Process 共用 `astra-plugin` 管理模型与 `PermissionManager` 权限检查。

## Validation Evidence
- `crates/astra-plugin`：50 单测；`astra-plugin-process`：26 单测；`apps/plugin-host` e2e 2 通过。
- `docs/architecture/plugin-management.md`、`docs/architecture/process-plugin.md`。
