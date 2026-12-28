# ADR-009：插件 API 使用版本化协议

**Status:** Accepted  
**Date:** 2026-12-28  
**Related Modules:** `astra-host-api`、`astra-plugin-process`、`crates/astra-plugin`

## Context
Host API 与 IPC 协议会随产品演进而变化；插件需要声明兼容范围，宿主需拒绝不兼容插件而不崩溃（§11.2 P4-07、§5.6）。

## Decision
1. Host API 版本常量 `ASTRA_API_VERSION = "0.1.0-p4"`；插件在 `astra-plugin.json` 中声明 `astra_api`；`check_api_compatibility` 执行版本规则（0.x minor 不兼容、major 必须相等、无法解析拒绝）。
2. IPC 消息强制携带 `protocol_version`，握手阶段协商版本（§5.6）。
3. 插件 Manifest 携带 `schema_version` 与 `astra_api`；Astra Manifest 与 GPUI Shell Manifest 分别校验。

## Alternatives
- 无版本字段：升级后旧插件行为不可预测，无法给出明确兼容性诊断。
- 等在线市场出现后再设计：届时迁移成本极高。

## Consequences
- 版本校验在 `astra-host-api::version` 与 `astra-plugin-process` 中有单测覆盖。
- 未来破坏性变更需提升 major 或 0.x minor，并同步更新插件模板与文档。

## Validation Evidence
- `crates/astra-host-api` 版本兼容测试（21/25 单测中）。
- `crates/astra-plugin-process` 协议版本协商测试（26 单测中）。
