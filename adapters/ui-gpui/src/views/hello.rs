//! HelloWorld view: a minimal GPUI element tree.
//!
//! This is the P0-02 smoke-test view. It will be replaced by the real
//! Astra shell layout in later phases.

use gpui_kit::component::{
    button::{Button, ButtonVariants},
    label::Label,
};
use gpui_kit::*;

/// P0-02 冒烟测试用的最小 GPUI View；后续阶段由真实 Astra 布局替换。
pub struct HelloWorld;

impl Render for HelloWorld {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .child(Label::new("Hello, World!"))
            .child(
                Button::new("hello")
                    .primary()
                    .label("Click me")
                    .on_click(|_, _, _| println!("Clicked!")),
            )
    }
}
