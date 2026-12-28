# Astra Desktop — P5-06 示例插件端到端验证报告

**日期：** 2026-12-28  
**关联：** `实施规划.md` §12.4 P5 验收标准、§12.2 P5-06  
**验证二进制：** `apps/desktop/src/bin/p5-verify.rs`  
**环境：** Windows 11 Pro / Rust 1.100.1 / gpui-kit 1.0.0 / gpui-shell 1.0.0

---

## 1. 目标
在真实 Shell Runtime + Astra HostModule（共享 `PermissionManager`、真实 AppServices 服务）下确认四个 P5 示例插件可加载、渲染并调用受控 Host API，补齐 P5「示例插件 GUI 端到端运行未确认」遗留项。

## 2. 验证方式

```powershell
cargo build -p astra-desktop-app --bin p5-verify
cargo run -p astra-desktop-app --bin p5-verify -- --plugin <name>
```

`p5-verify` 走与正式应用相同的链路：`AppServices`（启动编排 + 工作区 + 命令/存储/工作区/事件/通知服务）→ 显式授予示例所需权限（模拟用户在权限 UI 批准）→ `apply_shell_capabilities` → `register_astra_host_module_with_shared_permissions`（加载插件前）→ `ShellRuntimeOwner::new(cx)` + `grant_read_root` → `owner.load(&plugin_dir, window, cx)`。

HostModule 统一分发处记录 `tracing::debug!` 的 `astra host api dispatched api=... ok=...`，作为 JS → Rust 调用的硬证据。

## 3. 结果

| 示例插件 | 所需权限 | 宿主存活 | 可访问性树 | JS → Rust Host API 证据 |
|---|---|---|---|---|
| `p5-hello-panel` | 无 | ✅ | 显示按钮元素 | JS View/Button 渲染并点击投递成功 |
| `p5-workspace-inspector` | `plugin.info` | ✅ | 显示按钮元素 | `getVersion` ok=true、`plugin.getInfo` ok=true |
| `p5-command-demo` | `command.execute` | ✅ | 显示按钮元素 | `command.execute` ok=true（`demo.noop` 返回 42） |
| `p5-storage-demo` | `storage.plugin` | ✅ | 显示按钮元素 | `storage.set` ok=true、`storage.get` ok=true |

四个示例均在 `init()` 中于首帧调用对应受控 API（结果写入 UI 状态文本），日志中出现上表全部 `ok=true` 分发记录，无脚本异常、宿主不崩溃。

## 4. 过程中发现并修复的缺口

1. **`demo.noop` 未注册**：`p5-command-demo` 调用该命令但主应用未注册 → 在 `AppServices::new` 中注册带参数 Schema 的 `demo.noop`（返回 `demo.noop ok: {value}`）。
2. **P5 示例在 `init()` 中未主动验证 Host API**：原示例只在按钮点击后调用；改为首帧即调用一次，使端到端验证可观测，同时保留按钮交互。

## 5. 已知限制（与 P0-06 一致）

- Windows D3D11 / Direct Composition disabled 下存在即时重绘延迟：首次截取的窗口画面为空白，但可访问性树正确暴露 JS 渲染的按钮，且 Host API 分发日志确认 JS 执行；该限制已记录于 `docs/architecture/shell-risk-assessment.md`，非 P5 功能缺陷。
- `p5-verify` 是端到端验证二进制；主应用 `astra-desktop` 当前窗口挂载 `PermissionsView`，尚未把 Shell 插件加载与 Dock 面板装配进主窗口（属 P5 后续 UI 集成）。
