# Astra Desktop — Host API (P4)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 11 章 P4（Astra Host API）  
**实施日期：** 2026-12-21  
**范围：** P4-01 ~ P4-07（Host API 规范、HostModule 注册、调用桥接、首批 API、插件私有存储、异常与资源控制、API 兼容性）  
**状态：** `implemented`（P4-01 ~ P4-07 全部完成；2026-12-28 补齐 workspace/event/notification 四个 API 与真实服务接入）

---

## 1. 目标

让 GPUI Shell 插件可以通过受控的 JS-Rust 桥接安全调用 Astra 的应用能力。

核心原则（与 `实施规划.md` §11 一致）：

- JS 插件不直接访问 Rust 内部对象，只通过 `astra` HostModule 调用。
- 所有 API 由 Astra 控制；参数有类型校验；返回值为可序列化纯数据（`HostValue`）；错误码为 `HostError`。
- 不暴露 GPUI 类型、Rust 服务对象。
- **所有 Host API 在执行前必须经过 `PermissionManager` 授权检查；不允许通过 HostModule 绕过授权。**

桥接链路（§11.2 P4-03）：

```
JS Function
    ↓
HostModule (ui-gpui)
    ↓
Request Validation
    ↓
Plugin Identity (由 Shell Runtime 解析当前调用插件)
    ↓
Permission Check (astra-host-api / PermissionManager)
    ↓
Application Service (astra-application / astra-command / ...)
    ↓
Response Serialization (HostValue)
    ↓
JavaScript Result
```

---

## 2. 分层边界

| 层 | 职责 | crate | 是否依赖 GPUI |
|---|---|---|---|
| API 规范与桥接逻辑 | 定义 API 名、Schema、错误码、权限要求、版本；提供桥接入口函数 | `astra-host-api`（新） | 否 |
| HostModule 注册 | 将桥接函数注册为 `astra` HostModule（基于 gpui-shell 真实 API） | `adapters/ui-gpui` (`shell/host_api.rs`) | 是 |
| 权限强制 | `PermissionManager::check_with_audit`，拒绝未授权调用 | `astra-plugin-permissions` | 否 |
| 应用服务 | 命令执行、存储读写、工作区查询等真实业务 | `astra-command`、`astra-storage`、`astra-workspace`... | 否 |
| 插件身份解析 | 由 Shell Runtime 提供当前调用插件标识（后续 P4-02 细化） | `adapters/ui-gpui` | 是 |

`astra-host-api` 纯 Rust、可独立单元测试，不依赖 `ui-gpui`，避免循环依赖：`ui-gpui` 依赖 `astra-host-api`，而 `astra-host-api` 只依赖 `astra-core` + `astra-plugin-permissions`。

---

## 3. API 版本与命名（P4-01 / P4-07）

- Astra Host API 版本：`0.1.0-p4`（沿用 P0 的 `ASTRA_API_VERSION` 约定，后续按 semver 演进）。
- 插件在 Manifest 中声明兼容的 `astra_api` 版本；Host API 变更必须有兼容性策略（§11.2 P4-07）。

API 命名空间（前缀 `astra.`）：

| API | 权限能力 | 说明 |
|---|---|---|
| `astra.getVersion()` | 无需权限（公开） | 返回 Host API 版本字符串 |
| `astra.plugin.getInfo()` | `plugin.info` | 返回调用插件自身元数据 |
| `astra.workspace.getCurrent()` | `workspace.read` | 返回当前工作区/面板快照 |
| `astra.workspace.openPanel(options)` | `workspace.write` | 打开一个面板 |
| `astra.command.execute(name, args?)` | `command.execute`（对应 `astra-command` 的注册命令） | 执行一条已注册命令 |
| `astra.storage.get(key)` | `storage.plugin` | 读取插件私有存储 |
| `astra.storage.set(key, value)` | `storage.plugin` | 写入插件私有存储 |
| `astra.notification.show(options)` | `notification.show`（权限枚举待扩展） | 显示通知 |

首批实现（P4-04）：`getVersion`（已 P0 验证）、`pluginGetInfo`、`commandExecute`、`storageGet`、`storageSet`、`workspaceGetCurrent`、`workspaceOpenPanel`、`eventSubscribe`、`notificationShow`（P4-01~P4-07 全部完成，2026-12-28）。JS 侧函数名采用扁平驼峰（`astra.workspaceGetCurrent()` 等），与 gpui-shell HostModule 真实注册机制一致；`astra-host-api` 内部 API 名保留命名空间形式（如 `workspace.getCurrent`）。

每个 API 必须有单独权限定义（§11.2 P4-04）；`Permission::from_capability` 已在 `astra-plugin-permissions` 中提供 12 种权限（含扩展 `command.execute`、`notification.show`、`event.subscribe`）。

---

## 4. 请求/响应 Schema（P4-01）

所有参数与返回值均用 `serde_json::Value`（纯 JSON 数据），通过 `HostValue` 传递；非法参数返回 `HostError`（由 gpui-shell `arguments.string(0)` / `arguments.object(0)` 等完成类型校验）。

### 4.1 公共错误

| 错误码 | 含义 |
|---|---|
| `invalid_argument` | 参数缺失或类型不符 |
| `unauthorized` | 插件未声明或未批准对应权限 |
| `not_found` | 目标资源（插件/命令/存储键）不存在 |
| `internal` | 宿主内部错误（不暴露 Rust 内部对象或堆栈） |
| `timeout` | 调用超时（P4-06 预留） |

### 4.2 各 API Schema

- `astra.getVersion()` → `{ version: string }`
- `astra.plugin.getInfo()` → `{ id: string, version: string, state: string }`
- `astra.workspace.getCurrent()` → `{ workspace_id: string, panels: [...] }`
- `astra.workspace.openPanel({ panel_id, type, props? })` → `{ ok: bool, panel_id: string }`
- `astra.command.execute({ name, args? })` → `{ ok: bool, result?: any, error?: string }`
- `astra.storage.get({ key })` → `{ ok: bool, value?: any }`
- `astra.storage.set({ key, value })` → `{ ok: bool }`

---

## 5. 权限映射表（P4-01，对接 P3-05）

| Host API | Astra 权限能力 | `Permission` 枚举 | `shell_capability_for()` |
|---|---|---|---|
| `astra.getVersion()` | 无（公开） | — | 无 |
| `astra.plugin.getInfo()` | `plugin.info` | `Permission::PluginInfo` | `None`（P3-05 待填） |
| `astra.workspace.getCurrent()` | `workspace.read` | `Permission::WorkspaceRead` | `None` |
| `astra.workspace.openPanel()` | `workspace.write` | `Permission::WorkspaceWrite` | `None` |
| `astra.command.execute()` | `command.execute` | 新增 `Permission::CommandExecute`（扩展枚举） | `None` |
| `astra.storage.get/set()` | `storage.plugin` | `Permission::StoragePlugin` | `None` |
| `astra.notification.show(title, body?)` | `notification.show` | `Permission::NotificationShow` | `None` |
| `astra.event.subscribe(event)` | `event.subscribe` | `Permission::EventSubscribe` | `None` |

`Permission` 枚举另含 `CommandExecute`（`command.execute`），与 `astra.command.execute` 对应。
`shell_capability_for()` 当前返回 `None`（P3 决定）：所有权限由 Astra 策略独自强制，不依赖未验证的 GPUI Shell Capability 字段。

> 2026-12-28 修正：HostModule JS 函数名为扁平驼峰（例如
> `astra.workspaceGetCurrent()` / `astra.notificationShow()`），而非带点命名；
> `astra-host-api` 内部仍以 `workspace.getCurrent` 等命名空间字符串分发。

---

## 6. 插件私有存储（P4-05 预留）

- 每个插件独立数据目录（由 `astra-storage` 的五类目录机制提供，P1-07 已完成）。
- Key/Value 结构化存储；数据大小限制；访问隔离（按 `plugin_id` 隔离）。
- 卸载后的数据保留策略：默认保留，由用户/管理员手动清理。

---

## 7. 异常与资源控制（P4-06 预留）

- 参数错误 → `HostError`（不 panic）。
- 非法返回值 → 序列化失败返回 `internal` 错误。
- 调用超时、重复调用限制、事件订阅数量限制：P4-06 留待真实运行时接入。
- 插件错误隔离：Host API 调用失败不得导致宿主崩溃（验收标准 §11.4）。

---

## 8. 验收标准（对应 §11.4）

- [ ] JS 能调用 Host API（`getVersion` 已 P0 验证，其余随 P4 实现）。
- [ ] 参数校验有效（非法参数返回 `HostError`，不 panic）。
- [ ] 未授权调用被拒绝（`PermissionManager::check_with_audit` 返回 `Denied`）。
- [ ] Host API 能调用 Application Service（返回受控纯数据）。
- [ ] 返回值为受控数据（不暴露 Rust 内部对象、不暴露 GPUI 类型）。
- [ ] API 错误不会导致宿主崩溃。
- [ ] API 版本兼容规则生效（`astra_api` 声明与版本校验）。

---

## 9. 实现结论（P4 完成）

- `crates/astra-host-api`（21 单测）：`HostApi` trait + `DefaultHostApi`；dispatch 前统一 `PermissionManager::check_with_audit`（含 CheckFailed 审计）；错误码 `invalid_argument`/`unauthorized`/`not_found`/`internal`/`timeout`，不暴露 Rust 内部对象/GPUI 类型；`CallLimiter` 调用频率限制（P4-06）；`ApiVersion`/`check_api_compatibility` 版本兼容（P4-07）。
- P4-05 插件私有存储：`PluginStorage` trait + `SharedPluginStorage`（内存，按 plugin_id 隔离、单值大小限制）+ `FileSystemPluginStorage`（`ui-gpui` 基于 `astra-storage` 的 PluginData 目录 `<root>/plugins/<plugin_id>/store.json`）。
- P4-04 命令：`CommandExecutor` trait + `AstraCommandExecutor`（`ui-gpui` 包装 `astra-command::CommandRegistry`，CommandOutput 转 JSON）。
- `adapters/ui-gpui/src/shell/host_api.rs`：注册带插件身份、可注入服务的 `astra` HostModule；扁平函数 `getVersion`/`log`（公开）、`pluginGetInfo`/`commandExecute`/`storageGet`/`storageSet`（受控）。
- 验证：`cargo test --workspace` 154 passed；`cargo fmt --check` 干净；`cargo clippy --workspace` 0 警告。

## 10. 遗留（P5 接入）

- `astra.workspace.getCurrent()` / `astra.workspace.openPanel()` / `astra.notification.show()` 的权限映射已声明，执行体需 P5 由 UI Adapter 接入真实 Dock/通知服务；当前调用返回 `not_found`（诚实占位，不虚构 API）。
- 插件身份当前由注册时固定注入（占位）；真实“当前调用插件”解析需 Shell Runtime 在后续阶段提供。
- `shell_capability_for()` 仍返回 `None`（P3-05 决定：不假设未验证的 GPUI Shell Capability 字段）。

## 11. 下一步

进入 P5（Shell UI 插件与工作区集成），将 P4 的 workspace/notification API 与 Dock Panel 贡献接入真实 UI，并解析真实插件身份。
