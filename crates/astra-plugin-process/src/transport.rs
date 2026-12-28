//! TCP loopback IPC 传输（P6，ADR 已确认）。
//!
//! 基于 `std::net::{TcpListener, TcpStream}`：帧格式沿用 P6-02 的
//! “4 字节大端长度前缀 + JSON”，由协议层提供 `encode_frame`/`declared_length`/
//! `decode_payload`。本模块只做可靠收发，不解释业务语义。
//! 安全：随机端口由 OS 分配（绑定 127.0.0.1:0），握手 token 由主进程下发，
//! 插件后续消息须携带 token（由 P6-05 `IpcPermissionGate` 校验）。

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use crate::{
    FrameError, IpcMessage, LENGTH_PREFIX_BYTES, declared_length, decode_payload, encode_frame,
};

/// 本机回环地址。
pub const LOOPBACK_ADDR: &str = "127.0.0.1";

/// 传输错误。
#[derive(Debug)]
pub enum TransportError {
    /// I/O 错误（连接、读写、超时）。
    Io(std::io::Error),
    /// 帧校验错误。
    Frame(FrameError),
    /// 对端提前关闭（读到了 0 字节）。
    PeerClosed,
}

impl From<std::io::Error> for TransportError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<FrameError> for TransportError {
    fn from(err: FrameError) -> Self {
        Self::Frame(err)
    }
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "transport io error: {e}"),
            Self::Frame(e) => write!(f, "transport frame error: {e:?}"),
            Self::PeerClosed => f.write_str("peer closed connection"),
        }
    }
}

/// 在 127.0.0.1 上绑定随机端口并监听。
pub fn bind_loopback() -> Result<(TcpListener, SocketAddr), TransportError> {
    let listener = TcpListener::bind(format!("{LOOPBACK_ADDR}:0"))?;
    let addr = listener.local_addr()?;
    Ok((listener, addr))
}

/// 写入一帧到 TCP 流。
pub fn send_frame(stream: &mut TcpStream, message: &IpcMessage) -> Result<(), TransportError> {
    let frame = encode_frame(message)?;
    stream.write_all(&frame)?;
    stream.flush()?;
    Ok(())
}

/// 从 TCP 流读取一帧。
///
/// 先读 4 字节前缀，校验长度上限，再读满 body。超时由调用方通过
/// `stream.set_read_timeout` 设置。
pub fn receive_frame(stream: &mut TcpStream) -> Result<IpcMessage, TransportError> {
    let mut prefix = [0u8; LENGTH_PREFIX_BYTES];
    let mut read = 0;
    while read < LENGTH_PREFIX_BYTES {
        let n = stream.read(&mut prefix[read..])?;
        if n == 0 {
            return Err(TransportError::PeerClosed);
        }
        read += n;
    }
    let len = declared_length(&prefix)?;
    let mut body = vec![0u8; len];
    let mut read = 0;
    while read < len {
        let n = stream.read(&mut body[read..])?;
        if n == 0 {
            return Err(TransportError::PeerClosed);
        }
        read += n;
    }
    Ok(decode_payload(&body)?)
}

/// 设置读写超时。
pub fn set_timeout(stream: &TcpStream, timeout: Duration) -> Result<(), TransportError> {
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    Ok(())
}

/// 连接本机地址。
pub fn connect(addr: SocketAddr) -> Result<TcpStream, TransportError> {
    Ok(TcpStream::connect(addr)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HandshakeRequest, HandshakeResponse, IpcMessage, PluginIdentity, ProtocolVersion};
    use std::thread;

    fn handshake_request() -> IpcMessage {
        IpcMessage::HandshakeRequest(HandshakeRequest {
            protocol: ProtocolVersion::current(),
            identity: PluginIdentity {
                plugin_id: "com.astra.foo".to_string(),
                version: "1.0.0".to_string(),
                instance_id: 0,
            },
            token: String::new(),
        })
    }

    #[test]
    fn bind_loopback_uses_127_and_random_port() {
        let (listener, addr) = bind_loopback().expect("bind");
        assert_eq!(addr.ip().to_string(), LOOPBACK_ADDR);
        assert!(listener.local_addr().unwrap().port() > 0);
    }

    #[test]
    fn send_receive_roundtrip_over_tcp() {
        let (listener, addr) = bind_loopback().expect("bind");
        let expected = handshake_request();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            set_timeout(&stream, Duration::from_secs(2)).unwrap();
            receive_frame(&mut stream).expect("receive")
        });
        let mut client = connect(addr).expect("connect");
        set_timeout(&client, Duration::from_secs(2)).unwrap();
        send_frame(&mut client, &expected).expect("send");
        let received = server.join().expect("server thread");
        assert_eq!(received, expected);
    }

    #[test]
    fn bidirectional_response_over_tcp() {
        let (listener, addr) = bind_loopback().expect("bind");
        let response = IpcMessage::HandshakeResponse(HandshakeResponse {
            accepted: true,
            protocol: ProtocolVersion::current(),
            instance_id: 7,
            token: "tok".to_string(),
            reason: None,
        });
        let expected = response.clone();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            set_timeout(&stream, Duration::from_secs(2)).unwrap();
            let _ = receive_frame(&mut stream).expect("receive request");
            send_frame(&mut stream, &response).expect("send response");
        });
        let mut client = connect(addr).expect("connect");
        set_timeout(&client, Duration::from_secs(2)).unwrap();
        send_frame(&mut client, &handshake_request()).expect("send request");
        let got = receive_frame(&mut client).expect("receive response");
        assert_eq!(got, expected);
        server.join().expect("server thread");
    }

    #[test]
    fn oversized_frame_rejected_before_body_read() {
        let (listener, addr) = bind_loopback().expect("bind");
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            // 发送一个声明超大长度的五个字节，仅前缀即可判定拒绝。
            let too_big = (crate::MAX_MESSAGE_BYTES as u32 + 1).to_be_bytes();
            stream.write_all(&too_big).unwrap();
        });
        let mut client = connect(addr).expect("connect");
        set_timeout(&client, Duration::from_secs(2)).unwrap();
        let result = receive_frame(&mut client);
        assert!(matches!(
            result,
            Err(TransportError::Frame(FrameError::TooLarge { .. }))
        ));
        server.join().expect("server thread");
    }

    #[test]
    fn peer_close_is_detected() {
        let (listener, addr) = bind_loopback().expect("bind");
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            drop(stream);
        });
        let mut client = connect(addr).expect("connect");
        set_timeout(&client, Duration::from_secs(2)).unwrap();
        let result = receive_frame(&mut client);
        assert!(matches!(result, Err(TransportError::PeerClosed)));
        server.join().expect("server thread");
    }
}
