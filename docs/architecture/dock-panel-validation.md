# Astra Desktop — Dock Panel 验证 (P0-05)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 7.2 节 P0-05（Dock Panel 验证）、第 4.3/12 节  
**验证日期：** 2026-12-18  
**依赖版本：** gpui-shell 1.0.0、Rust 1.100.1  
**依据：** 本地 gpui-kit 1.0.0 源码 `docs/gpui-kit/crates/shell/src/dock.rs`、`website/shell/dock.md`、`api.md`、`examples/js_dock/main.js`

> 状态说明：所有 API 均来自真实源码/文档。`cargo check --workspace` 通过；JS 插件由 `runtime.load` 在运行时校验。手动 GUI 验证已由用户确认通过（2026-12-18）。

---

## 1. 结论

| 验证项 | 结果 | 证据 |
|---|---|---|
| 插件贡献可见面板 | ✅ 手动验证通过 | 左侧 dock 显示 `Hello Dock Panel (contributed by JS plugin)` |
| 面板显示/更新 | ✅ 手动验证通过 | tab bar 显示 `hello-panel` 标签，无 chrome handler 报错 |
| 面板关闭/卸载 | ✅ 手动验证通过 | 点击 `Unload dock panel` → `remove_panel(id)`，状态变 `panel unloaded`，面板消失 |
| 恢复面板状态 | ✅ 源码确认 | `DockArea.new("id", {version})` + `dump()` / `load()`（纯数据） |
| 不传递 GPUI 内部类型 | ✅ 确认 | 插件仅用 JS `DockArea` / `dock_area` / 命令，无 GPUI Rust 类型 |
| Rust 侧 Dock seam | ✅ 源码确认 | `ScriptPanel` / `register_panel` / `ScriptDockSkin`（dock.rs），P5 使用 |

**P0-05 验收通过**（用户确认 2026-12-18）。

---

## 2. 真实 API 核验（JS 侧，来自源码/文档）

| API | 来源 |
|---|---|
| `DockArea.new(id, {version})` | `api.md:319` |
| `DockArea.register_panel(name, Class)` | `api.md:320` |
| `dock_area(area)` | `api.md:321` |
| `area.add_panel(view, {name, placement, size, closable, zoomable})` | `dock.md:82` |
| `area.panels() / dump() / load(state)` | `api.md:324` |
| `tab_bar(handler)` / `close_panel(group, id)` / `select_tab` / `drag_tab` | `api.md:725-745`、`dock.md:149-214` |
| `area.remove_panel(id)` | `typings.rs:3705`、`quickjs/mod.rs:6771`（直接卸载，无 closable 闸门） |
| `area.release()` | `api.md:324`（P2 完整卸载原语） |

**关键契约：**
- `DockArea` 是 retained 状态，只在 `init` / 事件处理器创建，绝不在 `render`（`dock.md:47`）。
- 所有编辑在发起调用返回后才生效（`dock.md:60`）；布局是纯数据，`base` 不画任何 chrome，全部由 JS 描述。
- chrome 用原生命令（select_tab/close_panel），不用回调（`dock.md:198`）。
- **单面板 dock 的 `×` 按设计无效（重要发现）：** `close_panel` 要求 group 允许关闭且面板可移除（`tab_group.rs:237-243, 260-274`），而 base 把唯一 group 的最后一个面板标记为不可关闭以防区域空掉（`tab_group.rs:1582-1583, 1607-1608`）。本 PoC 起初把 `×` 当作卸载入口，点击无反应；已改用 `remove_panel(id)` 直接卸载并在 UI 上加状态文本反馈。

---

## 3. 实现

| 文件 | 用途 | 状态 |
|---|---|---|
| `plugins/examples/dock-panel/main.js` | JS 插件：注册面板类、创建 DockArea、add_panel、渲染 tab bar + `remove_panel` 卸载按钮 + 状态文本 | ✅ 已创建、手动验证通过 |
| `apps/desktop/src/bin/shell-poc.rs` | 新增 `--dock` 模式加载 dock-panel 插件 | ✅ 编译通过 |

`--dock` 模式复用 P0-03 已验证的 `ShellRuntimeOwner::load` 路径，因此 Dock 面板继承 Runtime 的线程约束与错误隔离能力。

---

## 4. 手动验证命令

```bash
cargo run -p astra-desktop-app --bin shell-poc -- --dock
```

**实测结果（用户确认）：**
- 无 `dock chrome handler` 报错。
- 窗口显示左侧 dock，面板内容 `Hello Dock Panel (contributed by JS plugin)`；顶部 tab bar 显示 `hello-panel` 标签。
- 窗口上方显示 `Status: panel present` 与按钮 `Unload dock panel (remove_panel)`。
- 点击按钮 → 状态变为 `Status: panel unloaded (remove_panel called)`，dock 内面板消失。
- （P0-03 遗留）即时重绘延迟需最小化再打开才刷新，属 Windows D3D11 / Shell M0 限制。

> 排错记录：初版用 tab bar 的 `×`（`close_panel`）关闭单面板 dock，点击无反应。源码确认这是 base 的设计约束（唯一 group 的最后一个面板不可关闭），非 JS bug；`×` 已从 chrome 中移除，改用 `remove_panel(id)` 验证卸载。另一次错误是把三参数 `dockTab(group, tab, cx)` 直接当 `tab_bar` handler（真实签名为 `(group, cx)`），导致 `cx` 错位成 undefined；已按 `examples/js_dock/main.js:175-187` 修复为 `(group, cx) => ...map(tab => dockTab(group, tab, cx))`。

---

## 5. 风险与说明

| 风险 | 等级 | 说明 |
|---|---|---|
| Dock 为 preview / M0 | 🟠 高 | 文档标注 maturity: preview；DockArea 核心能力可用但脚本 API 可能演进 |
| 面板状态持久化 | 🟡 中 | `dump()`/`load()` + `register_panel` 已确认可用；Astra 自身工作区持久化协议（P5）需独立 Mapper，不直接保存 GPUI Dock 内部状态 |
| 完整插件卸载（任务取消/资源释放） | 🟡 中 | JS `release()` + Rust `clear_exported_modules()` 是原语；完整生命周期属 P2，P0 验证面板级卸载 |
| 单面板 dock 无法用 `×` 关闭 | 🟢 低（设计如此） | 避免区域被清空；Astra 的面板关闭 UX（P5）需自行设计（如多面板分组或显式卸载入口） |
| 即时重绘延迟 | 🟡 中 | Windows D3D11 / Shell M0，归入 P0-06 |

---

## 6. 结论与下一步

P0-05 的 Dock 面板 API 已从真实源码/文档确认，Rust 侧编译通过；JS 插件贡献可见面板与通过 `remove_panel(id)` 卸载均已手动验证通过。**注意：** 本 PoC 验证的是「JS 插件贡献 Dock 面板」能力，而非 Astra 自己的 Workspace 模型（P1/P5）。`实施规划.md` 强调不把 GPUI Dock 内部状态作为持久化格式——该约束在 P5 通过独立 Mapper 实现。

下一步：P0-06（技术风险评估）——汇总 Shell Preview/M0 功能差距、Runtime 线程约束、二进制体积、权限模型差距、跨平台差异、性能初步测量、可替代方案，输出 `docs/architecture/shell-risk-assessment.md` 与 `docs/reports/p0-validation-report.md`。
