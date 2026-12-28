# Astra Desktop — 事件与命令系统 (P1-06)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-06、第 3.4 节（astra-event）、第 3.5 节（astra-command）  
**实施日期：** 2026-12-18  
**范围：** 仅 P1-06 基础注册与分发；首期不实现复杂跨进程命令

---

## 1. 目标

P1-06 要求实现基础事件与命令的注册和分发机制，首期不实现复杂的跨进程命令。

新建两个 crate：`astra-event`（应用内部事件）、`astra-command`（统一命令模型）。均不依赖 GPUI / UI 组件 / Shell 贡献能力（§2.3、§3.5）。

---

## 2. astra-event（§3.4）

| 要求 | 实现 |
|---|---|
| 11 种初期事件 | `AppEvent` 枚举：ApplicationStarted/Stopping、WorkspaceChanged、WindowCreated/Closed、PluginLoaded/Enabled/Disabled/Unloaded、PermissionChanged、ThemeChanged |
| 明确事件所有权 | 事件拥有自身数据（Id 等），处理器只借用 `&AppEvent` |
| 订阅取消机制 | `EventBus::subscribe()` 返回 `SubscriptionId`，`unsubscribe()` 取消 |
| 避免无界事件队列 | `max_queue`（默认 1024），超出时丢弃最旧，队列有界 |
| 异步订阅错误处理 | 处理器返回 `Result<(), AstraError>`，`publish()` 遇错即中止并返回 |
| 插件访问限制 | 不提供无限制内部事件访问接口 |

`EventBus`：`subscribe` / `unsubscribe` / `publish` / `drain` / `queue_len`。错误用 `ErrorCategory::Event`（EVT，P1-06 新增短码）。

---

## 3. astra-command（§3.5）

命令契约七项全部落实于 `CommandDefinition`：

| 契约项 | 类型 |
|---|---|
| CommandId | `CommandId`（如 `workspace.open`） |
| 参数 Schema | `ParameterSchema { name, ParameterType, required }` |
| 权限要求 | `PermissionRequirement { name }` |
| 执行上下文 | `ExecutionContext::{Application, Workspace, Plugin}` |
| 返回数据 | `CommandOutput::{None, Text, Bool, Number}` |
| 错误类型 | `AstraError`（`ErrorCategory::Command`，CMD，P1-06 新增短码） |
| 超时策略 | `TimeoutPolicy { duration_ms }`（默认 5000，定义携带，强制待异步运行时阶段） |

`CommandRegistry`（Astra 自有注册表）：`register` / `unregister` / `execute` / `get` / `list`。执行前按 Schema 校验必填参数与类型。不依赖 GPUI Shell 的 `gpui.command` / `gpui.keymap` 贡献能力（§3.5 明确要求）。

**示例命令名**（规划列出的）：`workspace.open`、`workspace.close`、`panel.open`、`panel.close`、`theme.set`、`plugin.enable`、`plugin.disable`——注册表支持任意此类 CommandId，不在代码中硬编码列表。

---

## 4. 测试

| crate | 测试数 | 关键覆盖 |
|---|---|---|
| astra-event | 6 | 11 种事件 kind 映射、订阅分发、取消订阅、有界队列、错误传播、drain |
| astra-command | 8 | 七项契约字段、注册执行、重复拒绝、注销、未知命令、必填校验、类型校验、列表 |

`cargo test --workspace` → 42 passed（application 4 + command 8 + config 7 + core 9 + diagnostics 6 + event 6 + ui-gpui 2）。

---

## 5. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-event` | ✅ 6 passed |
| `cargo test -p astra-command` | ✅ 8 passed |
| `cargo test --workspace` | ✅ 42 passed |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 6. 结论与下一步

P1-06 完成：`astra-event` 提供有界、可取消、带错误传播的事件分发；`astra-command` 提供含七项契约字段的 Astra 自有命令注册表，均不依赖 GPUI/Shell。14 个单测通过，全部验证干净。

下一步：P1-07（存储）——创建 `astra-storage`，实现数据/配置/缓存/插件数据/工作区数据目录与迁移机制。
