//! P0-04 HostModule PoC binary.
//
// Registers the `astra` HostModule (getVersion / log) BEFORE loading the JS
// plugin, then opens a window running plugins/examples/astra-host-api.
// Manual verification:
//   - window shows "Astra Host API version: 0.1.0-p0" (JS called Rust at init)
//   - "Call astra.log()" prints "[astra.log] hello from JS plugin" (param passing)
//   - "Call astra.log(123)" shows a rejected-invalid-arg status, host survives

use std::path::PathBuf;

use gpui_kit::*;
use ui_gpui::shell::{ShellRuntimeOwner, grant_read_root, register_astra_host_module};

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .try_init()
        .ok();

    // HostModule registration MUST happen before any application load: module
    // names are fixed at link time (host-module.md:52).
    register_astra_host_module().expect("register astra HostModule");

    let plugin_dir: PathBuf =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/examples/astra-host-api");

    application()
        .with_assets(gpui_shell::AppAssets::new(plugin_dir.clone()))
        .run(move |cx| {
            let owner = ShellRuntimeOwner::new(cx).expect("create ShellRuntimeOwner");
            grant_read_root(&plugin_dir);

            cx.open_window(WindowOptions::default(), move |window, cx| {
                owner.load(&plugin_dir, window, cx)
            })
            .detach_and_log_err(cx);
        });
}
