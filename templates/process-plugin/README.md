# 独立进程插件模板（P7-01）

## 使用

1. 复制本目录到 `plugins/<your-plugin-id>/`，修改 `astra-plugin.json`（`plugin_type: "out-of-process"`）。
2. 主进程用 `astra_plugin_process::host_client::PluginHostClient::spawn` 启动
   `astra-plugin-host --connect <addr> --plugin-id <id> --instance-id <n>`。
3. 插件通过 P6-02 协议处理 `Request`/`Heartbeat`/`Shutdown`。
4. 敏感能力由主进程 `IpcPermissionGate` 授权；不信任插件自报身份。

## 参考

`plugins/examples/process-echo/` 是完整示例；端到端测试见
`apps/plugin-host/tests/e2e.rs`（`cargo test -p astra-plugin-host`）。
