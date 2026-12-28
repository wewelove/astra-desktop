//! Astra Desktop 应用用例与服务协调层。
//!
//! 本 crate 承载启动/关闭编排（Startup Orchestration）与应用服务容器
//! （[`StartupContext`]）。阶段顺序严格来自 `实施规划.md` §8.2 P1-02；
//! 编排把各核心模块（diagnostics / config / storage / event / workspace）
//! 绑定到真实初始化与关闭用例（§8.3 P1 交付物）。
//!
//! 架构约束（§1.3、§2.3）：不依赖 GPUI / GPUI Kit / GPUI Shell，不持有
//! Shell Runtime，不依赖具体平台实现（平台目录由调用方通过
//! [`StartupContext`] 注入）。

mod context;

pub use context::StartupContext;

use astra_core::AstraError;

/// 启动阶段。
///
/// 完整顺序见 [`StartupPhase::SEQUENCE`]。每个阶段由 [`StartupContext`]
/// 绑定对应的服务初始化用例（`run_startup` / `run_shutdown`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StartupPhase {
    /// 进程启动。
    ProcessStart,
    /// 初始化诊断（日志与错误追踪）。
    InitializeDiagnostics,
    /// 加载配置。
    LoadConfiguration,
    /// 初始化存储。
    InitializeStorage,
    /// 初始化平台服务。
    InitializePlatformServices,
    /// 初始化核心服务。
    InitializeCoreServices,
    /// 初始化插件元数据。
    InitializePluginMetadata,
    /// 初始化 UI。
    InitializeUI,
    /// 应用就绪。
    ApplicationReady,
}

impl StartupPhase {
    /// 完整启动顺序（`实施规划.md` §8.2 P1-02）。
    pub const SEQUENCE: [Self; 9] = [
        Self::ProcessStart,
        Self::InitializeDiagnostics,
        Self::LoadConfiguration,
        Self::InitializeStorage,
        Self::InitializePlatformServices,
        Self::InitializeCoreServices,
        Self::InitializePluginMetadata,
        Self::InitializeUI,
        Self::ApplicationReady,
    ];

    /// 阶段的稳定名称（用于诊断与日志关联字段）。
    pub const fn name(self) -> &'static str {
        match self {
            Self::ProcessStart => "process_start",
            Self::InitializeDiagnostics => "initialize_diagnostics",
            Self::LoadConfiguration => "load_configuration",
            Self::InitializeStorage => "initialize_storage",
            Self::InitializePlatformServices => "initialize_platform_services",
            Self::InitializeCoreServices => "initialize_core_services",
            Self::InitializePluginMetadata => "initialize_plugin_metadata",
            Self::InitializeUI => "initialize_ui",
            Self::ApplicationReady => "application_ready",
        }
    }
}

/// 关闭阶段。
///
/// 完整顺序见 [`ShutdownPhase::SEQUENCE`]。顺序保证先停新操作、再禁用插件、
/// 释放 Runtime，最后持久化并退出。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShutdownPhase {
    /// 应用开始关闭。
    ApplicationShutdown,
    /// 停止接收新操作。
    StopNewOperations,
    /// 禁用插件。
    DisablePlugins,
    /// 释放 Runtime 资源。
    ReleaseRuntimeResources,
    /// 持久化工作区。
    PersistWorkspace,
    /// 刷写存储。
    FlushStorage,
    /// 停止平台服务。
    StopPlatformServices,
    /// 进程退出。
    Exit,
}

impl ShutdownPhase {
    /// 完整关闭顺序（`实施规划.md` §8.2 P1-02）。
    pub const SEQUENCE: [Self; 8] = [
        Self::ApplicationShutdown,
        Self::StopNewOperations,
        Self::DisablePlugins,
        Self::ReleaseRuntimeResources,
        Self::PersistWorkspace,
        Self::FlushStorage,
        Self::StopPlatformServices,
        Self::Exit,
    ];

    /// 阶段的稳定名称（用于诊断与日志关联字段）。
    pub const fn name(self) -> &'static str {
        match self {
            Self::ApplicationShutdown => "application_shutdown",
            Self::StopNewOperations => "stop_new_operations",
            Self::DisablePlugins => "disable_plugins",
            Self::ReleaseRuntimeResources => "release_runtime_resources",
            Self::PersistWorkspace => "persist_workspace",
            Self::FlushStorage => "flush_storage",
            Self::StopPlatformServices => "stop_platform_services",
            Self::Exit => "exit",
        }
    }
}

/// 启动编排结果。
///
/// 成功时携带 [`StartupContext`]（含诊断、配置、存储、事件总线与工作区）；
/// 失败时携带已发生的错误（诊断已尽力写入日志）。
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum StartupResult {
    /// 启动成功，返回服务容器。
    Ready(StartupContext),
    /// 启动失败。
    Failed {
        /// 失败的阶段。
        phase: StartupPhase,
        /// 失败原因。
        error: AstraError,
    },
}

/// 关闭编排结果。
#[derive(Debug)]
pub enum ShutdownResult {
    /// 关闭成功。
    Completed,
    /// 关闭过程中出现错误（已尽力记录，不阻止后续阶段）。
    Degraded {
        /// 出现错误的阶段。
        phase: ShutdownPhase,
        /// 错误详情。
        error: AstraError,
    },
}

/// 执行启动编排（`实施规划.md` §8.2 P1-02 顺序）。
///
/// 按 [`StartupPhase::SEQUENCE`] 逐阶段执行真实服务初始化：
/// - `InitializeDiagnostics`：创建诊断系统（日志目录）并写入启动日志。
/// - `LoadConfiguration`：加载配置；损坏时回退默认并记录恢复事件。
/// - `InitializeStorage`：初始化五类目录与迁移记录。
/// - `InitializeCoreServices`：创建事件总线并发布 `ApplicationStarted`。
/// - `InitializePluginMetadata` / `InitializeUI` / `ApplicationReady`：
///   由 UI Adapter 层在后续阶段完成（本层只记录阶段进入）。
///
/// 任一阶段失败即中止（`Failed`），失败前已初始化的资源随
/// [`StartupContext`] drop 释放。
pub fn run_startup(mut context: StartupContext) -> StartupResult {
    for phase in StartupPhase::SEQUENCE {
        let result = match phase {
            StartupPhase::ProcessStart => Ok(()),
            StartupPhase::InitializeDiagnostics => context.initialize_diagnostics(),
            StartupPhase::LoadConfiguration => context.load_configuration(),
            StartupPhase::InitializeStorage => context.initialize_storage(),
            StartupPhase::InitializePlatformServices => {
                // 平台服务由 UI Adapter 在 P1-09 之后接入（astra-platform-api 契约
                // 尚未建立，见实施规划 §2.3）；本阶段当前只记录进入。
                context.log_phase(
                    phase,
                    "platform services deferred (astra-platform-api not yet established)",
                );
                Ok(())
            }
            StartupPhase::InitializeCoreServices => context.initialize_core_services(),
            StartupPhase::InitializePluginMetadata => context.initialize_plugin_metadata(),
            StartupPhase::InitializeUI => {
                // UI 初始化由 adapters/ui-gpui 完成（GPUI 窗口/根视图）。
                context.log_phase(phase, "ui initialized by adapter");
                Ok(())
            }
            StartupPhase::ApplicationReady => Ok(()),
        };
        if let Err(error) = result {
            context.record_startup_failure(phase, &error);
            return StartupResult::Failed { phase, error };
        }
    }
    StartupResult::Ready(context)
}

/// 执行关闭编排（`实施规划.md` §8.2 P1-02 顺序）。
///
/// 按 [`ShutdownPhase::SEQUENCE`] 逐阶段执行真实关闭用例：
/// - `DisablePlugins`：发布 `ApplicationStopping` 事件并对已注册插件执行
///   受控状态机禁用/卸载转换（P2 接入）。
/// - `PersistWorkspace`：持久化当前工作区（若存在）。
/// - `FlushStorage`：发布关闭日志并导出诊断摘要。
///
/// 单阶段失败记录为 [`ShutdownResult::Degraded`] 并继续后续阶段，
/// 保证尽力完成清理（不因一个失败跳过持久化）。
pub fn run_shutdown(mut context: StartupContext) -> ShutdownResult {
    let mut degraded: Option<(ShutdownPhase, AstraError)> = None;
    for phase in ShutdownPhase::SEQUENCE {
        let result = match phase {
            ShutdownPhase::ApplicationShutdown => {
                context.log_shutdown(phase, "shutdown initiated");
                Ok(())
            }
            ShutdownPhase::StopNewOperations => Ok(()),
            ShutdownPhase::DisablePlugins => context.disable_plugins(),
            ShutdownPhase::ReleaseRuntimeResources => {
                // Shell Runtime 释放由 UI Adapter 在窗口关闭时完成。
                context.log_shutdown(phase, "runtime resources released by adapter");
                Ok(())
            }
            ShutdownPhase::PersistWorkspace => context.persist_workspace(),
            ShutdownPhase::FlushStorage => context.flush_storage(),
            ShutdownPhase::StopPlatformServices => Ok(()),
            ShutdownPhase::Exit => Ok(()),
        };
        if let Err(error) = result {
            context.record_shutdown_failure(phase, &error);
            degraded.get_or_insert((phase, error));
        }
    }
    match degraded {
        Some((phase, error)) => ShutdownResult::Degraded { phase, error },
        None => ShutdownResult::Completed,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn startup_sequence_matches_plan() {
        assert_eq!(StartupPhase::SEQUENCE.len(), 9);
        assert_eq!(StartupPhase::SEQUENCE[0], StartupPhase::ProcessStart);
        assert_eq!(StartupPhase::SEQUENCE[8], StartupPhase::ApplicationReady);
    }

    #[test]
    fn shutdown_sequence_matches_plan() {
        assert_eq!(ShutdownPhase::SEQUENCE.len(), 8);
        assert_eq!(
            ShutdownPhase::SEQUENCE[0],
            ShutdownPhase::ApplicationShutdown
        );
        assert_eq!(ShutdownPhase::SEQUENCE[7], ShutdownPhase::Exit);
    }

    #[test]
    fn startup_sequence_has_no_duplicates() {
        let unique: HashSet<_> = StartupPhase::SEQUENCE.iter().collect();
        assert_eq!(unique.len(), StartupPhase::SEQUENCE.len());
    }

    #[test]
    fn shutdown_sequence_has_no_duplicates() {
        let unique: HashSet<_> = ShutdownPhase::SEQUENCE.iter().collect();
        assert_eq!(unique.len(), ShutdownPhase::SEQUENCE.len());
    }

    #[test]
    fn phase_names_are_unique_and_stable() {
        let startup: HashSet<_> = StartupPhase::SEQUENCE.iter().map(|p| p.name()).collect();
        assert_eq!(startup.len(), StartupPhase::SEQUENCE.len());
        let shutdown: HashSet<_> = ShutdownPhase::SEQUENCE.iter().map(|p| p.name()).collect();
        assert_eq!(shutdown.len(), ShutdownPhase::SEQUENCE.len());
    }
}
