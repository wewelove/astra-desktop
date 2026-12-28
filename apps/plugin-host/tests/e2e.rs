//! 进程插件端到端测试（P6，TCP loopback）。
//!
//! 真实启动 `astra-plugin-host` 子进程，主进程侧用 `PluginHostClient`
//! 完成握手、能力请求、心跳与关闭。验证：
//! - 插件可以独立启动并通信（§13.4）。
//! - 返回值为受控纯数据（不暴露内部对象）。
//! - 插件退出后资源回收（子进程 wait）。

use std::time::Duration;

use astra_plugin_process::host_client::PluginHostClient;
use astra_plugin_process::transport::bind_loopback;

#[test]
fn spawn_handshake_request_heartbeat_shutdown() {
    let (listener, _addr) = bind_loopback().expect("bind loopback");
    let host_exe = std::path::Path::new(env!("CARGO_BIN_EXE_astra-plugin-host"));

    let mut client = PluginHostClient::spawn(
        listener,
        host_exe,
        "com.astra.example",
        7,
        Duration::from_secs(5),
    )
    .expect("spawn and handshake");
    assert_eq!(client.instance_id(), 7);

    // 能力请求：示例插件以受控 JSON 回显。
    let response = client
        .request("workspace.read", serde_json::json!({ "path": "demo" }))
        .expect("request");
    assert!(response.ok);
    let result = response.result.expect("result");
    assert_eq!(result["plugin_id"], "com.astra.example");
    assert_eq!(result["capability"], "workspace.read");
    assert_eq!(result["params"]["path"], "demo");

    // 心跳与关闭。
    client.heartbeat().expect("heartbeat");
    client.shutdown().expect("shutdown");
}

#[test]
fn spawn_with_unreachable_exe_fails_fast() {
    let (listener, _addr) = bind_loopback().expect("bind loopback");
    let bogus = std::path::Path::new("definitely-not-a-real-astra-plugin-host-binary");
    let result = PluginHostClient::spawn(
        listener,
        bogus,
        "com.astra.example",
        8,
        Duration::from_secs(1),
    );
    assert!(result.is_err());
}
