#![allow(missing_docs)]

//! Astra Host API 桥接层（P4）。
//!
//! 纯 Rust，不依赖 GPUI / GPUI Shell / 平台 API，可独立单元测试。
//! 负责定义 Host API 契约与默认实现：
//!   - 请求/响应 Schema（纯 JSON 数据，经 `HostValue` 传递）
//!   - 错误码规范（不暴露 Rust 内部对象、不暴露 GPUI 类型）
//!   - 权限强制入口：所有 Host API 在执行前必须通过 [`PermissionManager::check_with_audit`]
//!     授权；不允许通过 HostModule 绕过授权（实施规划.md §11.2、§11.4）。
//!
//! 由 `adapters/ui-gpui` 在注册 `astra` HostModule 时消费：将 JS 调用
//! 路由到本 crate 的 `HostApi::dispatch`，并在执行前调用权限检查。

pub mod services;
pub mod storage;
pub mod version;

pub use services::{
    CallLimiter, CommandExecutor, DEFAULT_MAX_CALLS_PER_WINDOW, EventSubscriber, Notifier,
    WorkspaceProvider, optional_value, require_string,
};
pub use storage::{PluginStorage, SharedPluginStorage, SharedStorageRef};
pub use version::{ApiVersion, Compatibility, check_api_compatibility};

use astra_plugin_permissions::PermissionManager;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// Astra Host API 版本（P4-07：API 兼容性；插件在 Manifest 中声明兼容范围）。
pub const ASTRA_API_VERSION: &str = "0.1.0-p4";

/// Host API 错误码（不暴露 Rust 内部对象或堆栈）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostErrorCode {
    /// 参数缺失或类型不符（由参数解析层产生）。
    InvalidArgument,
    /// 插件未声明或未批准对应权限（由权限检查层产生）。
    Unauthorized,
    /// 目标资源（插件/命令/存储键）不存在。
    NotFound,
    /// 宿主内部错误（用户可见信息仅为安全提示，不含诊断细节）。
    Internal,
    /// 调用超时（P4-06 预留，当前未主动超时）。
    Timeout,
}

impl std::fmt::Display for HostErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidArgument => f.write_str("invalid_argument"),
            Self::Unauthorized => f.write_str("unauthorized"),
            Self::NotFound => f.write_str("not_found"),
            Self::Internal => f.write_str("internal"),
            Self::Timeout => f.write_str("timeout"),
        }
    }
}

/// Host API 错误：结构化、可序列化，返回给 JS 端。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostError {
    pub code: HostErrorCode,
    /// 用户可见信息（可安全展示给终端用户，不含内部诊断）。
    pub message: String,
    /// 可选上下文（如插件 ID、API 名、参数位置）。
    pub context: Option<HashMap<String, String>>,
}

impl HostError {
    pub fn new(code: HostErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            context: None,
        }
    }

    pub fn with_context(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.context
            .get_or_insert_with(HashMap::new)
            .insert(key.into(), value.into());
        self
    }
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for HostError {}

/// 从 JS 传入的 Host API 请求（纯 JSON，由 HostModule 参数层反序列化得到）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostRequest {
    /// API 名，如 `astra.plugin.getInfo`（不含 `astra.` 前缀，由路由层剥离）。
    pub api: String,
    /// 调用插件的声明 ID（如 `com.astra.foo`），由 Shell Runtime / 路由层注入。
    pub plugin_id: String,
    /// 请求参数（纯 JSON 对象）。
    pub args: Value,
}

/// 返回给 JS 端的响应（纯 JSON 数据）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostResponse {
    pub ok: bool,
    /// 成功时的业务数据（纯 JSON，可为 null）。
    pub result: Option<Value>,
    /// 失败时的错误信息。
    pub error: Option<HostError>,
}

impl HostResponse {
    pub fn ok(result: Value) -> Self {
        Self {
            ok: true,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(error: HostError) -> Self {
        Self {
            ok: false,
            result: None,
            error: Some(error),
        }
    }
}

/// 权限决策（与 `astra-plugin-permissions::PolicyDecision` 对齐，此处复用其枚举）。
///
/// 通过 `astra_plugin_permissions::PolicyDecision`（已由该 crate `pub use` 重导出）
/// 对外可见；此处仅做私有导入，避免直接路径访问私有模块 `policy`。
use astra_plugin_permissions::PolicyDecision;

/// Host API 能力声明：每个 API 所需的 Astra 权限能力名（与 Manifest `permissions` 对齐）。
/// `None` 表示公开 API，无需权限（如 `astra.getVersion`）。
pub trait HostApi: Send + Sync {
    /// 返回当前 Host API 版本字符串。
    fn api_version(&self) -> &str {
        ASTRA_API_VERSION
    }

    /// 分发一个请求：先进行权限检查（由实现者调用 [`Self::check_permission`]），
    /// 通过后执行业务并返回纯 JSON 响应。实现者不应返回 `HostError` 之外的 panic。
    fn dispatch(&self, request: HostRequest, permissions: &mut PermissionManager) -> HostResponse;

    /// 检查指定插件对指定能力是否当前生效；失败时写入审计（CheckFailed）。
    fn check_permission(
        &self,
        permissions: &mut PermissionManager,
        plugin_id: &str,
        capability: &str,
    ) -> astra_plugin_permissions::PolicyDecision {
        permissions.check_with_audit(plugin_id, capability)
    }
}

/// 默认 Host API 实现：首批 API（P4-04）。
///
/// - `getVersion`：公开，无需权限。
/// - `plugin.getInfo`：需要 `plugin.info`（元数据可由 Adapter 注入）。
/// - `command.execute`：需要 `command.execute`（命令执行器由 Adapter 注入）。
/// - `storage.get` / `storage.set`：需要 `storage.plugin`（存储由 Adapter 注入）。
/// - `workspace.getCurrent`（`workspace.read`）与 `workspace.openPanel`（`workspace.write`）：
///   需要 Adapter 注入 `WorkspaceProvider`。
/// - `event.subscribe`（`event.subscribe`）：需要 `EventSubscriber`。
/// - `notification.show`（`notification.show`）：需要 `Notifier`。
///
/// 持有可注入服务；未注入时对应 API 返回 `not_found`。调用频率限制由
/// [`services::CallLimiter`] 强制（P4-06）。
#[derive(Clone)]
pub struct DefaultHostApi {
    storage: Option<crate::storage::SharedStorageRef>,
    commands: Option<std::sync::Arc<dyn crate::services::CommandExecutor>>,
    workspace: Option<std::sync::Arc<dyn crate::services::WorkspaceProvider>>,
    events: Option<std::sync::Arc<dyn crate::services::EventSubscriber>>,
    notifier: Option<std::sync::Arc<dyn crate::services::Notifier>>,
    limiter: std::sync::Arc<crate::services::CallLimiter>,
}

impl Default for DefaultHostApi {
    fn default() -> Self {
        Self::new()
    }
}

impl DefaultHostApi {
    pub fn new() -> Self {
        Self {
            storage: None,
            commands: None,
            workspace: None,
            events: None,
            notifier: None,
            limiter: std::sync::Arc::new(crate::services::CallLimiter::new()),
        }
    }

    /// 注入插件私有存储（P4-05）。
    pub fn with_storage(mut self, storage: crate::storage::SharedStorageRef) -> Self {
        self.storage = Some(storage);
        self
    }

    /// 注入命令执行器（P4-04）。
    pub fn with_commands(
        mut self,
        commands: std::sync::Arc<dyn crate::services::CommandExecutor>,
    ) -> Self {
        self.commands = Some(commands);
        self
    }

    /// 注入工作区提供者（P4-04 workspace.*）。
    pub fn with_workspace(
        mut self,
        workspace: std::sync::Arc<dyn crate::services::WorkspaceProvider>,
    ) -> Self {
        self.workspace = Some(workspace);
        self
    }

    /// 注入受控事件订阅器（P4-04 event.subscribe）。
    pub fn with_events(
        mut self,
        events: std::sync::Arc<dyn crate::services::EventSubscriber>,
    ) -> Self {
        self.events = Some(events);
        self
    }

    /// 注入通知服务（P4-04 notification.show）。
    pub fn with_notifier(
        mut self,
        notifier: std::sync::Arc<dyn crate::services::Notifier>,
    ) -> Self {
        self.notifier = Some(notifier);
        self
    }
}

impl HostApi for DefaultHostApi {
    fn dispatch(&self, request: HostRequest, permissions: &mut PermissionManager) -> HostResponse {
        let api = request.api.as_str();

        // P4-06 资源控制：调用频率限制（在权限检查之前，防止未授权调用洪泛）。
        if let Err(err) = self.limiter.check_and_record(&request.plugin_id, api) {
            return HostResponse::err(err);
        }

        // 权限强制入口（P4-01/P4-03）：所有非公开 API 在执行前必须授权。
        let required = required_capability(api);
        if let Some(capability) = required {
            let decision = self.check_permission(permissions, &request.plugin_id, capability);
            if !matches!(decision, PolicyDecision::Allowed) {
                return HostResponse::err(
                    HostError::new(
                        HostErrorCode::Unauthorized,
                        format!("permission required: {capability}"),
                    )
                    .with_context("api", api)
                    .with_context("plugin_id", request.plugin_id.clone()),
                );
            }
        }

        match api {
            "getVersion" => HostResponse::ok(serde_json::json!({ "version": self.api_version() })),
            "plugin.getInfo" => self.handle_plugin_get_info(&request.plugin_id),
            "command.execute" => self.handle_command_execute(&request.args),
            "storage.get" => self.handle_storage_get(&request.plugin_id, &request.args),
            "storage.set" => self.handle_storage_set(&request.plugin_id, &request.args),
            "workspace.getCurrent" => self.handle_workspace_get_current(),
            "workspace.openPanel" => self.handle_workspace_open_panel(&request.args),
            "event.subscribe" => self.handle_event_subscribe(&request.plugin_id, &request.args),
            "notification.show" => self.handle_notification_show(&request.plugin_id, &request.args),
            _ => HostResponse::err(HostError::new(
                HostErrorCode::NotFound,
                format!("unknown Host API: {api}"),
            )),
        }
    }
}

impl DefaultHostApi {
    fn handle_plugin_get_info(&self, plugin_id: &str) -> HostResponse {
        HostResponse::ok(serde_json::json!({
            "plugin_id": plugin_id,
            "version": null,
            "state": "unknown",
            "note": "metadata populated by ui-gpui Adapter from PluginRegistry"
        }))
    }

    fn handle_command_execute(&self, args: &Value) -> HostResponse {
        let Some(executor) = self.commands.as_ref() else {
            return HostResponse::err(HostError::new(
                HostErrorCode::NotFound,
                "command.execute: no command executor wired yet",
            ));
        };
        // P4-06 参数校验：name 必填且为字符串；args 可选对象。
        let name = match crate::services::require_string(args, "name") {
            Ok(n) => n,
            Err(e) => return HostResponse::err(e),
        };
        let cmd_args = crate::services::optional_value(args, "args");
        match executor.execute(&name, &cmd_args) {
            Ok(result) => HostResponse::ok(result),
            Err(err) => HostResponse::err(err),
        }
    }

    fn handle_storage_get(&self, plugin_id: &str, args: &Value) -> HostResponse {
        let Some(storage) = self.storage.as_ref() else {
            return HostResponse::err(HostError::new(
                HostErrorCode::NotFound,
                "storage.get: no storage wired yet",
            ));
        };
        let key = match crate::services::require_string(args, "key") {
            Ok(k) => k,
            Err(e) => return HostResponse::err(e),
        };
        match storage.get(plugin_id, &key) {
            Some(value) => HostResponse::ok(serde_json::json!({ "ok": true, "value": value })),
            None => HostResponse::err(HostError::new(
                HostErrorCode::NotFound,
                format!("storage key not found: {key}"),
            )),
        }
    }

    fn handle_storage_set(&self, plugin_id: &str, args: &Value) -> HostResponse {
        let Some(storage) = self.storage.as_ref() else {
            return HostResponse::err(HostError::new(
                HostErrorCode::NotFound,
                "storage.set: no storage wired yet",
            ));
        };
        let key = match crate::services::require_string(args, "key") {
            Ok(k) => k,
            Err(e) => return HostResponse::err(e),
        };
        let value = crate::services::optional_value(args, "value");
        match storage.set(plugin_id, &key, &value) {
            Ok(()) => HostResponse::ok(serde_json::json!({ "ok": true })),
            Err(err) => HostResponse::err(err),
        }
    }

    fn handle_workspace_get_current(&self) -> HostResponse {
        let Some(workspace) = self.workspace.as_ref() else {
            return HostResponse::err(HostError::new(
                HostErrorCode::NotFound,
                "workspace.getCurrent: no workspace provider wired yet",
            ));
        };
        match workspace.current() {
            Ok(value) => HostResponse::ok(value),
            Err(err) => HostResponse::err(err),
        }
    }

    fn handle_workspace_open_panel(&self, args: &Value) -> HostResponse {
        let Some(workspace) = self.workspace.as_ref() else {
            return HostResponse::err(HostError::new(
                HostErrorCode::NotFound,
                "workspace.openPanel: no workspace provider wired yet",
            ));
        };
        let panel_id = match crate::services::require_string(args, "panel_id") {
            Ok(id) => id,
            Err(e) => return HostResponse::err(e),
        };
        let location = args.get("location").and_then(Value::as_str);
        match workspace.open_panel(&panel_id, location) {
            Ok(value) => HostResponse::ok(value),
            Err(err) => HostResponse::err(err),
        }
    }

    fn handle_event_subscribe(&self, plugin_id: &str, args: &Value) -> HostResponse {
        let Some(events) = self.events.as_ref() else {
            return HostResponse::err(HostError::new(
                HostErrorCode::NotFound,
                "event.subscribe: no event subscriber wired yet",
            ));
        };
        let event = match crate::services::require_string(args, "event") {
            Ok(e) => e,
            Err(e) => return HostResponse::err(e),
        };
        // 白名单校验：不允许订阅未公开的内部事件。
        if !events.allowed_events().contains(&event.as_str()) {
            return HostResponse::err(HostError::new(
                HostErrorCode::InvalidArgument,
                format!("event not subscribable: {event}"),
            ));
        }
        // 订阅数量上限（P4-06 事件订阅数量限制）。
        if events.subscription_count(plugin_id) >= events.max_subscriptions() {
            return HostResponse::err(HostError::new(
                HostErrorCode::InvalidArgument,
                format!("subscription limit reached for plugin: {plugin_id}"),
            ));
        }
        match events.subscribe(plugin_id, &event) {
            Ok(id) => HostResponse::ok(serde_json::json!({ "ok": true, "subscription_id": id })),
            Err(err) => HostResponse::err(err),
        }
    }

    fn handle_notification_show(&self, plugin_id: &str, args: &Value) -> HostResponse {
        let Some(notifier) = self.notifier.as_ref() else {
            return HostResponse::err(HostError::new(
                HostErrorCode::NotFound,
                "notification.show: no notifier wired yet",
            ));
        };
        let title = match crate::services::require_string(args, "title") {
            Ok(t) => t,
            Err(e) => return HostResponse::err(e),
        };
        let body = args.get("body").and_then(Value::as_str).unwrap_or("");
        match notifier.show(plugin_id, &title, body) {
            Ok(value) => HostResponse::ok(value),
            Err(err) => HostResponse::err(err),
        }
    }
}

/// 返回各 API 所需的 Astra 权限能力名；`None` 表示公开 API。
fn required_capability(api: &str) -> Option<&'static str> {
    match api {
        "getVersion" => None,
        "plugin.getInfo" => Some("plugin.info"),
        "command.execute" => Some("command.execute"),
        "storage.get" => Some("storage.plugin"),
        "storage.set" => Some("storage.plugin"),
        "workspace.getCurrent" => Some("workspace.read"),
        "workspace.openPanel" => Some("workspace.write"),
        "event.subscribe" => Some("event.subscribe"),
        "notification.show" => Some("notification.show"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astra_plugin_permissions::GrantDecision;

    fn perm_mgr_with(
        plugin_id: &str,
        capability: &str,
        decision: GrantDecision,
    ) -> PermissionManager {
        let mut m = PermissionManager::new();
        m.request_permission(plugin_id, capability, None::<String>);
        match decision {
            GrantDecision::Approved => m.approve(plugin_id, capability, None::<String>),
            GrantDecision::Denied => m.deny(plugin_id, capability, None::<String>),
            _ => {}
        }
        m
    }

    #[test]
    fn get_version_is_public() {
        let api = DefaultHostApi::new();
        let mut m = PermissionManager::new();
        let req = HostRequest {
            api: "getVersion".to_string(),
            plugin_id: "com.astra.foo".to_string(),
            args: serde_json::json!({}),
        };
        let resp = api.dispatch(req, &mut m);
        assert!(resp.ok);
        assert_eq!(resp.result.unwrap()["version"], ASTRA_API_VERSION);
    }

    #[test]
    fn plugin_get_info_requires_permission() {
        let api = DefaultHostApi::new();
        let req = HostRequest {
            api: "plugin.getInfo".to_string(),
            plugin_id: "com.astra.foo".to_string(),
            args: serde_json::json!({}),
        };

        // 未授权：拒绝。
        let mut m = PermissionManager::new();
        let resp = api.dispatch(req.clone(), &mut m);
        assert!(!resp.ok);
        assert!(matches!(
            resp.error.unwrap().code,
            HostErrorCode::Unauthorized
        ));

        // 已授权：返回占位元数据。
        let mut m = perm_mgr_with("com.astra.foo", "plugin.info", GrantDecision::Approved);
        let resp = api.dispatch(req, &mut m);
        assert!(resp.ok);
        assert_eq!(resp.result.unwrap()["plugin_id"], "com.astra.foo");
    }

    #[test]
    fn unknown_api_returns_not_found() {
        let api = DefaultHostApi::new();
        let mut m = PermissionManager::new();
        let req = HostRequest {
            api: "astra.nonexistent".to_string(),
            plugin_id: "com.astra.foo".to_string(),
            args: serde_json::json!({}),
        };
        let resp = api.dispatch(req, &mut m);
        assert!(!resp.ok);
        assert!(matches!(resp.error.unwrap().code, HostErrorCode::NotFound));
    }

    #[test]
    fn error_response_is_serializable() {
        let err = HostError::new(HostErrorCode::Unauthorized, "need permission")
            .with_context("api", "storage.set");
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("Unauthorized"));
        assert!(json.contains("storage.set"));
    }

    #[test]
    fn host_error_display_excludes_internal() {
        let err = HostError::new(HostErrorCode::Internal, "safe user message");
        let shown = err.to_string();
        assert!(shown.contains("safe user message"));
        assert!(!shown.contains("stack"));
    }

    struct MockWorkspace;
    impl crate::services::WorkspaceProvider for MockWorkspace {
        fn current(&self) -> Result<Value, HostError> {
            Ok(serde_json::json!({ "id": 1, "name": "default", "panels": [] }))
        }
        fn open_panel(&self, panel_id: &str, location: Option<&str>) -> Result<Value, HostError> {
            Ok(serde_json::json!({ "ok": true, "panel_id": panel_id, "location": location }))
        }
    }

    struct MockEvents;
    impl crate::services::EventSubscriber for MockEvents {
        fn allowed_events(&self) -> Vec<&'static str> {
            vec!["workspace.changed"]
        }
        fn subscribe(&self, plugin_id: &str, event: &str) -> Result<String, HostError> {
            Ok(format!("{plugin_id}:{event}:1"))
        }
        fn subscription_count(&self, _plugin_id: &str) -> usize {
            0
        }
    }

    struct MockNotifier;
    impl crate::services::Notifier for MockNotifier {
        fn show(&self, _plugin_id: &str, title: &str, body: &str) -> Result<Value, HostError> {
            Ok(serde_json::json!({ "ok": true, "title": title, "body": body }))
        }
    }

    fn fully_wired_api() -> DefaultHostApi {
        DefaultHostApi::new()
            .with_workspace(std::sync::Arc::new(MockWorkspace))
            .with_events(std::sync::Arc::new(MockEvents))
            .with_notifier(std::sync::Arc::new(MockNotifier))
    }

    #[test]
    fn workspace_get_current_requires_read_permission_and_returns_data() {
        let api = fully_wired_api();
        let req = HostRequest {
            api: "workspace.getCurrent".to_string(),
            plugin_id: "com.astra.foo".to_string(),
            args: serde_json::json!({}),
        };
        let mut denied = PermissionManager::new();
        let resp = api.dispatch(req.clone(), &mut denied);
        assert_eq!(resp.error.unwrap().code, HostErrorCode::Unauthorized);

        let mut allowed = perm_mgr_with("com.astra.foo", "workspace.read", GrantDecision::Approved);
        let resp = api.dispatch(req, &mut allowed);
        assert!(resp.ok);
        assert_eq!(resp.result.unwrap()["name"], "default");
    }

    #[test]
    fn workspace_open_panel_requires_write_permission_and_validates_args() {
        let api = fully_wired_api();
        let req = HostRequest {
            api: "workspace.openPanel".to_string(),
            plugin_id: "com.astra.foo".to_string(),
            args: serde_json::json!({ "panel_id": "42", "location": "right" }),
        };
        let mut denied = PermissionManager::new();
        assert_eq!(
            api.dispatch(req.clone(), &mut denied).error.unwrap().code,
            HostErrorCode::Unauthorized
        );
        let mut allowed =
            perm_mgr_with("com.astra.foo", "workspace.write", GrantDecision::Approved);
        let resp = api.dispatch(req, &mut allowed);
        assert!(resp.ok);
        assert_eq!(resp.result.unwrap()["panel_id"], "42");

        let bad = HostRequest {
            api: "workspace.openPanel".to_string(),
            plugin_id: "com.astra.foo".to_string(),
            args: serde_json::json!({}),
        };
        assert_eq!(
            api.dispatch(bad, &mut allowed).error.unwrap().code,
            HostErrorCode::InvalidArgument
        );
    }

    #[test]
    fn event_subscribe_enforces_permission_and_whitelist() {
        let api = fully_wired_api();
        let mut allowed =
            perm_mgr_with("com.astra.foo", "event.subscribe", GrantDecision::Approved);
        let ok = api.dispatch(
            HostRequest {
                api: "event.subscribe".to_string(),
                plugin_id: "com.astra.foo".to_string(),
                args: serde_json::json!({ "event": "workspace.changed" }),
            },
            &mut allowed,
        );
        assert!(ok.ok);
        assert!(ok.result.unwrap()["subscription_id"].is_string());

        let not_whitelisted = api.dispatch(
            HostRequest {
                api: "event.subscribe".to_string(),
                plugin_id: "com.astra.foo".to_string(),
                args: serde_json::json!({ "event": "internal.secret" }),
            },
            &mut allowed,
        );
        assert_eq!(
            not_whitelisted.error.unwrap().code,
            HostErrorCode::InvalidArgument
        );

        let mut denied = PermissionManager::new();
        let resp = api.dispatch(
            HostRequest {
                api: "event.subscribe".to_string(),
                plugin_id: "com.astra.foo".to_string(),
                args: serde_json::json!({ "event": "workspace.changed" }),
            },
            &mut denied,
        );
        assert_eq!(resp.error.unwrap().code, HostErrorCode::Unauthorized);
    }

    #[test]
    fn notification_show_requires_permission_and_validates_title() {
        let api = fully_wired_api();
        let mut allowed = perm_mgr_with(
            "com.astra.foo",
            "notification.show",
            GrantDecision::Approved,
        );
        let ok = api.dispatch(
            HostRequest {
                api: "notification.show".to_string(),
                plugin_id: "com.astra.foo".to_string(),
                args: serde_json::json!({ "title": "Hello", "body": "world" }),
            },
            &mut allowed,
        );
        assert!(ok.ok);
        assert_eq!(ok.result.unwrap()["title"], "Hello");

        let bad = api.dispatch(
            HostRequest {
                api: "notification.show".to_string(),
                plugin_id: "com.astra.foo".to_string(),
                args: serde_json::json!({}),
            },
            &mut allowed,
        );
        assert_eq!(bad.error.unwrap().code, HostErrorCode::InvalidArgument);

        let mut denied = PermissionManager::new();
        let resp = api.dispatch(
            HostRequest {
                api: "notification.show".to_string(),
                plugin_id: "com.astra.foo".to_string(),
                args: serde_json::json!({ "title": "Hello" }),
            },
            &mut denied,
        );
        assert_eq!(resp.error.unwrap().code, HostErrorCode::Unauthorized);
    }
}
