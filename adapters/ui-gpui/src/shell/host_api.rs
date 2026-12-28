//! Astra HostModule — the controlled entry point for JS plugins to reach Astra.
//!
//! 架构约束 (实施规划.md §4.4):
//! - JS 插件不直接访问 Rust 内部对象，只通过受控 Host API 调用。
//! - 参数有类型校验；返回值为可序列化纯数据（HostValue）；错误码为 HostError。
//! - 不暴露 GPUI 类型、Rust 服务对象。
//! - **所有 Host API 在执行前必须通过 [`astra_host_api::HostApi::check_permission`]
//!   权限检查（基于 `PermissionManager`）；不允许通过 HostModule 绕过授权。**
//!
//! 所有 API 均基于 gpui-shell 1.0.0 真实源码:
//! - `HostModule::new(name)`                         — host_modules.rs:434
//! - `.function(name, Fn(&HostArguments) -> HostResult)` — host_modules.rs:484
//! - `.declarations(typescript)`                   — host_modules.rs:598
//! - `arguments.string(0)`                         — host_modules.rs:308（非法参数返回 HostError）
//! - `HostValue::from(&str)`                       — host_modules.rs:216
//! - `gpui_shell::export_module(m)`                — lib.rs:452（须在加载插件前调用）
//!
//! 桥接链路（实施规划.md §11.2 P4-03）:
//!   JS Function → HostModule → Request Validation → Plugin Identity →
//!   Permission Check → Application Service → Response Serialization → JavaScript Result
//! 其中 `Plugin Identity`（当前调用插件 ID）由调用方在注册时通过
//! `register_astra_host_module_with_identity` 注入；P4-02 先以固定占位身份运行，
//! 后续 P4+ 由 Shell Runtime 提供真实当前插件身份。

use astra_host_api::{DefaultHostApi, HostApi, HostRequest};
use astra_plugin_permissions::PermissionManager;
use gpui_shell::{HostArguments, HostError, HostModule, HostResult, HostValue};
use serde_json::Value;
use std::sync::{Arc, Mutex};

/// Astra Host API 版本号（与 astra-host-api 一致，P0-04 最小验证用）。
pub const ASTRA_API_VERSION: &str = "0.1.0-p4";

/// 注册 `astra` HostModule（最小版本，P0-04 验收保留）。
///
/// 提供 `getVersion`（公开）与 `log`（诊断，不涉及插件特定权限）。
/// 必须在加载任何插件之前调用。
pub fn register_astra_host_module() -> Result<(), HostError> {
    register_astra_host_module_with_identity(String::new())
}

/// 注册 `astra` HostModule，并绑定当前调用插件的身份（P4-02 占位：由 ui-gpui
/// 在 Shell Runtime 解析出真实插件 ID 后替换为动态身份）。
///
/// `current_plugin_id`：当前正在执行 JS 的插件声明 ID（如 `com.astra.foo`）。
/// 若为空字符串，表示宿主自身调用或身份未知，权限检查将对未知插件拒绝。
pub fn register_astra_host_module_with_identity(
    current_plugin_id: impl Into<String>,
) -> Result<(), HostError> {
    register_astra_host_module_with_services(current_plugin_id, DefaultHostApi::new())
}

/// 注册 `astra` HostModule，并注入已配置服务的 `DefaultHostApi`（P4-04/P4-05）。
///
/// `api_template` 携带插件私有存储、命令执行器、工作区/事件/通知服务；
/// 所有函数共享同一 `PermissionManager`，授权状态跨调用持久。
pub fn register_astra_host_module_with_services(
    current_plugin_id: impl Into<String>,
    api_template: DefaultHostApi,
) -> Result<(), HostError> {
    register_astra_host_module_with_shared_permissions(
        current_plugin_id,
        api_template,
        Arc::new(Mutex::new(PermissionManager::new())),
    )
}

/// 同上，但由调用方注入共享 `PermissionManager`（与权限 UI、Shell Capability 映射同源）。
pub fn register_astra_host_module_with_shared_permissions(
    current_plugin_id: impl Into<String>,
    api_template: DefaultHostApi,
    permissions: Arc<Mutex<PermissionManager>>,
) -> Result<(), HostError> {
    let plugin_id = Arc::new(current_plugin_id.into());

    // 统一分发闭包（Fn，可被多个 HostModule.function 共享克隆）。
    let dispatch = move |api: &'static str, args: Value| -> HostResult {
        let mut guard = permissions
            .lock()
            .map_err(|_| HostError::new("permission manager lock poisoned"))?;
        let resp = api_template.dispatch(
            HostRequest {
                api: api.to_string(),
                plugin_id: plugin_id.as_ref().clone(),
                args,
            },
            &mut guard,
        );
        tracing::debug!(api, plugin_id = %plugin_id.as_ref(), ok = resp.ok, "astra host api dispatched");
        host_result_from_response(resp)
    };

    let d_version = dispatch.clone();
    let d_info = dispatch.clone();
    let d_cmd = dispatch.clone();
    let d_get = dispatch.clone();
    let d_set = dispatch.clone();
    let d_ws_current = dispatch.clone();
    let d_ws_open = dispatch.clone();
    let d_event_sub = dispatch.clone();
    let d_notify = dispatch;

    let module = HostModule::new("astra")
        .declarations(
            r#"
            /** Astra Host API version string. */
            export function getVersion(): string;
            /** Log a message through Astra's diagnostics. */
            export function log(message: string): string;
            /** Return the calling plugin's own info (requires plugin.info permission). */
            export function pluginGetInfo(): { plugin_id: string; version: string | null; state: string; };
            /** Execute a registered Astra command (requires command.execute permission). */
            export function commandExecute(name: string, args?: any): { ok: boolean; result?: any; error?: string; };
            /** Read plugin-private storage (requires storage.plugin permission). */
            export function storageGet(key: string): { ok: boolean; value?: any; };
            /** Write plugin-private storage (requires storage.plugin permission). */
            export function storageSet(key: string, value: any): { ok: boolean; };
            /** Get current workspace snapshot (requires workspace.read permission). */
            export function workspaceGetCurrent(): any;
            /** Open a panel in the current workspace (requires workspace.write permission). */
            export function workspaceOpenPanel(panelId: string, location?: string): { ok: boolean; panel_id: string; location?: string; };
            /** Subscribe to a whitelisted app event (requires event.subscribe permission). */
            export function eventSubscribe(event: string): { ok: boolean; subscription_id: string; };
            /** Show a notification (requires notification.show permission). */
            export function notificationShow(title: string, body?: string): { ok: boolean; };
            "#,
        )
        .function("getVersion", move |_arguments: &HostArguments| -> HostResult {
            d_version("getVersion", serde_json::json!({}))
        })
        .function("log", move |arguments: &HostArguments| -> HostResult {
            // arguments.string(0) rejects a missing / wrong-typed argument with
            // an HostError naming the position (host_modules.rs:308).
            let message = arguments.string(0)?;
            println!("[astra.log] {message}");
            Ok(HostValue::from("logged"))
        })
        .function("pluginGetInfo", move |_arguments: &HostArguments| -> HostResult {
            d_info("plugin.getInfo", serde_json::json!({}))
        })
        .function("commandExecute", move |arguments: &HostArguments| -> HostResult {
            let name = arguments.string(0).unwrap_or("");
            let args: Value = arguments
                .value(1)
                .ok()
                .map(host_value_to_json)
                .unwrap_or_else(|| serde_json::json!({}));
            d_cmd("command.execute", serde_json::json!({ "name": name, "args": args }))
        })
        .function("storageGet", move |arguments: &HostArguments| -> HostResult {
            let key = arguments.string(0).unwrap_or("");
            d_get("storage.get", serde_json::json!({ "key": key }))
        })
        .function("storageSet", move |arguments: &HostArguments| -> HostResult {
            let key = arguments.string(0).unwrap_or("");
            let value: Value = arguments
                .value(1)
                .ok()
                .map(host_value_to_json)
                .unwrap_or_else(|| serde_json::json!(null));
            d_set("storage.set", serde_json::json!({ "key": key, "value": value }))
        })
        .function("workspaceGetCurrent", move |_arguments: &HostArguments| -> HostResult {
            d_ws_current("workspace.getCurrent", serde_json::json!({}))
        })
        .function("workspaceOpenPanel", move |arguments: &HostArguments| -> HostResult {
            let panel_id = arguments.string(0).unwrap_or("");
            let location = arguments.string(1).ok();
            d_ws_open(
                "workspace.openPanel",
                serde_json::json!({ "panel_id": panel_id, "location": location }),
            )
        })
        .function("eventSubscribe", move |arguments: &HostArguments| -> HostResult {
            let event = arguments.string(0).unwrap_or("");
            d_event_sub("event.subscribe", serde_json::json!({ "event": event }))
        })
        .function("notificationShow", move |arguments: &HostArguments| -> HostResult {
            let title = arguments.string(0).unwrap_or("");
            let body = arguments.string(1).unwrap_or("");
            d_notify("notification.show", serde_json::json!({ "title": title, "body": body }))
        });

    gpui_shell::export_module(module)
}

/// 撤销所有已注册的 HostModule。
///
/// 宿主退出或插件系统卸载时调用：撤销对已 import 的函数立即生效
/// （下一次调用被拒绝而非返回撤销后的闭包，host-module.md:52）。
pub fn withdraw_host_modules() {
    gpui_shell::clear_exported_modules();
}

/// 将 gpui-shell `HostValue` 转换为 `serde_json::Value`（纯 JSON 数据）。
fn host_value_to_json(value: &HostValue) -> Value {
    if value.is_null() {
        Value::Null
    } else if let Some(b) = value.as_bool() {
        Value::Bool(b)
    } else if let Some(n) = value.as_number() {
        serde_json::json!(n)
    } else if let Some(s) = value.as_str() {
        Value::String(s.to_string())
    } else if let Some(arr) = value.as_array() {
        Value::Array(arr.iter().map(host_value_to_json).collect())
    } else if let Some(obj) = value.as_object() {
        let map: serde_json::Map<String, Value> = obj
            .iter()
            .map(|(k, v)| (k.clone(), host_value_to_json(v)))
            .collect();
        Value::Object(map)
    } else {
        Value::Null
    }
}

/// 将 `HostResponse` 转换为 gpui-shell `HostResult`。
///
/// 响应序列化为纯 JSON `HostValue`；错误返回 `HostError`（由 gpui-shell 传给 JS）。
fn host_result_from_response(resp: astra_host_api::HostResponse) -> HostResult {
    if resp.ok {
        Ok(HostValue::from(
            serde_json::to_string(&resp.result).unwrap_or_else(|_| "null".to_string()),
        ))
    } else {
        let err = resp.error.unwrap_or_else(|| {
            astra_host_api::HostError::new(
                astra_host_api::HostErrorCode::Internal,
                "unspecified error",
            )
        });
        Err(gpui_shell::HostError::new(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_result_from_response_ok_serializes_json() {
        let resp = astra_host_api::HostResponse::ok(serde_json::json!({ "version": "0.1.0-p4" }));
        let result = host_result_from_response(resp);
        assert!(result.is_ok());
    }

    #[test]
    fn host_result_from_response_err_becomes_host_error() {
        let resp = astra_host_api::HostResponse::err(astra_host_api::HostError::new(
            astra_host_api::HostErrorCode::Unauthorized,
            "no perm",
        ));
        let result = host_result_from_response(resp);
        assert!(result.is_err());
    }
}
