//! Astra Plugin Host（P6-03，ADR 已确认 TCP loopback）。
//!
//! 两种模式：
//! - `--connect <addr> --plugin-id <id> --instance-id <n>`：插件端主循环，
//!   连接主进程、握手、处理 Request/Heartbeat/Shutdown。
//! - `--protocol-check`：无传输的协议自测（无需主进程）。

use std::net::SocketAddr;
use std::time::Duration;

use astra_plugin_process::transport::{receive_frame, send_frame, set_timeout};
use astra_plugin_process::{
    HandshakeRequest, HandshakeResponse, IPC_PROTOCOL_VERSION, IpcMessage, IpcResponse,
    ProtocolVersion,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--protocol-check") => protocol_check(),
        Some("--connect") => {
            let addr = match args.get(2).and_then(|s| s.parse::<SocketAddr>().ok()) {
                Some(addr) => addr,
                None => fatal("--connect requires a socket address like 127.0.0.1:12345"),
            };
            let plugin_id = args
                .get(4)
                .cloned()
                .unwrap_or_else(|| "com.astra.example".to_string());
            let instance_id = args.get(6).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            if let Err(e) = run_plugin_endpoint(addr, &plugin_id, instance_id) {
                eprintln!("plugin-host exited with error: {e}");
                std::process::exit(1);
            }
        }
        Some("--help") | None => help(),
        Some(other) => fatal(&format!("unknown argument: {other} (try --help)")),
    }
}

fn protocol_check() {
    use astra_plugin_process::{
        IpcMessage, LENGTH_PREFIX_BYTES, PluginIdentity, declared_length, decode_payload,
        encode_frame,
    };
    let plugin_id = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "com.astra.example".to_string());
    let message = IpcMessage::HandshakeRequest(HandshakeRequest {
        protocol: ProtocolVersion::current(),
        identity: PluginIdentity {
            plugin_id: plugin_id.clone(),
            version: "1.0.0".to_string(),
            instance_id: 0,
        },
        token: String::new(),
    });
    let frame = encode_frame(&message).expect("encode handshake frame");
    let _declared = declared_length(&frame).expect("valid prefix");
    let decoded = decode_payload(&frame[LENGTH_PREFIX_BYTES..]).expect("decode payload");
    assert_eq!(message, decoded);
    println!(
        "plugin-host protocol OK: version={}, frame={} bytes, plugin={plugin_id}",
        IPC_PROTOCOL_VERSION,
        frame.len()
    );
}

/// 插件端主循环：连接主进程、握手、处理消息。
fn run_plugin_endpoint(addr: SocketAddr, plugin_id: &str, instance_id: u64) -> Result<(), String> {
    let mut stream = astra_plugin_process::transport::connect(addr)
        .map_err(|e| format!("connect failed: {e}"))?;
    set_timeout(&stream, Duration::from_secs(5)).map_err(|e| format!("set timeout: {e}"))?;

    // 1. 接收主进程的握手请求（含 token）。
    let request = match receive_frame(&mut stream).map_err(|e| format!("receive handshake: {e}"))? {
        IpcMessage::HandshakeRequest(req) => req,
        other => return Err(format!("expected handshake request, got {other:?}")),
    };
    if !ProtocolVersion::current().is_compatible_with(&request.protocol) {
        let _ = send_frame(
            &mut stream,
            &IpcMessage::HandshakeResponse(HandshakeResponse {
                accepted: false,
                protocol: ProtocolVersion::current(),
                instance_id,
                token: String::new(),
                reason: Some("incompatible protocol version".to_string()),
            }),
        );
        return Err("incompatible protocol version".to_string());
    }
    if request.identity.plugin_id != plugin_id {
        return Err(format!(
            "plugin id mismatch: expected {plugin_id}, got {}",
            request.identity.plugin_id
        ));
    }

    // 2. 回握手响应，回显 token 与实例 ID 供主进程校验。
    send_frame(
        &mut stream,
        &IpcMessage::HandshakeResponse(HandshakeResponse {
            accepted: true,
            protocol: ProtocolVersion::current(),
            instance_id,
            token: request.token.clone(),
            reason: None,
        }),
    )
    .map_err(|e| format!("send handshake response: {e}"))?;

    // 3. 主循环：请求/心跳/关闭。
    loop {
        match receive_frame(&mut stream) {
            Ok(IpcMessage::Request(req)) => {
                // 示例插件：以受控纯数据回显 capability 与参数，不暴露任何内部对象。
                let result = serde_json::json!({
                    "plugin_id": plugin_id,
                    "capability": req.capability,
                    "params": req.params,
                });
                let response = IpcMessage::Response(IpcResponse {
                    request_id: req.request_id,
                    instance_id: req.instance_id,
                    ok: true,
                    result: Some(result),
                    error: None,
                });
                send_frame(&mut stream, &response).map_err(|e| format!("send response: {e}"))?;
            }
            Ok(IpcMessage::Heartbeat { .. }) => {
                // 心跳无需响应；主进程以发送成功判定存活。
            }
            Ok(IpcMessage::Shutdown { .. }) => {
                return Ok(());
            }
            Ok(other) => {
                return Err(format!("unexpected message in main loop: {other:?}"));
            }
            Err(e) => {
                return Err(format!("receive failed (disconnect/timeout): {e}"));
            }
        }
    }
}

fn help() {
    println!("Astra Plugin Host (P6-03, TCP loopback IPC)");
    println!("usage:");
    println!("  astra-plugin-host --connect <addr> --plugin-id <id> --instance-id <n>");
    println!("      Connect to the Astra host and serve plugin IPC requests.");
    println!("  astra-plugin-host --protocol-check [plugin-id]");
    println!("      Verify the IPC protocol layer without starting a transport.");
    println!("  astra-plugin-host --help");
}

fn fatal(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2);
}
