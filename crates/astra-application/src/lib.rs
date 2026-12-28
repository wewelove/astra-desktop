//! Astra Desktop 应用用例与服务协调层。
//!
//! 本 crate 承载启动/关闭编排契约（Startup Orchestration）。
//! P1-02 阶段只定义阶段枚举与顺序（可单元测试），**不依赖**任何尚未实现的
//! 核心服务（config/storage/platform/plugin 等）；P1-03~P1-08 完成核心模块后，
//! 再在后续阶段接入真实服务实现。
//!
//! 阶段顺序严格来自 `实施规划.md` §8.2 P1-02。

/// 启动阶段。
///
/// 完整顺序见 [`StartupPhase::SEQUENCE`]。每个阶段将在 P1-03~P1-08 之后
/// 绑定对应的服务初始化用例。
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
}
