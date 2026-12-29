//! 主进程侧进程插件管理器（P6-03/P6-04/P6-05 应用接入）。
//!
//! 串联 [`crate::PluginHostClient`]（真实子进程 + TCP loopback IPC）、
//! [`crate::ProcessSupervisor`]（状态机/崩溃/心跳/清理）与
//! [`crate::IpcPermissionGate`]（复用 P3 `PermissionManager` 授权与审计）。
//!
//! 关键安全约束（P6-05）：`instance_id → plugin_id` 的映射由主进程在 spawn 时
//! 建立，**绝不信任插件自报身份**；所有 capability 请求在发送前经
//! `IpcPermissionGate::authorize` 检查并写审计。

use std::collections::HashMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use astra_plugin_permissions::PermissionManager;

use crate::host_client::{ClientError, PluginHostClient};
use crate::supervisor::{ProcessSupervisor, RestartPolicy};
use crate::transport::{TransportError, bind_loopback};
use crate::{IpcError, IpcResponse};

/// 已运行的进程插件句柄。
pub struct RunningPlugin {
    /// 主进程分配的实例 ID（身份映射的键）。
    pub instance_id: u64,
    /// 主进程映射的插件声明 ID（不信任插件自报）。
    pub plugin_id: String,
    client: PluginHostClient,
}

/// 管理器错误。
#[derive(Debug)]
pub enum ManagerError {
    /// 传输层错误（含 loopback 绑定）。
    Transport(TransportError),
    /// 子进程启动/握手失败。
    Client(ClientError),
    /// 权限检查失败。
    Permission(IpcError),
    /// 未知实例 ID。
    UnknownInstance(u64),
}

impl From<TransportError> for ManagerError {
    fn from(err: TransportError) -> Self {
        Self::Transport(err)
    }
}

impl From<ClientError> for ManagerError {
    fn from(err: ClientError) -> Self {
        Self::Client(err)
    }
}

impl From<IpcError> for ManagerError {
    fn from(err: IpcError) -> Self {
        Self::Permission(err)
    }
}

/// 主进程侧进程插件管理器。
pub struct ProcessPluginManager {
    host_exe: PathBuf,
    timeout: Duration,
    supervisor: ProcessSupervisor,
    plugins: HashMap<u64, RunningPlugin>,
    /// 主进程权威身份映射：instance_id → plugin_id（P6-05）。
    identity_map: HashMap<u64, String>,
    next_instance_id: u64,
}

impl ProcessPluginManager {
    /// 用指定 `astra-plugin-host` 可执行文件路径构造管理器。
    pub fn new(host_exe: impl Into<PathBuf>) -> Self {
        Self::with_timeout(host_exe, Duration::from_secs(3))
    }

    /// 自定义 IPC 超时。
    pub fn with_timeout(host_exe: impl Into<PathBuf>, timeout: Duration) -> Self {
        Self {
            host_exe: host_exe.into(),
            timeout,
            supervisor: ProcessSupervisor::new(),
            plugins: HashMap::new(),
            identity_map: HashMap::new(),
            next_instance_id: 1,
        }
    }

    /// 返回宿主可执行文件路径。
    pub fn host_exe(&self) -> &Path {
        &self.host_exe
    }

    /// 返回进程状态机只读引用。
    pub fn supervisor(&self) -> &ProcessSupervisor {
        &self.supervisor
    }

    /// 返回主进程权威身份映射（测试与诊断用）。
    pub fn identity_of(&self, instance_id: u64) -> Option<&str> {
        self.identity_map.get(&instance_id).map(String::as_str)
    }

    /// 启动一个独立进程插件：绑定随机 loopback 端口 → spawn → 握手 → 登记状态。
    pub fn spawn(
        &mut self,
        plugin_id: &str,
        restart_policy: RestartPolicy,
    ) -> Result<u64, ManagerError> {
        let instance_id = self.next_instance_id;
        self.next_instance_id += 1;
        let (listener, _addr): (TcpListener, _) =
            bind_loopback().map_err(ManagerError::Transport)?;
        self.supervisor
            .register(plugin_id, instance_id, restart_policy);
        let client = PluginHostClient::spawn(
            listener,
            &self.host_exe,
            plugin_id,
            instance_id,
            self.timeout,
        )?;
        self.supervisor.mark_running(instance_id);
        self.identity_map.insert(instance_id, plugin_id.to_string());
        self.plugins.insert(
            instance_id,
            RunningPlugin {
                instance_id,
                plugin_id: plugin_id.to_string(),
                client,
            },
        );
        Ok(instance_id)
    }

    /// 发送一条已授权的 IPC 能力请求。
    ///
    /// 权限检查使用主进程映射的 `plugin_id`（`identity_map`），不信任插件消息中的任何身份字段。
    pub fn request(
        &mut self,
        instance_id: u64,
        capability: &str,
        params: serde_json::Value,
        permissions: &mut PermissionManager,
    ) -> Result<IpcResponse, ManagerError> {
        let plugin_id = self
            .identity_map
            .get(&instance_id)
            .ok_or(ManagerError::UnknownInstance(instance_id))?
            .clone();
        let probe = crate::IpcRequest {
            request_id: 0,
            instance_id,
            token: self
                .plugins
                .get(&instance_id)
                .map(|p| p.client.token().to_string())
                .unwrap_or_default(),
            capability: capability.to_string(),
            params: params.clone(),
        };
        crate::IpcPermissionGate::authorize(&probe, &plugin_id, permissions)?;
        let plugin = self
            .plugins
            .get_mut(&instance_id)
            .ok_or(ManagerError::UnknownInstance(instance_id))?;
        Ok(plugin.client.request(capability, params)?)
    }

    /// 发送心跳并刷新监控时间戳。
    pub fn heartbeat(&mut self, instance_id: u64) -> Result<(), ManagerError> {
        let plugin = self
            .plugins
            .get_mut(&instance_id)
            .ok_or(ManagerError::UnknownInstance(instance_id))?;
        plugin.client.heartbeat()?;
        self.supervisor.heartbeat(instance_id);
        Ok(())
    }

    /// 检测心跳超时，返回无响应实例列表。
    pub fn detect_timeouts(&mut self) -> Vec<u64> {
        self.supervisor.detect_heartbeat_timeouts()
    }

    /// 正常关闭一个实例并回收子进程与映射。
    pub fn shutdown(&mut self, instance_id: u64) -> Result<(), ManagerError> {
        self.supervisor.shutdown(instance_id);
        if let Some(mut plugin) = self.plugins.remove(&instance_id) {
            plugin.client.shutdown()?;
        }
        self.identity_map.remove(&instance_id);
        self.supervisor.cleanup_stopped(instance_id);
        Ok(())
    }

    /// 主进程退出：关闭并回收所有进程插件。
    pub fn shutdown_all(&mut self) -> Vec<u64> {
        let ids = self.supervisor.shutdown_all();
        for id in &ids {
            if let Some(mut plugin) = self.plugins.remove(id) {
                let _ = plugin.client.shutdown();
            }
            self.identity_map.remove(id);
            self.supervisor.cleanup_stopped(*id);
        }
        ids
    }

    /// 返回当前运行的实例 ID 列表。
    pub fn running_instances(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = self.plugins.keys().copied().collect();
        ids.sort_unstable();
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProcessState;

    #[test]
    fn identity_map_is_authoritative_without_spawning() {
        let mut manager = ProcessPluginManager::new("astra-plugin-host");
        // 手工构造映射（测试权限闸门不信任插件自报身份）。
        manager
            .identity_map
            .insert(7, "com.astra.allowed".to_string());
        let mut permissions = PermissionManager::new();
        permissions.request_permission("com.astra.allowed", "workspace.read", None::<String>);
        permissions.approve("com.astra.allowed", "workspace.read", None::<String>);

        // 未知实例必须先被拒绝，不会触达网络。
        let err = manager
            .request(
                999,
                "workspace.read",
                serde_json::json!({}),
                &mut permissions,
            )
            .unwrap_err();
        assert!(matches!(err, ManagerError::UnknownInstance(999)));
        assert_eq!(manager.identity_of(7), Some("com.astra.allowed"));
    }

    #[test]
    fn shutdown_all_clears_mappings() {
        let mut manager = ProcessPluginManager::new("astra-plugin-host");
        manager.identity_map.insert(1, "com.astra.a".to_string());
        manager
            .supervisor
            .register("com.astra.a", 1, RestartPolicy::Never);
        manager.supervisor.mark_running(1);
        assert_eq!(manager.supervisor.state_of(1), Some(ProcessState::Running));
        let ids = manager.shutdown_all();
        assert_eq!(ids, vec![1]);
        assert!(manager.identity_of(1).is_none());
        assert!(manager.running_instances().is_empty());
    }
}
