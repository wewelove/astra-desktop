# Astra Desktop — 独立进程插件与 IPC (P6)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 13 章 P6（独立进程插件与 IPC）  
**更新日期：** 2026-12-29  
**范围：** P6-01 ~ P6-06（IPC 选型 ADR、协议定义、Plugin Host、主进程管理器、IPC 权限、故障恢复）  
**状态：** `implemented`（协议、状态机、权限、真实 TCP loopback 传输、Plugin Host 子进程、`ProcessPluginManager` 主进程管理器接入与端到端测试全部完成）

---

## 1. 目标

建立进程隔离插件机制，用于高风险、重型依赖、独立生命周期的插件，使 Astra 同时具备同进程 Shell 插件和独立进程插件两种运行方式（§13.4）。

---

## 2. 分层与边界

| 工作包 | 内容 | 位置 | 状态 |
|---|---|---|---|
| P6-01 IPC 选型 | 四方案比较 + ADR（TCP loopback + 随机端口 + token 握手，已确认） | `docs/architecture/ipc-adr.md` | `accepted` |
| P6-02 协议定义 | Handshake/Version/Identity/Request/Response/Event/Error/Shutdown/Heartbeat + 长度前缀帧 + 尺寸上限 + Schema 校验 | `crates/astra-plugin-process/src/lib.rs` | `completed` |
| P6-03 Plugin Host | `apps/plugin-host` 二进制（真实 TCP loopback 传输 + 握手 + 请求/心跳/关闭主循环） | `apps/plugin-host/` | `completed` |
| P6-04 主进程管理器 | 子进程状态机、崩溃检测、心跳超时、重启策略、退出清理；`PluginHostClient` 真实 spawn/握手/请求/关闭；`ProcessPluginManager` 串联客户端+状态机+权限闸门并接入 `AppServices` | `crates/astra-plugin-process/src/{supervisor.rs,host_client.rs,transport.rs,manager.rs}` + `adapters/ui-gpui/src/shell/services.rs` | `implemented` |
| P6-05 IPC 权限 | 复用 P3 PermissionManager 授权，不信任插件自报身份 | `crates/astra-plugin-process/src/auth.rs` | `completed` |
| P6-06 故障恢复 | 崩溃/心跳超时/重复请求/非法消息/尺寸超限/退出清理测试 | 各模块单元测试 | `completed` |

---

## 3. 协议要点

- 版本：`IPC_PROTOCOL_VERSION = "1.0.0"`；握手阶段双方声明版本与最小支持版本；当前精确匹配，未知版本拒绝握手（不猜测）。
- 身份：`PluginIdentity{plugin_id, version, instance_id}`；实例 ID 由主进程分配；**插件自报身份不可信**，授权时由主进程提供可靠的 `instance_id -> plugin_id` 映射。
- 消息 envelope：`IpcMessage`（HandshakeRequest/Response、Request、Response、Event、Heartbeat、Shutdown）。
- 帧：`4 字节大端长度前缀 + JSON payload`；单帧上限 1 MiB；`declared_length` 在读取 body 前校验上限。
- 错误码：`IncompatibleVersion`、`Unauthorized`、`InvalidMessage`、`TooLarge`、`PermissionDenied`、`Timeout`、`PluginError`、`Internal`。

---

## 4. 权限控制（P6-05）

`IpcPermissionGate::authorize(request, plugin_id_from_host, permissions)`：

1. `validate_request`：token 非空、capability 非空（Schema 校验先于权限检查）。
2. `PermissionManager::check_with_audit(plugin_id, capability)`：与 P4 Host API 共用 P3 权限源，并记录审计。
3. 拒绝返回 `PermissionDenied` 结构化错误，不暴露内部细节。

**不因插件在独立进程就默认信任它。**

---

## 5. 故障恢复（P6-06）

`ProcessSupervisor` 纯状态机覆盖：

- 注册 → 启动 → 握手成功（Running）。
- 崩溃：`RestartPolicy::Never` → 清理；`OnCrash{max_attempts}` → 有限重启，超限清理。
- 心跳超时：Running → Unresponsive；恢复心跳 → Running。
- 重复请求：`seen_requests` 检测。
- 主程序退出：`shutdown_all()` 返回所有需清理的实例，上层执行 kill + cleanup。
- 非法消息/超大帧/不完整前缀：协议层拒绝（单元测试覆盖）。

---

## 6. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-plugin-process` | ✅ 26 passed（含 TCP loopback 帧收发、超时、对端关闭） |
| `cargo test -p astra-plugin-host` | ✅ 2 passed（端到端：真实 spawn 子进程 → 握手 → 请求 → 心跳 → 关闭） |
| `cargo check --workspace` | ✅ 通过（含 `astra-plugin-host`） |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 7. 遗留 / 范围边界

- 真实 IPC 传输已实现并在**当前 Windows 开发平台**通过端到端测试（loopback 帧收发 + spawn 子进程 + 握手/请求/心跳/关闭）。macOS/Linux 的实际运行未实测（std::net 在两平台行为一致，但未做平台验收）。
- 示例进程插件：`plugins/examples/process-echo/`（Manifest + README + 通用宿主行为说明）；宿主对所有请求回显受控纯 JSON，可按插件 ID 扩展真实处理器。
- 插件主动退出、IPC 断开、响应超时：状态机层已覆盖判定逻辑；传输层有对端关闭/超时测试。真实“崩溃后重启”的端到端场景需上层集成时触发。

---

## 8. 下一步

P7（产品化、开发者体验与跨平台验收）：插件模板、类型生成、安装升级、安全强化、跨平台验收。若希望 P6 真正“可运行”，请先确认 IPC ADR 的 TCP loopback 选型，再接入真实传输与进程插件示例。
