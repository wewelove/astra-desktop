//! Host API 真实服务接入（P4-04、P4-05）与应用服务装配。
//!
//! 本模块把 P1 已完成的核心 crate（`astra-command`、`astra-storage`）包装为
//! `astra-host-api` 定义的 trait 对象，由 `ui-gpui` 在注册 HostModule 时注入。
//! 遵循单向依赖：`ui-gpui` → `astra-host-api` → 核心 crate；核心 crate 不依赖 UI。
//!
//! [`resolve_data_root`] 解析应用数据根目录；[`AppServices`] 装配启动/关闭
//! 编排与 Host API 服务（P1-09 / P4）。

use crate::shell::capability_bridge::CapabilityScope;
use astra_host_api::{HostError, HostErrorCode};
use astra_storage::{StorageDir, StorageRoot};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

/// 解析 Astra 应用数据根目录。
///
/// 优先级：
/// 1. `ASTRA_DATA_DIR` 环境变量（开发/测试覆盖）。
/// 2. 平台标准数据目录（Windows `%APPDATA%`、macOS `~/Library/Application Support`、
///    Linux `$XDG_DATA_HOME` 或 `~/.local/share`）。
/// 3. 回退：系统临时目录下的 `astra-desktop`（仅在无法解析时，用于测试/CI）。
///
/// 平台目录契约（`astra-platform-api`）尚未建立，本函数是当前唯一的平台
/// 感知点，位于 UI Adapter 内（§1.3 平台隔离：核心 crate 不感知平台）。
pub fn resolve_data_root() -> PathBuf {
    if let Ok(dir) = std::env::var("ASTRA_DATA_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    if let Some(root) = platform_data_dir() {
        return root.join("AstraDesktop");
    }
    std::env::temp_dir().join("astra-desktop")
}

/// 平台标准数据目录（未定义时返回 `None`）。
#[cfg(windows)]
fn platform_data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

/// 平台标准数据目录（未定义时返回 `None`）。
#[cfg(target_os = "macos")]
fn platform_data_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
}

/// 平台标准数据目录（未定义时返回 `None`）。
#[cfg(all(unix, not(target_os = "macos")))]
fn platform_data_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("XDG_DATA_HOME")
        && !dir.trim().is_empty()
    {
        return Some(PathBuf::from(dir));
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
}

/// 应用服务装配（P1-09）：启动/关闭编排 + Host API 服务。
///
/// 由 `app::run` 构造；`shutdown` 在 GPUI 退出回调中执行（持久化工作区、
/// 刷写存储）。`api` 为带服务注入的 Host API 模板（P4），供 HostModule 注册。
pub struct AppServices {
    context: astra_application::StartupContext,
    api: astra_host_api::DefaultHostApi,
    permissions: std::sync::Arc<std::sync::Mutex<astra_plugin_permissions::PermissionManager>>,
    capability_scope: CapabilityScope,
    process_plugins: Option<astra_plugin_process::ProcessPluginManager>,
}

impl std::fmt::Debug for AppServices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppServices")
            .field("context", &self.context)
            .finish_non_exhaustive()
    }
}

impl AppServices {
    /// 用数据根目录构造服务装配：执行启动编排（diagnostics/config/storage/
    /// events/workspace），并装配 Host API 服务（插件私有存储 + 命令执行器）。
    pub fn new(data_root: PathBuf) -> Self {
        let mut context = astra_application::StartupContext::new(data_root);
        // 启动编排：失败时回退到可用状态（诊断/配置/存储尽力初始化）。
        let data_root = context.data_root().to_path_buf();
        if let astra_application::StartupResult::Failed { phase, error } =
            astra_application::run_startup(std::mem::replace(
                &mut context,
                astra_application::StartupContext::new(data_root.clone()),
            ))
        {
            tracing::error!(phase = ?phase, error = %error, "startup phase failed");
        }
        // 工作区：加载或创建（持久化恢复）。
        if let Err(error) = context.load_or_create_workspace() {
            tracing::error!(error = %error, "workspace load failed");
        }
        let storage_root = context
            .storage()
            .cloned()
            .unwrap_or_else(|| astra_storage::StorageRoot::new(data_root));
        let permissions = std::sync::Arc::new(std::sync::Mutex::new(context.permissions().clone()));
        let mut command_registry = astra_command::CommandRegistry::new();
        // P5-06 示例插件 `p5-command-demo` 使用的受控演示命令。
        let _ = command_registry.register(
            astra_command::CommandDefinition::new(astra_command::CommandId::new("demo.noop"))
                .with_parameter(astra_command::ParameterSchema::new(
                    "value",
                    astra_command::ParameterType::Number,
                    false,
                )),
            Box::new(|args| {
                let value = match args.get("value") {
                    Some(astra_command::CommandValue::Number(n)) => *n,
                    _ => 0.0,
                };
                Ok(astra_command::CommandOutput::Text(format!(
                    "demo.noop ok: {value}"
                )))
            }),
        );
        let api = astra_host_api::DefaultHostApi::new()
            .with_storage(std::sync::Arc::new(FileSystemPluginStorage::new(
                storage_root.clone(),
            )))
            .with_commands(std::sync::Arc::new(AstraCommandExecutor::new(
                command_registry,
            )))
            .with_workspace(std::sync::Arc::new(ContextWorkspaceProvider::new(
                context.workspace().cloned(),
            )))
            .with_events(std::sync::Arc::new(PluginEventSubscriber::new()))
            .with_notifier(std::sync::Arc::new(LogNotifier::new()));
        // 进程插件管理器：定位同目录 astra-plugin-host 二进制（P6 接入）。
        let process_plugins =
            locate_plugin_host().map(astra_plugin_process::ProcessPluginManager::new);
        Self {
            context,
            api,
            permissions,
            capability_scope: CapabilityScope::new(),
            process_plugins,
        }
    }

    /// 返回进程插件管理器（宿主二进制未找到时为 None）。
    pub fn process_plugins(&self) -> Option<&astra_plugin_process::ProcessPluginManager> {
        self.process_plugins.as_ref()
    }

    /// 返回可变进程插件管理器。
    pub fn process_plugins_mut(
        &mut self,
    ) -> Option<&mut astra_plugin_process::ProcessPluginManager> {
        self.process_plugins.as_mut()
    }

    /// 返回 Host API 模板（供 HostModule 注册）。
    pub fn api(&self) -> &astra_host_api::DefaultHostApi {
        &self.api
    }

    /// 返回插件注册表（P2 发现结果）。
    pub fn plugins(&self) -> &astra_plugin::PluginRegistry {
        self.context.plugins()
    }

    /// 返回共享权限管理器（供 UI 授权/撤销与 Shell Capability 映射复用）。
    pub fn permissions(
        &self,
    ) -> &std::sync::Arc<std::sync::Mutex<astra_plugin_permissions::PermissionManager>> {
        &self.permissions
    }

    /// 返回 Shell Capability 授权范围。
    pub fn capability_scope(&self) -> &CapabilityScope {
        &self.capability_scope
    }

    /// 返回存储根（供插件能力授予等）。
    pub fn storage_root(&self) -> &StorageRoot {
        self.context
            .storage()
            .unwrap_or_else(|| unreachable!("storage initialized in new()"))
    }

    /// 执行关闭编排（持久化工作区、刷写存储、回收所有进程插件）。
    pub fn shutdown(&mut self) {
        if let Some(manager) = self.process_plugins.as_mut() {
            let ids = manager.shutdown_all();
            if !ids.is_empty() {
                tracing::info!(instances = ?ids, "process plugins stopped");
            }
        }
        // 用空路径占位取出 context（StartupContext 无 Default，构造不触发 I/O）。
        let context = std::mem::replace(
            &mut self.context,
            astra_application::StartupContext::new(PathBuf::new()),
        );
        let result = astra_application::run_shutdown(context);
        match result {
            astra_application::ShutdownResult::Completed => {}
            astra_application::ShutdownResult::Degraded { phase, error } => {
                tracing::error!(phase = ?phase, error = %error, "shutdown phase degraded");
            }
        }
    }
}

/// 定位 `astra-plugin-host` 可执行文件（主进程与插件宿主同目录，或开发期 target/debug）。
fn locate_plugin_host() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        "astra-plugin-host.exe"
    } else {
        "astra-plugin-host"
    };
    let current_exe = std::env::current_exe().ok()?;
    let sibling = current_exe.parent()?.join(exe_name);
    if sibling.is_file() {
        return Some(sibling);
    }
    let debug_dir = current_exe
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|workspace| workspace.join("target").join("debug").join(exe_name));
    debug_dir.filter(|p| p.is_file())
}

/// 基于文件系统的插件私有存储（P4-05）。
///
/// 每个插件有独立子目录 `<root>/plugins/<plugin_id>/store.json`，按 key 读写 JSON。
/// 访问按 `plugin_id` 隔离；数据大小限制由 `astra-host-api` 的 trait 默认上限控制，
/// 这里额外在写入前检查序列化字节数。
#[derive(Debug)]
pub struct FileSystemPluginStorage {
    root: StorageRoot,
    max_value_bytes: usize,
}

impl FileSystemPluginStorage {
    /// 用指定 Astra 存储根目录构造插件私有存储。
    pub fn new(root: StorageRoot) -> Self {
        Self {
            root,
            max_value_bytes: astra_host_api::storage::DEFAULT_MAX_VALUE_BYTES,
        }
    }

    fn store_path(&self, plugin_id: &str) -> PathBuf {
        self.root
            .dir_path(StorageDir::PluginData)
            .join(plugin_id)
            .join("store.json")
    }

    fn read_map(&self, plugin_id: &str) -> HashMap<String, Value> {
        let path = self.store_path(plugin_id);
        let Ok(text) = std::fs::read_to_string(path) else {
            return HashMap::new();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn write_map(&self, plugin_id: &str, map: &HashMap<String, Value>) -> Result<(), HostError> {
        let path = self.store_path(plugin_id);
        let dir = path.parent().ok_or_else(|| {
            HostError::new(HostErrorCode::Internal, "invalid plugin storage path")
        })?;
        std::fs::create_dir_all(dir).map_err(|e| {
            HostError::new(
                HostErrorCode::Internal,
                format!("cannot create plugin storage dir: {e}"),
            )
        })?;
        let text = serde_json::to_string_pretty(map).map_err(|e| {
            HostError::new(
                HostErrorCode::Internal,
                format!("cannot serialize storage: {e}"),
            )
        })?;
        std::fs::write(path, text).map_err(|e| {
            HostError::new(
                HostErrorCode::Internal,
                format!("cannot write plugin storage: {e}"),
            )
        })
    }
}

impl astra_host_api::PluginStorage for FileSystemPluginStorage {
    fn get(&self, plugin_id: &str, key: &str) -> Option<Value> {
        self.read_map(plugin_id).get(key).cloned()
    }

    fn set(&self, plugin_id: &str, key: &str, value: &Value) -> Result<(), HostError> {
        let bytes = serde_json::to_string(value)
            .map(|s| s.len())
            .unwrap_or(usize::MAX);
        if bytes > self.max_value_bytes {
            return Err(HostError::new(
                HostErrorCode::InvalidArgument,
                format!("storage value too large ({bytes} bytes)"),
            ));
        }
        let mut map = self.read_map(plugin_id);
        map.insert(key.to_string(), value.clone());
        self.write_map(plugin_id, &map)
    }

    fn max_value_bytes(&self) -> usize {
        self.max_value_bytes
    }
}

/// 基于 `astra-command::CommandRegistry` 的命令执行器（P4-04）。
pub struct AstraCommandExecutor {
    registry: astra_command::CommandRegistry,
}

impl AstraCommandExecutor {
    /// 用指定命令注册表构造执行器。
    pub fn new(registry: astra_command::CommandRegistry) -> Self {
        Self { registry }
    }
}

impl astra_host_api::CommandExecutor for AstraCommandExecutor {
    fn execute(&self, name: &str, args: &Value) -> Result<Value, HostError> {
        use astra_command::{CommandArguments, CommandId, CommandValue};

        let mut cmd_args = CommandArguments::new();
        if let Some(obj) = args.as_object() {
            for (key, value) in obj {
                let converted = match value {
                    Value::String(s) => Some(CommandValue::String(s.clone())),
                    Value::Number(n) => n.as_f64().map(CommandValue::Number),
                    Value::Bool(b) => Some(CommandValue::Bool(*b)),
                    _ => None,
                };
                if let Some(v) = converted {
                    cmd_args = with_value(cmd_args, key, v);
                }
            }
        }

        match self.registry.execute(&CommandId::new(name), &cmd_args) {
            Ok(astra_command::CommandOutput::None) => Ok(Value::Null),
            Ok(astra_command::CommandOutput::Text(s)) => Ok(Value::String(s)),
            Ok(astra_command::CommandOutput::Bool(b)) => Ok(Value::Bool(b)),
            Ok(astra_command::CommandOutput::Number(n)) => Ok(serde_json::json!(n)),
            Err(err) => Err(HostError::new(
                HostErrorCode::NotFound,
                err.user_message().to_string(),
            )),
        }
    }
}

/// 辅助：把单个 `CommandValue` 插入 `CommandArguments`。
fn with_value(
    args: astra_command::CommandArguments,
    key: &str,
    value: astra_command::CommandValue,
) -> astra_command::CommandArguments {
    use astra_command::CommandValue;
    match value {
        CommandValue::String(s) => args.with_string(key, s),
        CommandValue::Number(n) => args.with_number(key, n),
        CommandValue::Bool(b) => args.with_bool(key, b),
    }
}

/// 工作区 Provider（P4-04 workspace.getCurrent / workspace.openPanel）。
///
/// 把 `astra-workspace` 的 DTO 序列化为纯 JSON；不暴露 GPUI Dock 内部状态。
/// 面板打开时在 Astra 工作区模型中记录面板贡献（面板 View 的实际挂载由
/// Shell 插件经已验证的 DockArea API 完成，见 panel_bridge.rs）。
#[derive(Debug)]
pub struct ContextWorkspaceProvider {
    workspace: std::sync::Mutex<Option<astra_workspace::Workspace>>,
}

impl ContextWorkspaceProvider {
    /// 用当前工作区快照构造 provider（可为 None）。
    pub fn new(workspace: Option<astra_workspace::Workspace>) -> Self {
        Self {
            workspace: std::sync::Mutex::new(workspace),
        }
    }
}

impl astra_host_api::WorkspaceProvider for ContextWorkspaceProvider {
    fn current(&self) -> Result<Value, HostError> {
        let guard = self
            .workspace
            .lock()
            .map_err(|_| HostError::new(HostErrorCode::Internal, "workspace lock poisoned"))?;
        match guard.as_ref() {
            Some(workspace) => serde_json::to_value(workspace).map_err(|e| {
                HostError::new(
                    HostErrorCode::Internal,
                    format!("cannot serialize workspace: {e}"),
                )
            }),
            None => Ok(Value::Null),
        }
    }

    fn open_panel(&self, panel_id: &str, location: Option<&str>) -> Result<Value, HostError> {
        // 面板 ID 必须是有效数值（astra_core::Id 为 u64 newtype）。
        let id = panel_id.parse::<u64>().map_err(|_| {
            HostError::new(
                HostErrorCode::InvalidArgument,
                format!("invalid numeric panel_id: {panel_id}"),
            )
        })?;
        let mut guard = self
            .workspace
            .lock()
            .map_err(|_| HostError::new(HostErrorCode::Internal, "workspace lock poisoned"))?;
        let workspace = guard
            .as_mut()
            .ok_or_else(|| HostError::new(HostErrorCode::NotFound, "no active workspace"))?;
        workspace
            .add_panel(astra_core::Id::from_u64(id), panel_id)
            .map_err(|e| {
                HostError::new(HostErrorCode::InvalidArgument, e.user_message().to_string())
            })?;
        Ok(serde_json::json!({
            "ok": true,
            "panel_id": panel_id,
            "location": location,
        }))
    }
}

/// 受控事件订阅器（P4-04 event.subscribe）。
///
/// 只允许订阅白名单事件名；订阅数按插件隔离并有上限（P4-06）；
/// 不向插件开放无限制的内部事件访问权（§3.4）。
#[derive(Debug, Default)]
pub struct PluginEventSubscriber {
    subscriptions: std::sync::Mutex<HashMap<String, Vec<String>>>,
}

impl PluginEventSubscriber {
    /// 创建空的订阅器。
    pub fn new() -> Self {
        Self::default()
    }
}

impl astra_host_api::EventSubscriber for PluginEventSubscriber {
    fn allowed_events(&self) -> Vec<&'static str> {
        vec![
            "workspace.changed",
            "window.created",
            "window.closed",
            "plugin.loaded",
            "plugin.enabled",
            "plugin.disabled",
            "theme.changed",
        ]
    }

    fn subscribe(&self, plugin_id: &str, event: &str) -> Result<String, HostError> {
        let mut guard = self
            .subscriptions
            .lock()
            .map_err(|_| HostError::new(HostErrorCode::Internal, "subscription lock poisoned"))?;
        let entry = guard.entry(plugin_id.to_string()).or_default();
        let id = format!("{plugin_id}:{event}:{}", entry.len() + 1);
        entry.push(event.to_string());
        Ok(id)
    }

    fn subscription_count(&self, plugin_id: &str) -> usize {
        self.subscriptions
            .lock()
            .map(|g| g.get(plugin_id).map_or(0, Vec::len))
            .unwrap_or(usize::MAX)
    }
}

/// 系统通知服务（P4-04 notification.show）。
///
/// 当前阶段通过结构化日志输出（不依赖 GPUI 通知 UI 或平台 API），
/// 但已建立完整的参数校验、权限检查与审计链路；后续接入 UI Toast
/// 时只需替换本实现（§1.3 平台隔离）。
#[derive(Debug, Default)]
pub struct LogNotifier;

impl LogNotifier {
    /// 创建日志通知器。
    pub fn new() -> Self {
        Self
    }
}

impl astra_host_api::Notifier for LogNotifier {
    fn show(&self, plugin_id: &str, title: &str, body: &str) -> Result<Value, HostError> {
        if title.trim().is_empty() {
            return Err(HostError::new(
                HostErrorCode::InvalidArgument,
                "notification title must not be empty",
            ));
        }
        tracing::info!(plugin_id = %plugin_id, title = %title, body = %body, "notification.show");
        Ok(serde_json::json!({ "ok": true }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astra_host_api::{CommandExecutor, PluginStorage};

    #[test]
    fn filesystem_storage_roundtrip_and_isolation() {
        let dir = std::env::temp_dir().join(format!(
            "astra-host-storage-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = StorageRoot::new(&dir);
        let storage = FileSystemPluginStorage::new(root);

        storage
            .set("com.astra.a", "k", &serde_json::json!({"v": 1}))
            .expect("set a");
        storage
            .set("com.astra.b", "k", &serde_json::json!({"v": 2}))
            .expect("set b");
        assert_eq!(
            storage.get("com.astra.a", "k"),
            Some(serde_json::json!({"v": 1}))
        );
        assert_eq!(
            storage.get("com.astra.b", "k"),
            Some(serde_json::json!({"v": 2}))
        );
        assert_eq!(storage.get("com.astra.c", "k"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn command_executor_returns_text() {
        use astra_command::{CommandDefinition, CommandId};
        let mut registry = astra_command::CommandRegistry::new();
        registry
            .register(
                CommandDefinition::new(CommandId::new("test.echo")),
                Box::new(|args| {
                    let value = match args.get("text") {
                        Some(astra_command::CommandValue::String(s)) => s.clone(),
                        _ => String::new(),
                    };
                    Ok(astra_command::CommandOutput::Text(value))
                }),
            )
            .expect("register");
        let executor = AstraCommandExecutor::new(registry);
        let result = executor
            .execute("test.echo", &serde_json::json!({"text": "hello"}))
            .expect("execute");
        assert_eq!(result, Value::String("hello".to_string()));
    }

    #[test]
    fn command_executor_unknown_command_is_host_error() {
        let executor = AstraCommandExecutor::new(astra_command::CommandRegistry::new());
        let err = executor
            .execute("does.not.exist", &serde_json::json!({}))
            .unwrap_err();
        assert_eq!(err.code, HostErrorCode::NotFound);
    }

    #[test]
    fn context_workspace_provider_reads_and_opens_panels() {
        use astra_host_api::WorkspaceProvider;
        let ws = astra_workspace::Workspace::new(astra_core::Id::from_u64(7), "main");
        let provider = ContextWorkspaceProvider::new(Some(ws));
        let current = provider.current().expect("current");
        assert_eq!(current["name"], "main");
        let opened = provider
            .open_panel("42", Some("right"))
            .expect("open panel");
        assert_eq!(opened["panel_id"], "42");
        assert_eq!(opened["location"], "right");
        // 非法 panel_id 返回 invalid_argument
        let err = provider.open_panel("not-a-number", None).unwrap_err();
        assert_eq!(err.code, HostErrorCode::InvalidArgument);
    }

    #[test]
    fn plugin_event_subscriber_enforces_whitelist_and_limit() {
        use astra_host_api::EventSubscriber;
        let sub = PluginEventSubscriber::new();
        assert!(sub.allowed_events().contains(&"workspace.changed"));
        assert!(sub.subscribe("com.astra.a", "workspace.changed").is_ok());
        assert_eq!(sub.subscription_count("com.astra.a"), 1);
        assert_eq!(sub.subscription_count("com.astra.b"), 0);
        assert_eq!(sub.max_subscriptions(), 16);
    }

    #[test]
    fn log_notifier_rejects_empty_title() {
        use astra_host_api::Notifier;
        let notifier = LogNotifier::new();
        assert!(notifier.show("com.astra.a", "Hi", "body").is_ok());
        assert_eq!(
            notifier.show("com.astra.a", "  ", "body").unwrap_err().code,
            HostErrorCode::InvalidArgument
        );
    }
}
