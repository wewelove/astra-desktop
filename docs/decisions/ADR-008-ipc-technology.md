# ADR-008：进程插件采用独立 IPC

**Status:** Accepted  
**Date:** 2026-12-28  
**Related Modules:** `astra-plugin-process`、`apps/plugin-host`

## Context
高风险与重依赖插件需要进程级隔离、崩溃恢复与独立生命周期（§13.1）。跨平台 IPC 需比较 Named Pipes / Unix Domain Socket / TCP Loopback（§13.2 P6-01）。

## Decision
采用 **TCP Loopback（127.0.0.1）+ 主进程随机端口 + 握手 token 认证 + 长度前缀帧（1 MiB 上限）+ JSON 消息**；`apps/plugin-host` 为独立宿主进程。所有敏感请求由主进程授权（`IpcPermissionGate` 复用 P3），插件自报身份不可信。

## Alternatives
见 `docs/architecture/ipc-adr.md` 的完整比较表（Named Pipes 跨平台不齐、UDS Windows 支持有限）。

## Consequences
- `std::net` 零额外依赖，三平台一致；需 token 握手防止本机任意进程接入（非加密签名，依赖 OS 用户隔离）。
- 仅 Windows 实测；macOS/Linux 传输未验证（跨平台 CI 待跑）。

## Validation Evidence
- `crates/astra-plugin-process`：26 单测。
- `apps/plugin-host/tests/e2e.rs`：2 端到端测试（握手→请求→心跳→关闭）。
- 完整论证：`docs/architecture/ipc-adr.md`。
