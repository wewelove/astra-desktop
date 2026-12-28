//! P3-05 Shell Capability 对接桥接（UI Adapter 层）。
//!
//! 依据 `实施规划.md` §5.4「双重权限校验」与 §10.5 P3-05：
//! 1. Astra `PermissionManager` 决定是否批准权限（用户授权记录）；
//! 2. 本模块把已批准的权限映射为 GPUI Shell 1.0.0 的**真实** `Capabilities`
//!    builder 对象；
//! 3. 通过 `gpui_shell::policy::set_default` / `update_default` 应用，
//!    使 Shell 内部能力检查（`fs` / `storage` / `fetch` / `clipboard` / `os.execute`）
//!    与 Astra Host API 权限策略同时生效。
//!
//! 关键设计（源自 gpui-shell 1.0.0 `policy.rs`）：
//! - `Policy` 的 capabilities 在视图创建时**冻结**；`update_default` 会影响后续
//!   创建的视图，不会静默扩大已创建视图的授权。因此授权变更后需要重新加载插件视图
//!   才能真正生效（此处如实记录，不假装热更新）。
//! - Shell Capability 只能缩小（deny-by-default），不能替代 Astra 用户授权；
//!   所有 Host API 仍强制走 `PermissionManager::check_with_audit`。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use astra_plugin_permissions::{Permission, PermissionManager};
use gpui_shell::{Capabilities, ExecuteGrant};

/// 构造 Shell Capability 所需的路径与命令范围（来自已批准授权记录，不能为空泛授权）。
#[derive(Clone, Debug, Default)]
pub struct CapabilityScope {
    /// 允许读取的目录根（对应 `Permission::FsUserRead`）。
    pub read_roots: Vec<PathBuf>,
    /// 允许写入的目录根（对应 `Permission::FsUserWrite`）。
    pub write_roots: Vec<PathBuf>,
    /// 允许执行的命令名白名单（对应 `Permission::ProcessExecute`）。
    pub allowed_commands: Vec<String>,
    /// 允许网络访问的主机白名单（对应 `Permission::Network`）。
    pub network_hosts: Vec<String>,
}

impl CapabilityScope {
    /// 创建空范围（默认拒绝一切）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加只读根目录。
    pub fn with_read_root(mut self, path: impl AsRef<Path>) -> Self {
        self.read_roots.push(path.as_ref().to_path_buf());
        self
    }

    /// 添加写入根目录。
    pub fn with_write_root(mut self, path: impl AsRef<Path>) -> Self {
        self.write_roots.push(path.as_ref().to_path_buf());
        self
    }

    /// 添加允许执行的命令。
    pub fn with_command(mut self, command: impl Into<String>) -> Self {
        self.allowed_commands.push(command.into());
        self
    }

    /// 添加允许访问的主机。
    pub fn with_network_host(mut self, host: impl Into<String>) -> Self {
        self.network_hosts.push(host.into());
        self
    }
}

/// 根据 Astra 授权决策构建一个最小权限的 `gpui_shell::Capabilities`。
///
/// 仅当某权限**已被批准**（`is_effective`）时才设置对应 Shell 能力；
/// 未声明、未批准、被拒绝或已撤销的权限一律不授予（deny-by-default）。
/// 即使 `CapabilityScope` 提供了路径/命令/主机，只要对应权限未批准就不放行。
pub fn capabilities_from_permissions(
    permissions: &PermissionManager,
    plugin_id: &str,
    scope: &CapabilityScope,
) -> Capabilities {
    let approved = |permission: Permission| -> bool {
        permissions.is_effective(plugin_id, permission.capability())
    };

    let mut caps = Capabilities::new();

    if approved(Permission::FsUserRead) {
        caps = caps.read_roots(scope.read_roots.clone());
    }
    if approved(Permission::FsUserWrite) {
        caps = caps.write_roots(scope.write_roots.clone());
    }
    if approved(Permission::StoragePlugin) {
        caps = caps.storage(true);
    }
    if approved(Permission::ClipboardRead) {
        caps = caps.clipboard_read(true);
    }
    if approved(Permission::ProcessExecute) {
        let commands: BTreeSet<String> = scope.allowed_commands.iter().cloned().collect();
        caps = caps.execute(if commands.is_empty() {
            ExecuteGrant::Denied
        } else {
            ExecuteGrant::Allowed(commands.into_iter().collect())
        });
    }
    if approved(Permission::Network) {
        caps = caps.network_hosts(scope.network_hosts.clone());
    }

    caps
}

/// 将映射出的 Capabilities 应用到 GPUI Shell 默认策略，并写入 `application` 名。
///
/// 必须在加载插件/创建视图之前调用（Policy 的 capabilities 在创建时冻结）。
/// 撤销权限后应调用本函数收紧默认策略，并重新加载受影响插件视图。
pub fn apply_shell_capabilities(
    permissions: &PermissionManager,
    plugin_id: &str,
    scope: &CapabilityScope,
) {
    let caps = capabilities_from_permissions(permissions, plugin_id, scope);
    let policy = gpui_shell::policy::Policy::new()
        .with_application(plugin_id)
        .with_capabilities(caps);
    gpui_shell::policy::set_default(policy);
}

#[cfg(test)]
mod tests {
    use super::*;
    use astra_plugin_permissions::PermissionManager;

    #[test]
    fn denied_by_default_even_with_scope() {
        let m = PermissionManager::new();
        let scope = CapabilityScope::new()
            .with_read_root("/tmp/astra-test")
            .with_command("git");
        let caps = capabilities_from_permissions(&m, "com.astra.foo", &scope);
        assert!(!caps.has_read_access());
        assert_eq!(caps.execute_grant(), &ExecuteGrant::Denied);
    }

    #[test]
    fn declared_but_not_approved_does_not_grant() {
        let mut m = PermissionManager::new();
        m.request_permission("com.astra.foo", "storage.plugin", None::<String>);
        let caps = capabilities_from_permissions(&m, "com.astra.foo", &CapabilityScope::new());
        assert!(!caps.has_storage());
    }

    #[test]
    fn approved_permissions_map_to_real_capabilities() {
        let pid = "com.astra.foo";
        let mut m = PermissionManager::new();
        for cap in [
            "fs.user.read",
            "fs.user.write",
            "storage.plugin",
            "clipboard.read",
            "process.execute",
            "network",
        ] {
            m.request_permission(pid, cap, None::<String>);
            m.approve(pid, cap, None::<String>);
        }
        let scope = CapabilityScope::new()
            .with_read_root("/tmp/astra-read")
            .with_write_root("/tmp/astra-write")
            .with_command("git")
            .with_network_host("api.example.com");
        let caps = capabilities_from_permissions(&m, pid, &scope);
        assert!(caps.has_read_access());
        assert!(caps.has_write_access());
        assert!(caps.has_storage());
        assert!(caps.is_clipboard_readable());
        assert_eq!(
            caps.execute_grant(),
            &ExecuteGrant::Allowed(vec!["git".to_string()])
        );
        assert!(caps.may_reach("api.example.com"));
    }

    #[test]
    fn revoked_permission_is_removed_from_capabilities() {
        let pid = "com.astra.foo";
        let mut m = PermissionManager::new();
        m.request_permission(pid, "storage.plugin", None::<String>);
        m.approve(pid, "storage.plugin", None::<String>);
        assert!(capabilities_from_permissions(&m, pid, &CapabilityScope::new()).has_storage());
        m.revoke(pid, "storage.plugin", None::<String>);
        assert!(!capabilities_from_permissions(&m, pid, &CapabilityScope::new()).has_storage());
    }
}
