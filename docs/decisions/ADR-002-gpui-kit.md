# ADR-002：采用 GPUI Kit 1.0 作为 UI 技术路线

**Status:** Accepted  
**Date:** 2026-12-28  
**Related Modules:** `adapters/ui-gpui`、`apps/desktop`

## Context
项目需要跨平台（Windows / macOS / Linux）原生桌面 UI，并与 GPUI Shell 脚本扩展共享渲染运行时（§4.1）。初期应降低技术变量，不启用 GPUI Fast 替代后端。

## Decision
锁定 `gpui-kit = "=1.0.0"` 与 `gpui-shell = "=1.0.0"`，共享 `gpui 0.3.0`，使用默认官方 GPUI 后端；GPUI Fast 留到性能基准阶段再评估。所有 GPUI 代码只在 `adapters/ui-gpui`。

## Alternatives
- 启用 `gpui-fast`：增加后端差异变量，基础设施阶段不采用。
- 其他跨平台 UI 框架（Tauri/Egui 等）：与规划技术路线不符，且无法与 GPUI Shell 共享 `App`/`Window` 上下文。

## Consequences
- Rust 工具链必须锁定 `1.100.1`（1.96.0 因 `gpui-macros 0.3.0` 使用不稳定 `trim_prefix_suffix` 编译失败）。
- `gpui-kit 1.0.0` 的组件（Button/Label）已在 `PermissionsView` 中使用。

## Validation Evidence
- `docs/architecture/dependency-audit.md`：版本真实性与兼容性核验。
- `docs/reports/p0-validation-report.md`：P0-01/P0-02 窗口启动/退出用户确认，P0-05 Dock Panel 用户确认。
- `rust-toolchain.toml` + `Cargo.lock` 锁定。
