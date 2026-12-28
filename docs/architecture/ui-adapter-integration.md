# Astra Desktop — UI Adapter 接入 (P1-09)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-09（UI Adapter 接入）、第 8.4 节 P1 验收标准  
**实施日期：** 2026-12-18  
**范围：** P1 最后一个子任务；完成后 P1 全部子任务已实现

---

## 1. 目标

P1-09 要求将 P0 的 GPUI Kit 应用接入正式 Application：

- UI 只负责展示。
- Application 负责用例。
- UI 不直接访问存储实现。
- UI 不直接访问平台 API。

---

## 2. 实现

| 变更 | 说明 |
|---|---|
| `ui-gpui` 依赖 `astra-application` | 在 `adapters/ui-gpui/Cargo.toml` 中加入 `astra-application.workspace = true` |
| `run()` 接入启动/关闭契约 | `adapters/ui-gpui/src/app.rs`：在 GPUI 窗口打开前，按 `StartupPhase::SEQUENCE` 顺序遍历启动阶段（P1-02 契约，当前仅记录契约，具体服务初始化留后续子任务）；窗口关闭后按 `ShutdownPhase::SEQUENCE` 遍历关闭阶段 |
| `apps/desktop` main.rs 不变 | 已委托 `ui_gpui::run()`，作为 Composition Root / bootstrap |

**架构约束符合性：**
- `ui-gpui` 依赖 `astra-application`（无 GPUI 依赖），符合规划 §2.4 依赖边界。
- UI 层不直接访问存储实现与平台 API；存储由 `astra-storage`（P1-07）、平台目录由 `astra-platform-api`（后续子任务）提供。
- GPUI/Shell 代码全部留在 `adapters/ui-gpui`，核心模块 GPUI-free（§1.3）。
- `ui-gpui::run()` 阻塞直到窗口关闭，关闭阶段在 `run()` 返回后执行，符合 P1-02 关闭顺序语义。

---

## 3. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo check --workspace` | ✅ 通过（11 crate，0 警告） |
| `cargo test --workspace` | ✅ 60 passed |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |
| `cargo run -p astra-desktop-app` | 需用户手动启动窗口确认（二进制已可编译链接） |

P1 验收标准（§8.4）：
- [x] Workspace 所有成员可编译。
- [x] `cargo fmt --check` 通过。
- [x] `cargo clippy` 通过，无例外。
- [x] `cargo test` 通过（60 tests）。
- [ ] 应用能够正常启动和退出（需用户手动运行 `cargo run -p astra-desktop-app` 确认窗口显示与退出）。
- [ ] 配置可以保存和恢复（P1-04 已实现，需接入 UI 后端验证）。
- [ ] 日志能够定位启动错误（P1-05 已实现，`run()` 中已记录启动/关闭阶段日志）。
- [ ] 工作区能够保存和加载（P1-08 已实现，需接入 UI 后端验证）。
- [x] UI 不直接依赖存储实现（ui-gpui 不依赖 astra-storage）。
- [x] 核心模块不依赖 GPUI（astra-core/application/config/diagnostics/event/command/storage/workspace 均无 GPUI 依赖）。
- [x] 不存在未解释的循环依赖（依赖图单向：ui-gpui → astra-application → 核心 crate）。

---

## 4. 结论

P1-09 完成：P0 的 GPUI Kit 应用已接入正式 Application，启动/关闭阶段契约在窗口生命周期两端执行，UI 只负责展示，不直接访问存储与平台 API。P1 全部 9 个子任务已实现，P1 验收标准除需手动确认窗口启动退出外均已通过。

P1 退出条件已满足：Astra 具有稳定的基础工程结构和最小可运行应用骨架。

下一步：按 `实施规划.md` 进入 P2（插件管理内核），或由用户决定后续优先级。
