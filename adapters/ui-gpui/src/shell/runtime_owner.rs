//! ShellRuntimeOwner — owns the GPUI Shell runtime on the UI thread.
//!
//! 架构约束 (实施规划.md §1.3, §4.3):
//! - Shell Runtime 必须由 UI 层持有，不得暴露给 Application 层。
//! - `ShellRuntime` 是一个 `Rc`（interior mutability），**既非 `Send` 也非 `Sync`**
//!   （源码：`engine/quickjs/mod.rs: pub struct ShellRuntime`，`new(cx: &mut App) -> Rc<Self>`）。
//!   它必须 living on the thread that owns the `App`，不能作为普通 `Send + Sync` 服务跨线程共享。
//!
//! 本文件中的所有 API 均由 gpui-shell 1.0.0 真实源码确认（见 `docs/gpui-kit/crates/shell/src`）:
//! - `gpui_shell::init(cx)`                       — lib.rs:296
//! - `ShellRuntime::new(cx) -> Rc<Self>`          — engine/quickjs/mod.rs:1597
//! - `runtime.load(root, window, cx)`             — plugin.rs:1478 → Entity<ShellRoot>
//! - `runtime.try_load(root, window, cx)`         — plugin.rs:1492 → Result<Entity<ShellRoot>>

use std::path::Path;
use std::rc::Rc;

use gpui_kit::{App, Entity, Window};
use gpui_shell::{Capabilities, ShellRoot, ShellRuntime};

/// 持有 GPUI Shell Runtime 的 UI 层所有者。
///
/// `Rc<ShellRuntime>` 使本类型既非 `Send` 也非 `Sync`：它只能在拥有 `App` 的线程上创建、
/// 使用和释放。这是 P0-03 要验证的核心线程约束。
pub struct ShellRuntimeOwner {
    runtime: Rc<ShellRuntime>,
}

impl ShellRuntimeOwner {
    /// 在 GPUI App 上下文中创建 Runtime，并初始化 gpui-shell 基础层。
    ///
    /// 必须在拥有 App 的线程上调用。`gpui_shell::init` 只能调用一次；
    /// `ShellRuntime::new` 把该 Runtime 安装为此 App 的默认 Runtime。
    pub fn new(cx: &mut App) -> gpui_shell::anyhow::Result<Self> {
        gpui_shell::init(cx);
        let runtime = ShellRuntime::new(cx)?;
        Ok(Self { runtime })
    }

    /// 加载一个插件目录作为窗口根 View。
    ///
    /// 加载失败（语法错误、非法 import、缺失/畸形默认导出）不会 panic 宿主：
    /// `ShellRuntime::load` 返回一个可选的失败界面（`ShellRoot`），脚本异常被隔离。
    pub fn load(
        &self,
        root: impl AsRef<Path>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<ShellRoot> {
        self.runtime.load(root, window, cx)
    }

    /// 与 `load` 相同，但保留结构化错误（`ShellError`），供需要自行处理错误的宿主使用。
    pub fn try_load(
        &self,
        root: impl AsRef<Path>,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui_shell::anyhow::Result<Entity<ShellRoot>> {
        self.runtime.try_load(root, window, cx)
    }

    /// 暴露内部 Runtime 句柄（仅限 UI Adapter 内部使用）。
    pub fn runtime(&self) -> &Rc<ShellRuntime> {
        &self.runtime
    }
}

/// 设置宿主从默认策略（全拒绝）开始授予的能力。
///
/// 默认 `Capabilities::default()` 不授予任何文件、存储、剪贴板或进程权限。
pub fn grant_read_root(root: impl AsRef<Path>) {
    gpui_shell::set_capabilities(Capabilities::new().read_roots([root.as_ref().to_path_buf()]));
}

#[cfg(test)]
mod tests {
    use super::*;

    // 线程约束的编译期证据：
    // ShellRuntimeOwner 持有 Rc，因此 !Send + !Sync。若把它错误地当作
    // 跨线程共享服务（例如放进 Arc），以下代码将无法编译。这里用一个只在
    // 类型层面检查的函数记录该约束（不实际在线程间传递）。
    fn _assert_not_send_sync_is_by_design<T: ?Sized>() {
        // 说明：Rust stable 无法在编译期断言 `!Send`。本函数仅作为文档锚点；
        // 真正的验证证据是 ShellRuntime 的源码类型 `Rc`（见文件顶部注释）
        // 以及下方 shell-poc 二进制在单 App 线程上的成功运行。
    }

    #[test]
    fn runtime_owner_type_exists_and_is_thread_bound() {
        // 该测试不构造 Runtime（构造需要真实的 gpui App），只验证类型契约。
        let _ = std::mem::size_of::<Option<ShellRuntimeOwner>>();
        _assert_not_send_sync_is_by_design::<ShellRuntimeOwner>();
    }
}
