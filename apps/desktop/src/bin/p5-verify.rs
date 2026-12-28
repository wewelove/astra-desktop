//! P5-06 示例插件端到端验证二进制。
//!
//! 在真实 Shell Runtime + Astra HostModule（带共享 PermissionManager 与
//! AppServices 服务）下加载 `plugins/examples/p5-*` 四个插件：
//!
//! ```powershell
//! cargo run -p astra-desktop-app --bin p5-verify -- --plugin p5-hello-panel
//! cargo run -p astra-desktop-app --bin p5-verify -- --plugin p5-workspace-inspector
//! cargo run -p astra-desktop-app --bin p5-verify -- --plugin p5-command-demo
//! cargo run -p astra-desktop-app --bin p5-verify -- --plugin p5-storage-demo
//! ```
//!
//! 每个插件按所需权限显式批准（模拟用户在权限 UI 中批准，声明 ≠ 批准），
//! 再注册 HostModule、创建 Runtime 并加载插件目录，以确认 P5 示例与
//! P3/P4 服务链路真实可用。

use std::path::PathBuf;

use gpui_kit::*;
use ui_gpui::shell::capability_bridge::apply_shell_capabilities;
use ui_gpui::shell::{
    AppServices, ShellRuntimeOwner, grant_read_root,
    register_astra_host_module_with_shared_permissions,
};

const EXAMPLES: &[(&str, &[&str])] = &[
    ("p5-hello-panel", &[]),
    ("p5-workspace-inspector", &["plugin.info"]),
    ("p5-command-demo", &["command.execute"]),
    ("p5-storage-demo", &["storage.plugin"]),
];

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .try_init()
        .ok();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let requested = args
        .windows(2)
        .find(|w| w[0] == "--plugin")
        .map(|w| w[1].as_str())
        .unwrap_or("p5-hello-panel");
    let (name, capabilities) = EXAMPLES
        .iter()
        .find(|(n, _)| *n == requested)
        .unwrap_or_else(|| panic!("unknown example plugin '{requested}'"));

    // 1. 启动应用服务编排（与正式应用同一路径）。
    let services = AppServices::new(std::env::temp_dir().join(format!("astra-p5-verify-{name}")));

    // 2. 按示例插件需求授予权限（声明 → 用户批准），并映射 Shell Capability。
    {
        let mut manager = services.permissions().lock().expect("permissions lock");
        manager.declare_permissions(requested, capabilities.iter().copied());
        for cap in *capabilities {
            manager.approve(requested, cap, None::<String>);
        }
        apply_shell_capabilities(&manager, requested, services.capability_scope());
    }

    // 3. HostModule 注册必须在加载插件之前（gpui-shell 链接期固定）。
    register_astra_host_module_with_shared_permissions(
        requested.to_string(),
        services.api().clone(),
        std::sync::Arc::clone(services.permissions()),
    )
    .expect("register astra HostModule");

    let plugin_dir: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/examples")
        .join(name);

    eprintln!(
        "[p5-verify] loading {requested} from {}",
        plugin_dir.display()
    );

    application()
        .with_assets(gpui_shell::AppAssets::new(plugin_dir.clone()))
        .run(move |cx| {
            let owner = ShellRuntimeOwner::new(cx).expect("create ShellRuntimeOwner");
            grant_read_root(&plugin_dir);

            cx.open_window(WindowOptions::default(), move |window, cx| {
                // load() 返回 Entity<ShellRoot>；脚本错误会渲染错误界面而非 panic 宿主（P0-03 已验证）。
                owner.load(&plugin_dir, window, cx)
            })
            .detach_and_log_err(cx);
        });
}
