#![allow(missing_docs)]

//! Astra 独立进程插件 IPC 协议与主进程管理（P6-02、P6-03/04/05）。
//!
//! 协议层传输无关：定义消息、握手、版本协商、身份、请求/响应/事件/错误/关闭/心跳，
//! 以及长度前缀帧与最大尺寸校验。传输与管理层实现 TCP loopback 真实子进程接入。
//! 不依赖 GPUI / 平台 API，可独立单元测试。

pub mod auth;
pub mod host_client;
pub mod manager;
pub mod supervisor;
pub mod transport;

pub use auth::IpcPermissionGate;
pub use manager::{ManagerError, ProcessPluginManager, RunningPlugin};
pub use supervisor::{
    ProcessRecord, ProcessState, ProcessSupervisor, RestartPolicy, SupervisorAction,
};

use serde::{Deserialize, Serialize};

/// 当前 IPC 协议版本（字符串，便于协商与展示）。
pub const IPC_PROTOCOL_VERSION: &str = "1.0.0";

/// 单条消息最大字节数（帧 payload 上限）：1 MiB。
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

/// 长度前缀字节数（大端 u32）。
pub const LENGTH_PREFIX_BYTES: usize = 4;

/// 协议版本信息（握手阶段的双方声明）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolVersion {
    /// 版本号（如 `1.0.0`）。
    pub version: String,
    /// 支持的最小版本（如 `1.0.0`）。
    pub min_supported: String,
}

impl ProtocolVersion {
    /// 当前实现的版本声明。
    pub fn current() -> Self {
        Self {
            version: IPC_PROTOCOL_VERSION.to_string(),
            min_supported: IPC_PROTOCOL_VERSION.to_string(),
        }
    }

    /// 检查对方声明是否包含当前版本。
    ///
    /// 当前只做精确版本匹配（前缀解析的 semver 协商留待后续）；
    /// 未知版本视为不兼容，拒绝握手，不猜测。
    pub fn is_compatible_with(&self, peer: &ProtocolVersion) -> bool {
        peer.version == self.version && peer.min_supported == self.min_supported
    }
}

/// 插件身份（握手时由插件声明，主进程校验）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginIdentity {
    /// 插件声明 ID（如 `com.astra.foo`）。
    pub plugin_id: String,
    /// 插件版本。
    pub version: String,
    /// 进程内唯一实例 ID（由主进程分配后下发，握手时可为 0）。
    pub instance_id: u64,
}

/// 握手请求（插件 -> 主进程）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandshakeRequest {
    pub protocol: ProtocolVersion,
    pub identity: PluginIdentity,
    /// 主进程下发的认证 token；首次握手时为空，由主进程在 challenge 中给出。
    pub token: String,
}

/// 握手响应（主进程 -> 插件）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandshakeResponse {
    /// 是否接受。
    pub accepted: bool,
    /// 协商后的协议版本（接受时）。
    pub protocol: ProtocolVersion,
    /// 分配给插件的进程内实例 ID。
    pub instance_id: u64,
    /// 认证 token（插件后续所有消息须携带）。
    pub token: String,
    /// 拒绝原因。
    pub reason: Option<String>,
}

/// IPC 请求。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcRequest {
    /// 请求 ID（用于匹配响应）。
    pub request_id: u64,
    /// 插件实例 ID。
    pub instance_id: u64,
    /// 认证 token。
    pub token: String,
    /// 调用的能力名（如 `workspace.read`）。
    pub capability: String,
    /// 请求参数（纯 JSON）。
    pub params: serde_json::Value,
}

/// IPC 响应。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcResponse {
    pub request_id: u64,
    pub instance_id: u64,
    /// 是否成功。
    pub ok: bool,
    /// 成功结果（纯 JSON）。
    pub result: Option<serde_json::Value>,
    /// 失败错误。
    pub error: Option<IpcError>,
}

/// IPC 事件（主进程 -> 插件的单向通知）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcEvent {
    pub instance_id: u64,
    /// 事件名。
    pub event: String,
    /// 事件数据（纯 JSON）。
    pub payload: serde_json::Value,
}

/// IPC 错误码与结构。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpcErrorCode {
    /// 协议版本不兼容。
    IncompatibleVersion,
    /// 认证 token 无效。
    Unauthorized,
    /// 消息非法（Schema 不符、字段缺失）。
    InvalidMessage,
    /// 消息超过最大尺寸。
    TooLarge,
    /// 请求能力未授权。
    PermissionDenied,
    /// 请求超时。
    Timeout,
    /// 插件内部错误。
    PluginError,
    /// 主进程内部错误。
    Internal,
}

/// IPC 错误。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcError {
    pub code: IpcErrorCode,
    pub message: String,
}

impl IpcError {
    pub fn new(code: IpcErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// 顶层消息枚举（所有线上消息的统一 envelope）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpcMessage {
    HandshakeRequest(HandshakeRequest),
    HandshakeResponse(HandshakeResponse),
    Request(IpcRequest),
    Response(IpcResponse),
    Event(IpcEvent),
    /// 心跳（双向）。
    Heartbeat {
        instance_id: u64,
        token: String,
        /// 发送方时间戳（毫秒）。
        timestamp_ms: u64,
    },
    /// 关闭连接（双向）。
    Shutdown {
        instance_id: u64,
        token: String,
        reason: Option<String>,
    },
}

/// 帧校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// 长度前缀不足 4 字节。
    IncompletePrefix,
    /// 声明长度超过上限。
    TooLarge { declared: usize },
    /// 帧体不足声明长度。
    IncompleteBody { expected: usize, actual: usize },
    /// JSON 解析或 Schema 校验失败。
    InvalidPayload(String),
}

/// 编码一帧：4 字节大端长度前缀 + JSON payload。
pub fn encode_frame(message: &IpcMessage) -> Result<Vec<u8>, FrameError> {
    let payload =
        serde_json::to_vec(message).map_err(|e| FrameError::InvalidPayload(e.to_string()))?;
    if payload.len() > MAX_MESSAGE_BYTES {
        return Err(FrameError::TooLarge {
            declared: payload.len(),
        });
    }
    let len = payload.len() as u32;
    let mut frame = Vec::with_capacity(LENGTH_PREFIX_BYTES + payload.len());
    frame.extend_from_slice(&len.to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

/// 从字节流前缀解析声明长度。
pub fn declared_length(prefix: &[u8]) -> Result<usize, FrameError> {
    if prefix.len() < LENGTH_PREFIX_BYTES {
        return Err(FrameError::IncompletePrefix);
    }
    let len = u32::from_be_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]) as usize;
    if len > MAX_MESSAGE_BYTES {
        return Err(FrameError::TooLarge { declared: len });
    }
    Ok(len)
}

/// 从完整帧体解析消息（不含长度前缀）。
pub fn decode_payload(body: &[u8]) -> Result<IpcMessage, FrameError> {
    serde_json::from_slice(body).map_err(|e| FrameError::InvalidPayload(e.to_string()))
}

/// 校验请求 Schema（必填字段非空、token 非空、capability 非空）。
pub fn validate_request(request: &IpcRequest) -> Result<(), IpcError> {
    if request.token.is_empty() {
        return Err(IpcError::new(
            IpcErrorCode::Unauthorized,
            "missing authentication token",
        ));
    }
    if request.capability.is_empty() {
        return Err(IpcError::new(
            IpcErrorCode::InvalidMessage,
            "missing capability",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> PluginIdentity {
        PluginIdentity {
            plugin_id: "com.astra.foo".to_string(),
            version: "1.0.0".to_string(),
            instance_id: 0,
        }
    }

    #[test]
    fn version_negotiation() {
        let a = ProtocolVersion::current();
        let b = ProtocolVersion::current();
        assert!(a.is_compatible_with(&b));
        let mut bad = ProtocolVersion::current();
        bad.version = "2.0.0".to_string();
        assert!(!a.is_compatible_with(&bad));
    }

    #[test]
    fn frame_roundtrip() {
        let msg = IpcMessage::HandshakeRequest(HandshakeRequest {
            protocol: ProtocolVersion::current(),
            identity: identity(),
            token: String::new(),
        });
        let frame = encode_frame(&msg).expect("encode");
        let len = declared_length(&frame).expect("declared length");
        assert_eq!(len, frame.len() - LENGTH_PREFIX_BYTES);
        let decoded = decode_payload(&frame[LENGTH_PREFIX_BYTES..]).expect("decode");
        assert_eq!(msg, decoded);
    }

    #[test]
    fn incomplete_prefix_rejected() {
        assert_eq!(declared_length(&[0, 0]), Err(FrameError::IncompletePrefix));
    }

    #[test]
    fn oversized_declared_length_rejected() {
        let prefix = (MAX_MESSAGE_BYTES as u32 + 1).to_be_bytes();
        assert!(matches!(
            declared_length(&prefix),
            Err(FrameError::TooLarge { .. })
        ));
    }

    #[test]
    fn malformed_json_rejected() {
        assert!(matches!(
            decode_payload(b"not json"),
            Err(FrameError::InvalidPayload(_))
        ));
    }

    #[test]
    fn request_schema_validation() {
        let mut req = IpcRequest {
            request_id: 1,
            instance_id: 2,
            token: String::new(),
            capability: "workspace.read".to_string(),
            params: serde_json::json!({}),
        };
        assert!(matches!(
            validate_request(&req),
            Err(IpcError {
                code: IpcErrorCode::Unauthorized,
                ..
            })
        ));
        req.token = "token".to_string();
        req.capability.clear();
        assert!(matches!(
            validate_request(&req),
            Err(IpcError {
                code: IpcErrorCode::InvalidMessage,
                ..
            })
        ));
        req.capability = "workspace.read".to_string();
        assert!(validate_request(&req).is_ok());
    }

    #[test]
    fn heartbeat_and_shutdown_messages_serialize() {
        let hb = IpcMessage::Heartbeat {
            instance_id: 1,
            token: "t".to_string(),
            timestamp_ms: 123,
        };
        let shutdown = IpcMessage::Shutdown {
            instance_id: 1,
            token: "t".to_string(),
            reason: Some("bye".to_string()),
        };
        for msg in [hb, shutdown] {
            let frame = encode_frame(&msg).expect("encode");
            let decoded = decode_payload(&frame[LENGTH_PREFIX_BYTES..]).expect("decode");
            assert_eq!(msg, decoded);
        }
    }
}
