//! Astra Desktop 二进制入口点。
//!
//! Composition Root / bootstrap：委托给 GPUI UI Adapter。
//! 所有 GPUI 相关代码位于 `adapters/ui-gpui`，本 crate 只做装配。

fn main() {
    ui_gpui::run();
}
