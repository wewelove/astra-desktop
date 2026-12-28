# ADR-006：Astra 自己定义工作区持久化格式

**Status:** Accepted  
**Date:** 2026-12-28  
**Related Modules:** `astra-workspace`、`astra-application`、`adapters/ui-gpui`

## Context
GPUI Kit Dock 的 `LayoutTree` / `DockArea` 内部状态含实体句柄与 UI 布局细节，不应作为 Astra 的长期持久化协议（§3.7、§12.3）。

## Decision
Astra 定义自己的 `Workspace` / `WorkspaceLayout` / `LayoutNode::{Split, Tabs}` DTO，通过 `WorkspaceMapper`（JSON）持久化到 `<data_root>/workspaces/current.json`。GPUI Dock 只负责展示和交互，反向恢复经独立 Mapper；不存在的插件面板作为可恢复缺失记录，不破坏整个工作区。

## Alternatives
- 直接序列化 GPUI Dock 内部对象：与 UI 框架强耦合，跨版本不可控，违反 §19.5 禁止事项第 5 条。
- SQLite 等结构化存储：初期复杂度不必要，JSON 已满足版本校验需求。

## Consequences
- `astra-workspace` 零 GPUI 依赖，6 单测覆盖创建/激活/面板/保存加载/未来版本拒绝。
- 启动/关闭编排（P1）真实执行工作区加载/创建/持久化，并有持久化重载测试。

## Validation Evidence
- `crates/astra-workspace`：6 单测。
- `crates/astra-application/src/context.rs::workspace_persists_and_reloads`。
