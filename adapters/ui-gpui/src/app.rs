//! Application bootstrap for the GPUI UI adapter.
//!
//! This is the Composition Root for the UI layer. It owns the GPUI application
//! lifecycle: run the Astra startup-phase contract (P1-02) through the real
//! service orchestration in `astra-application`, initialize the Kit, open the
//! root window, and mount the root view. On quit it runs the shutdown
//! orchestration (persist workspace, flush storage).
//!
//! UI 只负责展示，Application 负责用例；UI 不直接访问存储实现与平台 API
//!（实施规划.md §8.2 P1-09）。平台数据目录解析位于 `shell::services`
//!（当前唯一的平台感知点，待 `astra-platform-api` 契约建立后迁移）。

use gpui_kit::*;

use crate::shell::capability_bridge::apply_shell_capabilities;
use crate::shell::services::{AppServices, resolve_data_root};
use crate::views::permissions::{CapabilitySync, PermissionsView};

/// 从已发现插件中选取展示对象：优先有声明权限的插件，否则取第一个，都没有则用占位 ID。
fn selected_plugin_id(services: &AppServices) -> String {
    let metadata = services.plugins().all_metadata();
    metadata
        .iter()
        .find(|m| !m.permissions.is_empty())
        .or_else(|| metadata.first())
        .map(|m| m.plugin_id.clone())
        .unwrap_or_else(|| "com.astra.no-plugins".to_string())
}

/// Run the Astra Desktop GPUI application.
pub fn run() {
    // P1-09：装配应用服务（启动编排：diagnostics → config → storage → events
    // → workspace → plugins；Host API 服务注入）。数据根目录由平台解析。
    let mut services = AppServices::new(resolve_data_root());
    let plugin_id = selected_plugin_id(&services);

    application().with_assets(assets::Assets).run(move |cx| {
        init(cx);

        // P3-05：将 Astra 授权决策映射为 GPUI Shell 默认 Capability（deny-by-default）。
        apply_shell_capabilities(
            &services.permissions().lock().expect("permissions lock"),
            &plugin_id,
            services.capability_scope(),
        );

        // P3-08：权限管理 UI（展示真实发现插件及其 Manifest 声明权限）。
        let permissions = services
            .permissions()
            .lock()
            .expect("permissions lock")
            .clone();

        // UI 授权变更同步到 Shell 默认策略（新建视图生效；已冻结视图需重载）。
        let capability_sync = Some(CapabilitySync {
            scope: services.capability_scope().clone(),
        });

        // 关闭编排：GPUI 退出前持久化工作区、刷写存储（P1-02 关闭阶段）。
        cx.on_app_quit(move |_cx| {
            services.shutdown();
            std::future::ready(())
        })
        .detach();

        open_window(
            WindowOptions::default(),
            cx,
            move |_window: &mut Window, cx: &mut App| {
                cx.new(|_| {
                    PermissionsView::with_capability_sync(
                        plugin_id.clone(),
                        permissions.clone(),
                        capability_sync.clone(),
                    )
                })
            },
        )
        .detach_and_log_err(cx);
    });
}
