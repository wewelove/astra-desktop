//! 进程插件端到端测试（P6，TCP loopback）。
//!
//! 真实启动 `astra-plugin-host` 子进程，主进程侧用 `PluginHostClient`
//! 完成握手、能力请求、心跳与关闭。验证：
//! - 插件可以独立启动并通信（§13.4）。
//! - 返回值为受控纯数据（不暴露内部对象）。
//! - 插件退出后资源回收（子进程 wait）。

use std::time::Duration;

use astra_plugin_permissions::PermissionManager;
use astra_plugin_process::host_client::PluginHostClient;
use astra_plugin_process::transport::bind_loopback;
use astra_plugin_process::{ManagerError, ProcessPluginManager, ProcessState, RestartPolicy};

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

#[test]
fn manager_spawn_authorized_request_and_shutdown_all() {
    let host_exe = std::path::Path::new(env!("CARGO_BIN_EXE_astra-plugin-host"));
    let mut manager = ProcessPluginManager::new(host_exe);
    let instance_id = manager
        .spawn("com.astra.managed", RestartPolicy::Never)
        .expect("spawn via manager");
    assert_eq!(manager.identity_of(instance_id), Some("com.astra.managed"));
    assert_eq!(
        manager.supervisor().state_of(instance_id),
        Some(ProcessState::Running)
    );

    let mut permissions = PermissionManager::new();
    permissions.request_permission("com.astra.managed", "workspace.read", None::<String>);
    permissions.approve("com.astra.managed", "workspace.read", None::<String>);

    // 未授权能力被主进程权限闸门拒绝（不会发送到插件）。
    let denied = manager.request(
        instance_id,
        "workspace.write",
        serde_json::json!({}),
        &mut permissions,
    );
    assert!(matches!(denied, Err(ManagerError::Permission(_))));

    // 已授权能力返回受控纯数据。
    let response = manager
        .request(
            instance_id,
            "workspace.read",
            serde_json::json!({ "path": "managed" }),
            &mut permissions,
        )
        .expect("authorized request");
    assert!(response.ok);
    assert_eq!(
        response.result.expect("result")["plugin_id"],
        "com.astra.managed"
    );

    manager.heartbeat(instance_id).expect("heartbeat");
    assert_eq!(manager.shutdown_all(), vec![instance_id]);
    assert!(manager.identity_of(instance_id).is_none());
    assert!(manager.running_instances().is_empty());
}
