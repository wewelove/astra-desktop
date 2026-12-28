# Astra Desktop — P0 技术可行性验证报告

**项目：** Astra Desktop  
**基线：** `实施规划.md`（P0 与 P1–P7 分阶段计划）  
**报告日期：** 2026-12-18  
**范围：** 仅 P0（技术验证）；**P1–P7 未实现**  
**依赖版本：** gpui-kit 1.0.0、gpui-shell 1.0.0、gpui 0.3.0、Rust 1.100.1

---

## 1. 目标与结论

**目标：** 在不实现 P1–P7、不引入 Rune、不虚构上游 API 的前提下，验证 GPUI Kit 1.0 + Shell 的技术可行性。

**结论：P0 全部六项完成并通过。**

| 阶段 | 结论 |
|---|---|
| P0-01 环境与依赖核验 | ✅ 通过 |
| P0-02 最小 GPUI 应用 | ✅ 通过（用户确认） |
| P0-03 Shell Runtime 验证 | ✅ 通过（用户确认） |
| P0-04 HostModule 验证 | ✅ 通过（用户确认） |
| P0-05 Dock Panel 验证 | ✅ 通过（用户确认） |
| P0-06 技术风险评估 | ✅ 完成（文档） |

技术路线成立，建议进入 P1；但须落实 `docs/architecture/shell-risk-assessment.md` 中的三条架构硬约束（Runtime 线程绑定、沙箱非 OS 隔离、权限/命令/生命周期由 Astra 自建）。

---

## 2. 各阶段证据摘要

### P0-01 环境与依赖核验
- 确认 `gpui-kit 1.0.0`、`gpui-shell 1.0.0`、`gpui 0.3.0` 为真实发布版本；lockfile 中无 `gpui-pre` 冲突。
- Rust 工具链固定为 `1.100.1`：Rust `1.96.0` 因 `gpui-macros 0.3.0` 使用不稳定 `trim_prefix_suffix` 而失败（`error[E0658]`）。
- `cargo check --workspace` 通过。
- 产出：`docs/architecture/dependency-audit.md`、`rust-toolchain.toml`、`Cargo.toml` 依赖 pin。

### P0-02 最小 GPUI 应用
- `cargo run -p astra-desktop-app` 窗口启动/退出行为符合用户预期。
- 确立 Application/Core 模块 GPUI-free，所有 GPUI/Shell 代码留在 `adapters/ui-gpui`。

### P0-03 Shell Runtime 验证
- 实现 `ShellRuntimeOwner`（持有 `Rc<ShellRuntime>`，`!Send + !Sync`，UI 线程绑定）。
- `shell-poc` 加载 `hello-panel`：JS 点击执行、状态递增；`--broken` 插件触发 `ERROR gpui_shell::plugin: main.js must \`export default\` a class that extends View`，宿主不崩溃，错误隔离成立。
- 发现并修复插件 stale-context 错误（用 `(_event, event_cx)` 替代捕获的 render `cx`），实证 Context 生命周期约束。
- 产出：`docs/architecture/shell-runtime-validation.md`。

### P0-04 HostModule 验证
- 实现 `astra` HostModule：`getVersion()` / `log(message)`，含 `arguments.string(0)` 非法参数校验与 `declarations` TS 类型；`withdraw_host_modules()` 撤销原语。
- `host-api-poc` 在加载插件**前**注册模块（模块名在链接时固定）。
- 手动端到端通过：窗口显示 `Astra Host API version: 0.1.0-p0`；`log()` 打印并改状态；`log(123)` 显示 `rejected invalid arg` 且宿主不崩溃。
- `cargo test -p ui-gpui` 2 passed（astra 非保留名 + 线程约束）。
- 产出：`docs/architecture/host-module-validation.md`。

### P0-05 Dock Panel 验证
- `dock-panel` 插件贡献可见 Dock 面板；tab bar 由 JS 绘制；通过 `DockArea.remove_panel(id)` 卸载并加状态文本反馈。
- 两次排错根因均已留档：
  1. 单面板 dock 的 `×` 无效是 base 设计约束（`tab_group.rs:1582-1608`，唯一 group 的最后一个面板不可关闭），非重绘延迟；改用 `remove_panel(id)`。
  2. `tab_bar` handler 真实签名为 `(group, cx)`，三参数 `dockTab(group, tab, cx)` 不能直接当 handler，否则 `cx` 错位成 undefined；已按官方示例改为 `(group, cx) => ...map(tab => dockTab(group, tab, cx))`。
- 用户确认端到端通过。
- 产出：`docs/architecture/dock-panel-validation.md`。

### P0-06 技术风险评估
- 按八项要求输出 `docs/architecture/shell-risk-assessment.md`；二进制体积为 debug 实测，release/跨平台/性能均标注未实测。

---

## 3. 验证命令汇总

| 命令 | 用途 |
|---|---|
| `cargo check --workspace` | 全工作区编译校验 |
| `cargo test -p ui-gpui` | 类型契约与 HostModule 单测（2 passed） |
| `cargo run -p astra-desktop-app` | P0-02 最小窗口 |
| `cargo run -p astra-desktop-app --bin shell-poc` | P0-03 正常插件 |
| `cargo run -p astra-desktop-app --bin shell-poc -- --broken` | P0-03 错误隔离 |
| `cargo run -p astra-desktop-app --bin shell-poc -- --dock` | P0-05 Dock 面板 |
| `cargo run -p astra-desktop-app --bin host-api-poc` | P0-04 HostModule |

---

## 4. 交付物清单

### Rust
| 文件 | 用途 |
|---|---|
| `adapters/ui-gpui/src/shell/runtime_owner.rs` | Shell Runtime 所有者（线程绑定） |
| `adapters/ui-gpui/src/shell/host_api.rs` | `astra` HostModule 注册/撤销 |
| `adapters/ui-gpui/src/shell/mod.rs` | Shell 边界导出 |
| `apps/desktop/src/bin/shell-poc.rs` | P0-03/P0-05 手动验证二进制（`--broken` / `--dock`） |
| `apps/desktop/src/bin/host-api-poc.rs` | P0-04 手动验证二进制 |
| `Cargo.toml` / `rust-toolchain.toml` | 依赖与工具链 pin |

### JS 示例插件
| 目录 | 用途 |
|---|---|
| `plugins/examples/hello-panel/` | P0-03 正常插件 |
| `plugins/examples/hello-panel-broken/` | P0-03 错误隔离 |
| `plugins/examples/astra-host-api/` | P0-04 HostModule 调用 |
| `plugins/examples/dock-panel/` | P0-05 Dock 面板 |

### 文档
| 文件 | 用途 |
|---|---|
| `.ai/reports/repository-audit.md` | 仓库预审计 |
| `.ai/reports/p0-validation-plan.md` | P0 验证计划 |
| `.ai/implementation-status.md` | 实施状态与证据追踪 |
| `docs/architecture/dependency-audit.md` | 依赖真实性审计 |
| `docs/architecture/shell-runtime-validation.md` | P0-03 结果 |
| `docs/architecture/host-module-validation.md` | P0-04 结果 |
| `docs/architecture/dock-panel-validation.md` | P0-05 结果 |
| `docs/architecture/shell-risk-assessment.md` | P0-06 风险评估 |
| `docs/reports/p0-validation-report.md` | 本报告 |

---

## 5. 风险与阻塞

| 项 | 等级 | 说明 |
|---|---|---|
| 即时重绘延迟 | 🟡 中 | Windows D3D11 / Direct Composition disabled；点击后可能需最小化再打开才刷新。已在各验证文档中标注，作为 P0-06 限制项，不阻塞 P0 验收 |
| Shell Preview / M0 | 🟠 高 | 贡献注册/管理能力未完成；权限审批 UI、命令注册、生命周期不可假手 Shell |
| Runtime 线程约束 | 🟠 高 | `!Send + !Sync`，禁止跨线程共享；P1 架构须隔离 |
| 权限模型差距 | 🟠 高 | Astra P3 权限系统未实现；HostModule 全局注册须逐函数鉴权 |
| release 体积 / 跨平台 / 性能 | 🟡 中 | 未实测，不虚构；见 `shell-risk-assessment.md` §3.3/§3.6/§3.7 |

**阻塞项：无。** P0 可验收。

---

## 6. 范围边界（未实现）

- **P1–P7 全部未实现**：Application/Core 骨架、命令/事件系统、权限系统、插件管理、工作区持久化等均不在本次范围。
- 未引入 Rune，未创建 Rune 兼容层。
- 未创建空 crate 或大规模改造项目结构。
- 所有代码与文档改动**均未提交/未跟踪**，待用户决定提交或继续。

---

## 7. 下一步建议

1. **进入 P1**：按 `实施规划.md` 建立 Application/Core 骨架，保持 GPUI-free。
2. **架构硬约束落地**：把 Runtime 线程绑定、沙箱非 OS 隔离、权限/命令/生命周期由 Astra 自建三条写入 P1 设计评审清单。
3. **建立性能基线**：P1 阶段用 `gpui-fps` 采集 FPS/帧耗时/内存，再决定 GPUI Fast 后端取舍。
4. **跨平台 CI**：在 macOS/Linux 跑同一组 PoC，验证重绘延迟是否 Windows 特定。
5. **提交策略**：由用户决定何时把当前未跟踪文件纳入版本控制。

---

## 8. 最终结论

P0 技术验证闭环完成：GPUI Kit 1.0 + Shell 的基础能力（Runtime、错误隔离、HostModule、Dock Panel）经编译、单测与手动端到端验证均通过；技术风险评估已输出。**建议在落实三条架构硬约束的前提下进入 P1，不提前启动 P1–P7 的实现。**
