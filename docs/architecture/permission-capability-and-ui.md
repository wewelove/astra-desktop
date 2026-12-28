# Astra Desktop — Shell Capability 映射与权限 UI (P3-05 / P3-08)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` §5.4（双重权限校验）、§10.2 P3-05 / P3-08  
**实施日期：** 2026-12-28  
**状态：** `implemented`（基于 GPUI Shell 1.0.0 真实源码验证）

---

## 1. P3-05 Shell Capability 对接

### 1.1 上游真实 API 核实（规则 B）

查阅 `docs/gpui-kit/crates/shell/src/capability.rs` 与 `policy.rs`（gpui-shell 1.0.0）：

- `Capabilities` 是**结构化 builder**，不是字符串 capability 字段：
  `Capabilities::new().read_roots(...).write_roots(...).storage(bool).clipboard_read(bool).execute(ExecuteGrant).network_hosts(...)`
- `policy::Policy::new().with_application(name).with_capabilities(caps)`
- `policy::set_default(policy)` / `policy::update_default(edit)` 设置默认策略
- **关键约束**（`policy.rs:271-296`）：`Policy` 的 capabilities 在视图创建时**冻结**；`update_default` 只影响后续创建的视图，不会静默扩大已授予视图的权限
- `ExecuteGrant::{Denied, Allowed(Vec<String>), Unrestricted}`

因此本项目的 P3-05 不虚构字符串字段，而是把 Astra 授权决策映射为真实的 `Capabilities` 对象。

### 1.2 映射表

| Astra `Permission` | 能力键（`shell_capability_for`） | Shell `Capabilities` builder | 授予条件 |
|---|---|---|---|
| `FsUserRead` | `fs.read_roots` | `.read_roots(scope.read_roots)` | 已批准 |
| `FsUserWrite` | `fs.write_roots` | `.write_roots(scope.write_roots)` | 已批准 |
| `StoragePlugin` | `storage` | `.storage(true)` | 已批准 |
| `ClipboardRead` | `clipboard_read` | `.clipboard_read(true)` | 已批准 |
| `ProcessExecute` | `execute` | `.execute(ExecuteGrant::Allowed(scope.allowed_commands))` | 已批准且白名单非空 |
| `Network` | `network_hosts` | `.network_hosts(scope.network_hosts)` | 已批准 |
| `PluginInfo` / `WorkspaceRead` / `WorkspaceWrite` / `PluginCommunicate` / `NotificationShow` / `EventSubscribe` | `None` | 无 Shell 对应字段，由 Astra Host API 策略独自强制 | — |

`CapabilityScope`（`adapters/ui-gpui/src/shell/capability_bridge.rs`）提供目录根/命令/主机白名单；
即使 scope 非空，未批准的权限一律不放行（deny-by-default）。

### 1.3 双重校验链路

```text
JS 调用 → Astra HostModule → PermissionManager::check_with_audit (Astra 用户授权)
                                         ↓
         apply_shell_capabilities (映射为 gpui_shell::Capabilities)
                                         ↓
         Shell 内部资源检查 (fs / storage / fetch / clipboard / os.execute)
```

两层都通过才可用；撤销权限后调用 `apply_shell_capabilities` 收紧默认策略，
但已冻结的插件视图需重新加载才能真正失去 Shell 侧能力（已在代码中如实注释）。

---

## 2. P3-08 权限 UI

### 2.1 分层

| 层 | 文件 | 职责 |
|---|---|---|
| 纯数据模型（无 GPUI） | `crates/astra-plugin-permissions/src/ui_model.rs` | 权限展示项（能力名/风险等级/风险提示/状态）、全量权限枚举展示，4 单测 |
| GPUI View | `adapters/ui-gpui/src/views/permissions.rs` | 权限申请展示、风险提示、批准/拒绝/撤销按钮、状态提示、Shell Capability 同步 |
| 集成测试 | `adapters/ui-gpui/tests/permissions_view.rs` | 批准/拒绝/撤销与授权记录联动 |

UI 不硬编码权限判定（§16.3），所有决策经 `PermissionManager::{approve, deny, revoke}` 并自动写审计。

### 2.2 接线

`adapters/ui-gpui/src/app.rs` 主窗口挂载 `PermissionsView`，演示插件 `com.astra.demo` 的
三项权限申请（`workspace.read` / `storage.plugin` / `network`）；`AppServices` 持有共享
`PermissionManager`（与 HostModule 同源），权限变更后经 `CapabilitySync` 同步 Shell 默认策略。

> 当前展示的是演示插件 ID；插件发现（P2）接入应用后应替换为真实插件列表与权限申请队列。

---

## 3. 验证

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-plugin-permissions` | 29 passed（含 ui_model 4 项） |
| `cargo test -p ui-gpui` | 含 capability_bridge 4 项 + permissions_view 2 项 |
| `cargo test --workspace` | 全通过 |
| `cargo clippy --workspace --all-targets` | 0 警告 |

### 已知实现限制

- GPUI Shell `Policy` 在视图创建时冻结 capabilities：权限撤销后，已加载的插件视图
  不会自动失去 Shell 侧能力，需重新加载插件视图（符合上游设计，非本项目缺陷）。
- `CapabilityScope` 当前为空默认（未从插件 Manifest 解析具体目录/命令/主机范围）；
  因此文件系统/进程/网络能力即使批准也不会被 Shell 授予具体路径，保持最小权限。
- 权限 UI 目前在主窗口直接展示，尚未做插件级导航与申请弹窗（待 P2 插件发现接入）。
