//! 主进程侧的独立插件进程客户端（P6-03/P6-04）。
//!
//! 绑定 loopback、启动 `astra-plugin-host` 子进程、握手、发请求、心跳、
//! 关闭并回收子进程。传输使用 P6-02 协议 + `transport` 模块。

use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::transport::{TransportError, receive_frame, send_frame, set_timeout};
use crate::{
    HandshakeRequest, IpcMessage, IpcRequest, IpcResponse, PluginIdentity, ProtocolVersion,
};

/// 客户端错误。
#[derive(Debug)]
pub enum ClientError {
    Transport(TransportError),
    /// 子进程启动失败。
    Spawn(std::io::Error),
    /// 握手失败（版本不兼容或被拒绝）。
    Handshake(String),
    /// 响应不匹配请求 ID。
    MismatchedResponse {
        expected: u64,
        got: u64,
    },
}

impl From<TransportError> for ClientError {
    fn from(err: TransportError) -> Self {
        Self::Transport(err)
    }
}

impl From<std::io::Error> for ClientError {
    fn from(err: std::io::Error) -> Self {
        Self::Spawn(err)
    }
}

/// 主进程侧插件进程客户端。
pub struct PluginHostClient {
    stream: std::net::TcpStream,
    child: Child,
    instance_id: u64,
    token: String,
    next_request_id: u64,
}

impl PluginHostClient {
    /// 启动插件宿主进程并完成握手。
    ///
    /// `listener`：已绑定到 127.0.0.1 随机端口的 TcpListener。
    /// `host_exe`：插件宿主二进制路径（`astra-plugin-host`）。
    /// `plugin_id`：插件声明 ID。
    /// `instance_id`：主进程分配的实例 ID。
    pub fn spawn(
        listener: TcpListener,
        host_exe: &std::path::Path,
        plugin_id: &str,
        instance_id: u64,
        timeout: Duration,
    ) -> Result<Self, ClientError> {
        let addr = listener.local_addr()?;

        // 启动子进程：作为插件端连接主进程的 loopback 地址。
        let child = Command::new(host_exe)
            .arg("--connect")
            .arg(addr.to_string())
            .arg("--plugin-id")
            .arg(plugin_id)
            .arg("--instance-id")
            .arg(instance_id.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;

        // 等待插件端连接：阻塞 accept；连接超时由子进程的握手读写超时覆盖。
        let (mut stream, _) = listener.accept()?;
        set_timeout(&stream, timeout)?;

        // 握手：主进程 -> 插件端。
        let token = format!("astra-token-{instance_id}");
        let handshake = IpcMessage::HandshakeRequest(HandshakeRequest {
            protocol: ProtocolVersion::current(),
            identity: PluginIdentity {
                plugin_id: plugin_id.to_string(),
                version: "1.0.0".to_string(),
                instance_id,
            },
            token: token.clone(),
        });
        send_frame(&mut stream, &handshake)?;

        // 接收握手响应。插件端回传相同 token（证明它持有主进程下发的 token）。
        let response = receive_frame(&mut stream)?;
        let accepted = match response {
            IpcMessage::HandshakeResponse(resp) => resp,
            other => {
                return Err(ClientError::Handshake(format!(
                    "unexpected message: {other:?}"
                )));
            }
        };
        if !accepted.accepted || accepted.token != token || accepted.instance_id != instance_id {
            return Err(ClientError::Handshake(format!(
                "handshake rejected: reason={:?}",
                accepted.reason
            )));
        }

        Ok(Self {
            stream,
            child,
            instance_id,
            token,
            next_request_id: 1,
        })
    }

    /// 发送一条能力请求并等待响应。
    pub fn request(
        &mut self,
        capability: &str,
        params: serde_json::Value,
    ) -> Result<IpcResponse, ClientError> {
        let request_id = self.next_request_id;
        self.next_request_id += 1;
        let request = IpcMessage::Request(IpcRequest {
            request_id,
            instance_id: self.instance_id,
            token: self.token.clone(),
            capability: capability.to_string(),
            params,
        });
        send_frame(&mut self.stream, &request)?;
        match receive_frame(&mut self.stream)? {
            IpcMessage::Response(resp) => {
                if resp.request_id != request_id {
                    return Err(ClientError::MismatchedResponse {
                        expected: request_id,
                        got: resp.request_id,
                    });
                }
                Ok(resp)
            }
            other => Err(ClientError::Handshake(format!(
                "unexpected response message: {other:?}"
            ))),
        }
    }

    /// 发送心跳。
    pub fn heartbeat(&mut self) -> Result<(), ClientError> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        send_frame(
            &mut self.stream,
            &IpcMessage::Heartbeat {
                instance_id: self.instance_id,
                token: self.token.clone(),
                timestamp_ms: now,
            },
        )?;
        Ok(())
    }

    /// 请求插件关闭，然后等待子进程退出并回收资源。
    pub fn shutdown(&mut self) -> Result<(), ClientError> {
        let _ = send_frame(
            &mut self.stream,
            &IpcMessage::Shutdown {
                instance_id: self.instance_id,
                token: self.token.clone(),
                reason: Some("host shutdown".to_string()),
            },
        );
        let _ = self.child.wait();
        Ok(())
    }

    /// 强制终止子进程（崩溃/无响应时）。
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// 返回实例 ID。
    pub const fn instance_id(&self) -> u64 {
        self.instance_id
    }

    /// 返回认证 token（测试用）。
    pub fn token(&self) -> &str {
        &self.token
    }
}

/// 便于测试构造一个已握手的响应消息。
#[cfg(test)]
pub fn accepted_handshake(instance_id: u64, token: String) -> crate::HandshakeResponse {
    crate::HandshakeResponse {
        accepted: true,
        protocol: ProtocolVersion::current(),
        instance_id,
        token,
        reason: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_handshake_helper() {
        let resp = accepted_handshake(7, "tok".to_string());
        assert!(resp.accepted);
        assert_eq!(resp.instance_id, 7);
        assert_eq!(resp.token, "tok");
    }

    #[test]
    fn mismatched_response_error_carries_ids() {
        let err = ClientError::MismatchedResponse {
            expected: 1,
            got: 2,
        };
        assert!(format!("{err:?}").contains("MismatchedResponse"));
    }

    #[test]
    fn handshake_error_is_descriptive() {
        let err = ClientError::Handshake("version mismatch".to_string());
        assert!(format!("{err:?}").contains("version mismatch"));
    }
}
