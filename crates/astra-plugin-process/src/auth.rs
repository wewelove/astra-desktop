//! IPC 权限控制（P6-05）。
//!
//! 插件通过 IPC 请求能力；所有敏感请求必须由主进程授权，
//! 不能因为插件位于独立进程就默认信任它（§13.2 P6-05）。
//! 复用 `astra-plugin-permissions::PermissionManager` 的策略与审计，
//! 与 P4 Host API 共享同一权限源。

use astra_plugin_permissions::PermissionManager;

use crate::{IpcError, IpcErrorCode, IpcRequest, validate_request};

/// IPC 请求授权闸门。
pub struct IpcPermissionGate;

impl IpcPermissionGate {
    /// 检查并授权一个 IPC 请求。
    ///
    /// 流程：
    /// 1. 消息 Schema 校验（P6-02）。
    /// 2. 主进程权限强制：`plugin_id` 必须由主进程根据可靠的
    ///    `instance_id -> plugin_id` 映射提供；**不信任插件自报身份**。
    /// 3. 复用 P3 `PermissionManager::check_with_audit`（含 CheckFailed 审计）。
    ///
    /// 通过后返回 `Ok(())`；失败返回结构化 `IpcError`，不暴露内部细节。
    pub fn authorize(
        request: &IpcRequest,
        plugin_id: &str,
        permissions: &mut PermissionManager,
    ) -> Result<(), IpcError> {
        // 1. 消息 Schema 校验。
        validate_request(request)?;

        // 2. 主进程权限强制（与 P4 Host API 共用 PermissionManager）。
        let decision = permissions.check_with_audit(plugin_id, &request.capability);
        if !matches!(decision, astra_plugin_permissions::PolicyDecision::Allowed) {
            return Err(IpcError::new(
                IpcErrorCode::PermissionDenied,
                format!("capability not authorized: {}", request.capability),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(capability: &str) -> IpcRequest {
        IpcRequest {
            request_id: 1,
            instance_id: 2,
            token: "token".to_string(),
            capability: capability.to_string(),
            params: serde_json::json!({}),
        }
    }

    #[test]
    fn unauthorized_request_is_rejected() {
        let req = request("workspace.write");
        let mut m = PermissionManager::new();
        let err = IpcPermissionGate::authorize(&req, "com.astra.foo", &mut m).unwrap_err();
        assert_eq!(err.code, IpcErrorCode::PermissionDenied);
    }

    #[test]
    fn approved_capability_is_allowed() {
        let req = request("workspace.write");
        let mut m = PermissionManager::new();
        m.request_permission("com.astra.foo", "workspace.write", None::<String>);
        m.approve("com.astra.foo", "workspace.write", None::<String>);
        assert!(IpcPermissionGate::authorize(&req, "com.astra.foo", &mut m).is_ok());
    }

    #[test]
    fn identity_must_come_from_host_not_plugin() {
        // 同一请求，主进程映射到的插件 ID 不同，授权结果不同。
        let req = request("private.capability");
        let mut m = PermissionManager::new();
        m.request_permission("com.astra.allowed", "private.capability", None::<String>);
        m.approve("com.astra.allowed", "private.capability", None::<String>);
        assert!(IpcPermissionGate::authorize(&req, "com.astra.allowed", &mut m).is_ok());
        assert!(matches!(
            IpcPermissionGate::authorize(&req, "com.astra.other", &mut m)
                .unwrap_err()
                .code,
            IpcErrorCode::PermissionDenied
        ));
    }

    #[test]
    fn invalid_schema_is_rejected_before_permission_check() {
        let mut req = request("workspace.read");
        req.token.clear();
        let mut m = PermissionManager::new();
        let err = IpcPermissionGate::authorize(&req, "com.astra.foo", &mut m).unwrap_err();
        assert_eq!(err.code, IpcErrorCode::Unauthorized);
    }
}
