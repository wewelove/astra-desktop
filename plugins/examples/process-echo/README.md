# Process Echo — 独立进程插件示例（P6）

该示例展示 Astra 的独立进程插件运行方式（TCP loopback IPC）。

- Manifest：`astra-plugin.json`（`plugin_type: "out-of-process"`）。
- 宿主：`apps/plugin-host`（`astra-plugin-host` 二进制）。
- 运行方式：主进程绑定 `127.0.0.1:<随机端口>`，启动
  `astra-plugin-host --connect <addr> --plugin-id com.astra.process-echo --instance-id <n>`，
  通过 P6-02 协议握手后发送能力请求。
- 行为：示例宿主对所有请求以**受控纯 JSON** 回显 `plugin_id`、`capability`、`params`；
  不暴露 Rust 内部对象或 GPUI 类型。
- 权限：敏感能力由主进程 `IpcPermissionGate` 通过 P3 `PermissionManager` 授权；
  **不信任插件自报身份**，插件 ID 由主进程根据 `instance_id` 映射提供。
- 端到端验证：`cargo test -p astra-plugin-host`（test `spawn_handshake_request_heartbeat_shutdown`）。
