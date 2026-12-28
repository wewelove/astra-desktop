//! 插件运行时抽象（P2-07）。
//!
//! 轻量统一运行时接口：只抽象所有插件运行时共享的生命周期（加载/启用/禁用/卸载/
//! 查状态），差异能力（GPUI Shell QuickJS 调用、独立进程 IPC）由各自
//! Adapter（astra-plugin-shell / astra-plugin-process）在后续阶段实现，不在此处强行
//! 抽象成大量无意义的共同方法（§9.7）。

use crate::id::PluginId;
use crate::state::PluginState;

/// 插件运行时句柄：代表某个插件在某个运行时中的实际实例。
///
/// 由具体运行时 Adapter 创建并持有，`astra-plugin` 只通过 trait 与之交互，
/// 不了解 Shell Runtime 或进程 IPC 的内部细节。
pub trait PluginRuntime: std::fmt::Debug + Send + Sync {
    /// 返回该运行时管理的插件 ID。
    fn plugin_id(&self) -> PluginId;

    /// 返回当前运行时生命周期状态。
    fn state(&self) -> PluginState;

    /// 加载插件代码/脚本进运行时。
    ///
    /// 成功后状态应从 `Installed` 移到 `Loaded`；失败返回错误，状态保持不变或移到 `Failed`。
    fn load(&mut self) -> Result<(), PluginRuntimeError>;

    /// 启用插件（可接受调用）。
    ///
    /// 成功后状态应移到 `Enabled`。
    fn enable(&mut self) -> Result<(), PluginRuntimeError>;

    /// 禁用插件（暂时停止服务，保留状态）。
    ///
    /// 成功后状态应移到 `Disabled`。
    fn disable(&mut self) -> Result<(), PluginRuntimeError>;

    /// 卸载插件，释放运行时资源。
    ///
    /// 成功后状态应移到 `Unloaded`。
    fn unload(&mut self) -> Result<(), PluginRuntimeError>;

    /// 返回该运行时类型的标签（用于日志与诊断）。
    fn label(&self) -> &'static str;
}

/// 插件运行时错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginRuntimeError {
    /// 插件未找到。
    NotFound {
        /// 未找到的插件 ID。
        plugin_id: PluginId,
    },
    /// 加载失败（脚本语法错误、依赖缺失等）。
    LoadFailed {
        /// 加载失败的插件 ID。
        plugin_id: PluginId,
        /// 失败原因。
        reason: String,
    },
    /// 启用失败。
    EnableFailed {
        /// 启用失败的插件 ID。
        plugin_id: PluginId,
        /// 失败原因。
        reason: String,
    },
    /// 禁用失败。
    DisableFailed {
        /// 禁用失败的插件 ID。
        plugin_id: PluginId,
        /// 失败原因。
        reason: String,
    },
    /// 卸载失败。
    UnloadFailed {
        /// 卸载失败的插件 ID。
        plugin_id: PluginId,
        /// 失败原因。
        reason: String,
    },
    /// 非法状态转换。
    IllegalTransition {
        /// 插件 ID。
        plugin_id: PluginId,
        /// 转换前状态。
        from: PluginState,
        /// 转换后状态。
        to: PluginState,
    },
    /// 运行时内部错误。
    Internal {
        /// 出错的插件 ID。
        plugin_id: PluginId,
        /// 错误原因。
        reason: String,
    },
}

impl std::fmt::Display for PluginRuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound { plugin_id } => write!(f, "runtime: plugin not found {plugin_id}"),
            Self::LoadFailed { plugin_id, reason } => {
                write!(f, "runtime: load failed for {plugin_id}: {reason}")
            }
            Self::EnableFailed { plugin_id, reason } => {
                write!(f, "runtime: enable failed for {plugin_id}: {reason}")
            }
            Self::DisableFailed { plugin_id, reason } => {
                write!(f, "runtime: disable failed for {plugin_id}: {reason}")
            }
            Self::UnloadFailed { plugin_id, reason } => {
                write!(f, "runtime: unload failed for {plugin_id}: {reason}")
            }
            Self::IllegalTransition {
                plugin_id,
                from,
                to,
            } => {
                write!(
                    f,
                    "runtime: illegal transition for {plugin_id} from {from} to {to}"
                )
            }
            Self::Internal { plugin_id, reason } => {
                write!(f, "runtime: internal error for {plugin_id}: {reason}")
            }
        }
    }
}

impl std::error::Error for PluginRuntimeError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一个最小的测试用运行时实现（内存状态机，不触及真实 Shell/进程）。
    #[derive(Debug)]
    struct InMemoryRuntime {
        plugin_id: PluginId,
        state: PluginState,
    }

    impl InMemoryRuntime {
        fn new(plugin_id: PluginId) -> Self {
            Self {
                plugin_id,
                state: PluginState::Installed,
            }
        }
    }

    impl PluginRuntime for InMemoryRuntime {
        fn plugin_id(&self) -> PluginId {
            self.plugin_id
        }

        fn state(&self) -> PluginState {
            self.state
        }

        fn load(&mut self) -> Result<(), PluginRuntimeError> {
            if self.state != PluginState::Installed {
                return Err(PluginRuntimeError::IllegalTransition {
                    plugin_id: self.plugin_id,
                    from: self.state,
                    to: PluginState::Loaded,
                });
            }
            self.state = PluginState::Loaded;
            Ok(())
        }

        fn enable(&mut self) -> Result<(), PluginRuntimeError> {
            if self.state != PluginState::Loaded {
                return Err(PluginRuntimeError::IllegalTransition {
                    plugin_id: self.plugin_id,
                    from: self.state,
                    to: PluginState::Enabled,
                });
            }
            self.state = PluginState::Enabled;
            Ok(())
        }

        fn disable(&mut self) -> Result<(), PluginRuntimeError> {
            if self.state != PluginState::Enabled {
                return Err(PluginRuntimeError::IllegalTransition {
                    plugin_id: self.plugin_id,
                    from: self.state,
                    to: PluginState::Disabled,
                });
            }
            self.state = PluginState::Disabled;
            Ok(())
        }

        fn unload(&mut self) -> Result<(), PluginRuntimeError> {
            if self.state != PluginState::Disabled {
                return Err(PluginRuntimeError::IllegalTransition {
                    plugin_id: self.plugin_id,
                    from: self.state,
                    to: PluginState::Unloaded,
                });
            }
            self.state = PluginState::Unloaded;
            Ok(())
        }

        fn label(&self) -> &'static str {
            "test-inmemory"
        }
    }

    #[test]
    fn runtime_lifecycle_chain() {
        let id = PluginId::from_u64(1);
        let mut rt = InMemoryRuntime::new(id);
        assert_eq!(rt.label(), "test-inmemory");
        assert_eq!(rt.state(), PluginState::Installed);
        rt.load().expect("load");
        assert_eq!(rt.state(), PluginState::Loaded);
        rt.enable().expect("enable");
        assert_eq!(rt.state(), PluginState::Enabled);
        rt.disable().expect("disable");
        assert_eq!(rt.state(), PluginState::Disabled);
        rt.unload().expect("unload");
        assert_eq!(rt.state(), PluginState::Unloaded);
    }

    #[test]
    fn runtime_rejects_illegal_transition() {
        let id = PluginId::from_u64(1);
        let mut rt = InMemoryRuntime::new(id);
        // 未 load 就 enable 应失败。
        let err = rt.enable().expect_err("enable before load");
        assert!(matches!(err, PluginRuntimeError::IllegalTransition { .. }));
        assert_eq!(rt.state(), PluginState::Installed); // 状态未改变
    }
}
