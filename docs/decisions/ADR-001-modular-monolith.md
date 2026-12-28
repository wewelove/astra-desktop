# ADR-001：采用 Modular Monolith

**Status:** Accepted  
**Date:** 2026-12-28  
**Related Modules:** `astra-application`、全部 `crates/*`、`adapters/ui-gpui`

## Context
Astra Desktop 需要长期可维护的工程基座：清晰的分层与模块边界，但初期不需要微服务或跨进程核心业务拆分（`实施规划.md` §1.1、§0.1）。

## Decision
核心业务模块以独立 Rust crate 组织，初期在单一桌面应用进程内运行；仅高风险/重依赖插件使用独立进程 + IPC。UI 与平台能力分别收敛在 Adapter 层。

## Alternatives
- 单 crate 单体：边界模糊，长期维护成本高。
- 核心服务微服务化：过早引入网络/部署复杂度，违背桌面应用场景。

## Consequences
- 依赖方向：`UI / Platform / Runtime Adapter → Application → Domain / Contracts`，核心 crate 零 GPUI 依赖。
- `cargo test --workspace` 全通过；grep 复核 14 个核心 crate 无 GPUI 依赖、无循环依赖。

## Validation Evidence
- `cargo test --workspace`：237 passed。
- `cargo clippy --workspace --all-targets`：0 警告。
- `Cargo.toml` workspace members 依赖图无环。
