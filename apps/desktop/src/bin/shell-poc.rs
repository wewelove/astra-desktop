//! P0-03 Shell Runtime PoC binary.
//
// Opens a window that loads the hello-panel GPUI Shell plugin, so JS execution
// can be verified manually: a counter starts at 0 and increments on each click.
// A deliberately broken plugin path is available via `--broken` to verify that
// a script failure renders an error surface instead of crashing the host.
//
// Host setup follows gpui-shell 1.0.0 getting-started.md "Build the runtime yourself".

use std::path::PathBuf;

use gpui_kit::*;
use ui_gpui::shell::{ShellRuntimeOwner, grant_read_root};

fn main() {
    // Install a tracing subscriber: without one, script errors / unhandled
    // rejections are discarded (per hosting.md "When a script fails").
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .try_init()
        .ok();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let broken = args.iter().any(|arg| arg == "--broken");
    let dock = args.iter().any(|arg| arg == "--dock");
    let plugin_dir: PathBuf = if broken {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/examples/hello-panel-broken")
    } else if dock {
        // P0-05: JS plugin contributing a visible Dock panel.
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/examples/dock-panel")
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/examples/hello-panel")
    };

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
