//! Application bootstrap for the GPUI UI adapter.
//!
//! This is the Composition Root for the UI layer. It owns the GPUI application
//! lifecycle: run the Astra startup-phase contract (P1-02), initialize the Kit,
//! open the root window, and mount the root view.
//!
//! UI 只负责展示，Application 负责用例；UI 不直接访问存储实现与平台 API
//!（实施规划.md §8.2 P1-09）。

use gpui_kit::*;

use crate::views::hello::HelloWorld;
use astra_application::{ShutdownPhase, StartupPhase};

/// Run the Astra Desktop GPUI application.
pub fn run() {
    // P1-02：在 GPUI 窗口打开前，按启动阶段契约顺序执行（当前仅记录契约，
    // 具体服务初始化将在后续子任务接入）。
    for phase in StartupPhase::SEQUENCE {
        tracing::info!(phase = ?phase, "startup phase");
    }

    application().with_assets(assets::Assets).run(|cx| {
        init(cx);

        open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| HelloWorld))
            .detach_and_log_err(cx);
    });

    // P1-02：窗口/应用生命周期结束后，按关闭阶段契约顺序执行。
    for phase in ShutdownPhase::SEQUENCE {
        tracing::info!(phase = ?phase, "shutdown phase");
    }
}
