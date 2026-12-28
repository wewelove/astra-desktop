//! 插件运行时类型（P2-01）。
//!
//! 对应 `实施规划.md` §5.1 的三种运行模式：Rust Built-in、GPUI Shell Plugin、Out-of-process Plugin。

use serde::{Deserialize, Serialize};
use std::fmt;

/// 插件运行时类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluginRuntimeType {
    /// 编译进 Astra 主进程的内建插件（可信系统级功能）。
    RustBuiltIn,
    /// 在主进程内 GPUI Shell QuickJS 运行时中运行的脚本插件。
    #[default]
    GpuiShell,
    /// 在独立进程中运行、通过 IPC 与主进程通信的插件。
    OutOfProcess,
}

impl PluginRuntimeType {
    /// 返回该运行时类型的人类可读名称。
    pub const fn label(self) -> &'static str {
        match self {
            Self::RustBuiltIn => "rust-builtin",
            Self::GpuiShell => "gpui-shell",
            Self::OutOfProcess => "out-of-process",
        }
    }

    /// 是否为同进程运行时（RustBuiltIn / GpuiShell）。
    pub const fn is_in_process(self) -> bool {
        matches!(self, Self::RustBuiltIn | Self::GpuiShell)
    }

    /// 是否需要独立进程隔离。
    pub const fn requires_process_isolation(self) -> bool {
        matches!(self, Self::OutOfProcess)
    }
}

impl fmt::Display for PluginRuntimeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_unique() {
        let types = [
            PluginRuntimeType::RustBuiltIn,
            PluginRuntimeType::GpuiShell,
            PluginRuntimeType::OutOfProcess,
        ];
        let labels: Vec<&str> = types.iter().map(|t| t.label()).collect();
        assert_eq!(
            labels.len(),
            labels
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
        );
    }

    #[test]
    fn in_process_classification() {
        assert!(PluginRuntimeType::RustBuiltIn.is_in_process());
        assert!(PluginRuntimeType::GpuiShell.is_in_process());
        assert!(!PluginRuntimeType::OutOfProcess.is_in_process());
    }

    #[test]
    fn process_isolation_classification() {
        assert!(!PluginRuntimeType::RustBuiltIn.requires_process_isolation());
        assert!(!PluginRuntimeType::GpuiShell.requires_process_isolation());
        assert!(PluginRuntimeType::OutOfProcess.requires_process_isolation());
    }

    #[test]
    fn default_is_gpui_shell() {
        assert_eq!(PluginRuntimeType::default(), PluginRuntimeType::GpuiShell);
    }
}
