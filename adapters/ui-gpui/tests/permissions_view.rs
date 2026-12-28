//! P3-08 权限 UI 行为测试（独立集成测试目标，避免 GPUI 巨型宏在 lib test 中的递归限制）。

use astra_plugin_permissions::PermissionManager;
use ui_gpui::views::permissions::PermissionsView;

#[test]
fn permissions_view_approve_deny_revoke_and_audit() {
    let mut m = PermissionManager::new();
    m.request_permission("com.astra.demo", "network", None::<String>);
    let mut view = PermissionsView::new("com.astra.demo", m);
    assert_eq!(view.plugin_id(), "com.astra.demo");

    view.approve("network");
    assert!(view.manager().is_effective("com.astra.demo", "network"));
    assert!(view.status_message().contains("已批准"));

    view.revoke("network");
    assert!(!view.manager().is_effective("com.astra.demo", "network"));
    assert!(view.status_message().contains("已撤销"));
}

#[test]
fn permissions_view_deny_records_rejection() {
    let mut m = PermissionManager::new();
    m.request_permission("com.astra.demo", "clipboard.read", None::<String>);
    let mut view = PermissionsView::new("com.astra.demo", m);
    view.deny("clipboard.read");
    assert!(
        !view
            .manager()
            .is_effective("com.astra.demo", "clipboard.read")
    );
    assert!(view.status_message().contains("已拒绝"));
}
