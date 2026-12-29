//! 应用服务容器与启动/关闭用例实现。
//!
//! [`StartupContext`] 持有各核心模块的真实实例（诊断、配置、存储、事件、
//! 工作区），由 [`crate::run_startup`] / [`crate::run_shutdown`] 按阶段调用。
//! 不依赖 GPUI / 平台 API（§1.3）；平台目录由调用方注入。

use std::path::{Path, PathBuf};

use astra_config::{AstraConfig, LoadOutcome};
use astra_core::AstraError;
use astra_diagnostics::{Diagnostics, LogEntry, LogLevel};
use astra_event::{AppEvent, EventBus};
use astra_host_api::{ApiVersion, Compatibility, check_api_compatibility};
use astra_plugin::{
    AstraManifest, ManifestValidationResult, PluginRegistry, PluginState, validate_manifest,
};
use astra_plugin_permissions::PermissionManager;
use astra_storage::StorageRoot;
use astra_workspace::{Workspace, WorkspaceMapper};

use crate::{ShutdownPhase, StartupPhase};

/// 工作区持久化文件名（位于 `workspaces/` 目录）。
const WORKSPACE_FILE: &str = "current.json";

/// 应用服务容器：持有启动/关闭编排使用的核心模块实例。
///
/// 由 Composition Root（`apps/desktop` / `adapters/ui-gpui`）构造并注入
/// 数据根目录；[`crate::run_startup`] 消费后返回，供应用运行期与关闭编排使用。
#[derive(Debug)]
pub struct StartupContext {
    data_root: PathBuf,
    storage: Option<StorageRoot>,
    diagnostics: Option<Diagnostics>,
    config: Option<AstraConfig>,
    config_path: PathBuf,
    events: Option<EventBus>,
    workspace: Option<Workspace>,
    workspace_path: PathBuf,
    /// 插件注册表（P2：发现、Manifest 校验、生命周期状态机）。
    plugins: PluginRegistry,
    /// 插件权限管理器（P3：声明权限注入、授权、撤销、审计）。
    permissions: PermissionManager,
    /// 插件扫描目录（默认 `<data_root>/plugins`，可由 Composition Root 覆盖）。
    plugin_dirs: Vec<PathBuf>,
    /// 配置加载是否发生过回退（损坏恢复），供诊断与 UI 提示。
    config_recovered: bool,
}

impl StartupContext {
    /// 用数据根目录构造服务容器（不触发任何 I/O）。
    pub fn new(data_root: impl Into<PathBuf>) -> Self {
        let data_root = data_root.into();
        let config_path = data_root.join("config").join("config.json");
        let workspace_path = data_root.join("workspaces").join(WORKSPACE_FILE);
        let plugin_dirs = vec![data_root.join("plugins")];
        Self {
            data_root,
            storage: None,
            diagnostics: None,
            config: None,
            config_path,
            events: None,
            workspace: None,
            workspace_path,
            plugins: PluginRegistry::new(),
            permissions: PermissionManager::new(),
            plugin_dirs,
            config_recovered: false,
        }
    }

    /// 添加插件扫描目录（可指向仓库 `plugins/examples` 或用户插件目录）。
    pub fn add_plugin_dir(&mut self, dir: impl Into<PathBuf>) {
        self.plugin_dirs.push(dir.into());
    }

    /// 返回插件扫描目录列表。
    pub fn plugin_dirs(&self) -> &[PathBuf] {
        &self.plugin_dirs
    }

    /// 返回插件注册表。
    pub fn plugins(&self) -> &PluginRegistry {
        &self.plugins
    }

    /// 返回可变插件注册表。
    pub fn plugins_mut(&mut self) -> &mut PluginRegistry {
        &mut self.plugins
    }

    /// 返回权限管理器（与 Host API / 权限 UI 共享）。
    pub fn permissions(&self) -> &PermissionManager {
        &self.permissions
    }

    /// 返回可变权限管理器。
    pub fn permissions_mut(&mut self) -> &mut PermissionManager {
        &mut self.permissions
    }

    /// 返回数据根目录。
    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    /// 返回存储根（初始化后）。
    pub fn storage(&self) -> Option<&StorageRoot> {
        self.storage.as_ref()
    }

    /// 返回诊断系统（初始化后）。
    pub fn diagnostics(&self) -> Option<&Diagnostics> {
        self.diagnostics.as_ref()
    }

    /// 返回已加载配置（加载后）。
    pub fn config(&self) -> Option<&AstraConfig> {
        self.config.as_ref()
    }

    /// 配置是否发生过损坏恢复（回退默认值）。
    pub fn config_recovered(&self) -> bool {
        self.config_recovered
    }

    /// 返回事件总线（核心服务初始化后）。
    pub fn events(&self) -> Option<&EventBus> {
        self.events.as_ref()
    }

    /// 返回可变事件总线（发布事件用）。
    pub fn events_mut(&mut self) -> Option<&mut EventBus> {
        self.events.as_mut()
    }

    /// 返回当前工作区（存在时）。
    pub fn workspace(&self) -> Option<&Workspace> {
        self.workspace.as_ref()
    }

    /// 返回可变当前工作区。
    pub fn workspace_mut(&mut self) -> Option<&mut Workspace> {
        self.workspace.as_mut()
    }

    /// 记录启动阶段进入（诊断日志）。
    pub(crate) fn log_phase(&self, phase: StartupPhase, message: impl AsRef<str>) {
        self.log(
            "application",
            phase.name(),
            format!("{}: {}", phase.name(), message.as_ref()),
        );
    }

    /// 记录关闭阶段进入（诊断日志）。
    pub(crate) fn log_shutdown(&self, phase: ShutdownPhase, message: impl AsRef<str>) {
        self.log(
            "application",
            phase.name(),
            format!("{}: {}", phase.name(), message.as_ref()),
        );
    }

    fn log(&self, component: &str, operation: &str, message: String) {
        let Some(diagnostics) = self.diagnostics.as_ref() else {
            return;
        };
        let _ = diagnostics
            .log(LogEntry::new(LogLevel::Info, component, message).with_operation(operation));
    }

    /// P1-02 阶段 2：初始化诊断系统并写入启动日志。
    pub(crate) fn initialize_diagnostics(&mut self) -> Result<(), AstraError> {
        let log_dir = self.data_root.join("logs");
        let diagnostics = Diagnostics::new(log_dir);
        diagnostics.log(
            LogEntry::new(LogLevel::Info, "application", "astra desktop starting")
                .with_operation("process_start"),
        )?;
        self.diagnostics = Some(diagnostics);
        Ok(())
    }

    /// P1-02 阶段 3：加载配置；损坏时回退默认并记录恢复事件。
    ///
    /// 首次启动（配置文件不存在）是正常状态：回退默认、**写入默认配置文件**
    /// 但不标记为恢复；只有文件存在但损坏/非法时才标记 `config_recovered`。
    pub(crate) fn load_configuration(&mut self) -> Result<(), AstraError> {
        let existed = self.config_path.exists();
        let outcome = astra_config::load_or_default(&self.config_path);
        match outcome {
            LoadOutcome::Loaded(config) => {
                self.config = Some(config);
            }
            LoadOutcome::Recovered {
                config,
                error,
                backup,
            } => {
                if existed {
                    self.config_recovered = true;
                    // 恢复事件写入诊断（若已初始化）；恢复本身不阻止启动。
                    if let Some(diagnostics) = self.diagnostics.as_ref() {
                        diagnostics.log_error("config", &error)?;
                        let mut entry = LogEntry::new(
                            LogLevel::Warn,
                            "config",
                            "configuration recovered to default",
                        )
                        .with_operation("load_configuration");
                        if let Some(path) = backup {
                            entry = entry.with_context("backup", path.display().to_string());
                        }
                        diagnostics.log(entry)?;
                    }
                }
                // 首次启动：把默认配置写入文件，保证后续启动可加载。
                if !existed {
                    astra_config::save(&config, &self.config_path)?;
                }
                self.config = Some(config);
            }
        }
        Ok(())
    }

    /// P1-02 阶段 4：初始化存储（五类目录 + 迁移记录）。
    pub(crate) fn initialize_storage(&mut self) -> Result<(), AstraError> {
        let storage = StorageRoot::new(self.data_root.clone());
        storage.initialize()?;
        self.storage = Some(storage);
        Ok(())
    }

    /// P1-02 阶段 6：初始化核心服务（事件总线 + 启动事件）。
    pub(crate) fn initialize_core_services(&mut self) -> Result<(), AstraError> {
        let mut events = EventBus::new();
        events.publish(AppEvent::ApplicationStarted)?;
        self.events = Some(events);
        Ok(())
    }

    /// P1-02 阶段 7：插件元数据发现与校验（P2 接入点）。
    ///
    /// 扫描 `plugin_dirs` 中每个子目录的 `astra-plugin.json`：
    /// - Manifest 校验失败 → 记录诊断错误并跳过（单个坏插件不阻止启动）；
    /// - 重复声明 ID → 跳过并记录；
    /// - Host API 版本不兼容 → 状态置 `Incompatible` 并跳过加载；
    /// - 合法插件 → 注册（`Discovered` → `Validated` → `PermissionPending`），
    ///   把 Manifest 声明的权限注入 `PermissionManager`（声明 ≠ 批准）。
    ///
    /// 最后运行依赖校验（缺失/版本不兼容/循环依赖），不合法者记录诊断。
    pub(crate) fn initialize_plugin_metadata(&mut self) -> Result<(), AstraError> {
        let host_api = ApiVersion::parse(astra_host_api::ASTRA_API_VERSION)
            .ok_or_else(|| plugin_error(1, "无法解析 Host API 版本"))?;
        let dirs = self.plugin_dirs.clone();
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue; // 目录不存在是正常状态（无用户插件）
            };
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect();
            paths.sort();
            for path in paths {
                let manifest_path = path.join("astra-plugin.json");
                let Ok(text) = std::fs::read_to_string(&manifest_path) else {
                    continue; // 非插件目录
                };
                let manifest: AstraManifest = match serde_json::from_str(&text) {
                    Ok(m) => m,
                    Err(e) => {
                        self.log_plugin_error("plugin", &format!("{manifest_path:?}: {e}"));
                        continue;
                    }
                };
                match validate_manifest(&manifest) {
                    ManifestValidationResult::Valid => {}
                    ManifestValidationResult::Invalid(errors) => {
                        let messages: Vec<String> =
                            errors.iter().map(ToString::to_string).collect();
                        self.log_plugin_error(
                            "plugin",
                            &format!("{}: {}", manifest.id, messages.join(", ")),
                        );
                        continue;
                    }
                }
                if self.plugins.get(&manifest.id).is_some() {
                    self.log_plugin_error(
                        "plugin",
                        &format!("duplicate plugin id: {}", manifest.id),
                    );
                    continue;
                }
                let internal_id = astra_plugin::PluginId::from_u64(astra_core::new_id().as_u64());
                let install_path = path.to_string_lossy().to_string();
                let mut metadata =
                    match self.plugins.register(&manifest, internal_id, &install_path) {
                        Ok(meta) => meta,
                        Err(e) => {
                            self.log_plugin_error("plugin", &e.to_string());
                            continue;
                        }
                    };
                // 先按状态机推进 Discovered → Validated，再检查 API 兼容（P4-07）。
                let _ = self.plugins.set_state(
                    &manifest.id,
                    PluginState::Validated,
                    "manifest validated",
                );
                // API 兼容性检查：不兼容则置 Incompatible，不进入权限/加载流程。
                if check_api_compatibility(host_api, &manifest.astra_api)
                    != Compatibility::Compatible
                {
                    let _ = self.plugins.set_state(
                        &manifest.id,
                        PluginState::Incompatible,
                        "api compatibility check",
                    );
                    self.log_plugin_error(
                        "plugin",
                        &format!(
                            "{}: incompatible astra_api {}",
                            manifest.id, manifest.astra_api
                        ),
                    );
                    continue;
                }
                // 受控状态机推进：Validated → PermissionPending。
                let _ = self.plugins.set_state(
                    &manifest.id,
                    PluginState::PermissionPending,
                    "permissions declared",
                );
                // 声明权限注入 PermissionManager（声明 ≠ 批准；用户批准经 P3-08 UI）。
                if !manifest.permissions.is_empty() {
                    self.permissions
                        .declare_permissions(&manifest.id, manifest.permissions.iter().cloned());
                }
                for capability in &manifest.permissions {
                    self.permissions
                        .request_permission(&manifest.id, capability, None::<String>);
                }
                metadata.state = PluginState::PermissionPending;
                self.log_plugin_info(&format!(
                    "discovered plugin {} ({}) [{}]",
                    manifest.id, manifest.version, manifest.plugin_type
                ));
            }
        }
        if let Err(error) = self.plugins.validate_dependencies() {
            self.log_plugin_error("plugin", &error.to_string());
        }
        Ok(())
    }

    fn log_plugin_error(&self, component: &str, message: &str) {
        if let Some(diagnostics) = self.diagnostics.as_ref() {
            let _ = diagnostics.log(LogEntry::new(LogLevel::Error, component, message));
        }
    }

    fn log_plugin_info(&self, message: &str) {
        if let Some(diagnostics) = self.diagnostics.as_ref() {
            let _ = diagnostics.log(
                LogEntry::new(LogLevel::Info, "plugin", message)
                    .with_operation("initialize_plugin_metadata"),
            );
        }
    }

    /// 记录启动失败（尽力写诊断，不返回错误以免掩盖原始失败）。
    pub(crate) fn record_startup_failure(&self, phase: StartupPhase, error: &AstraError) {
        if let Some(diagnostics) = self.diagnostics.as_ref() {
            let _ = diagnostics.log_error(phase.name(), error);
        }
    }

    /// 发布 ApplicationStopping 事件（关闭阶段 3）。
    pub(crate) fn publish_shutdown_event(&mut self) -> Result<(), AstraError> {
        if let Some(events) = self.events.as_mut() {
            events.publish(AppEvent::ApplicationStopping)?;
        }
        Ok(())
    }

    /// 关闭阶段 3：发布 ApplicationStopping 并禁用/卸载已注册插件。
    ///
    /// 遵循 `PluginState` 受控状态机：`Enabled/Disabled/Loaded/Installed/Approved/
    /// PermissionPending/Validated/Discovered → Unloaded` 由 `PluginRegistry`
    /// 判定合法性；非法转换记入诊断而不阻止关闭。
    pub(crate) fn disable_plugins(&mut self) -> Result<(), AstraError> {
        self.publish_shutdown_event()?;
        let ids: Vec<String> = self
            .plugins
            .all_metadata()
            .into_iter()
            .map(|m| m.plugin_id)
            .collect();
        for id in ids {
            if self.plugins.state_of(&id) == Some(PluginState::Unloaded) {
                continue;
            }
            match self
                .plugins
                .set_state(&id, PluginState::Unloaded, "application shutdown")
            {
                Ok(_) => self.log_plugin_info(&format!("unloaded plugin {id}")),
                Err(e) => self.log_plugin_error("plugin", &e.to_string()),
            }
        }
        Ok(())
    }

    /// 持久化当前工作区（关闭阶段 5）。
    pub(crate) fn persist_workspace(&mut self) -> Result<(), AstraError> {
        let Some(workspace) = self.workspace.as_ref() else {
            // 无工作区时跳过（首次启动尚无工作区是合法状态）。
            return Ok(());
        };
        if let Some(parent) = self.workspace_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                AstraError::from_io(
                    astra_core::ErrorCode::new(astra_core::ErrorCategory::Workspace, 9),
                    e,
                    "无法创建工作区目录",
                )
            })?;
        }
        WorkspaceMapper::save(workspace, &self.workspace_path)?;
        Ok(())
    }

    /// 刷写存储（关闭阶段 6）：记录关闭日志。
    pub(crate) fn flush_storage(&mut self) -> Result<(), AstraError> {
        self.log_shutdown(ShutdownPhase::FlushStorage, "astra desktop shutting down");
        Ok(())
    }

    /// 记录关闭失败（尽力写诊断）。
    pub(crate) fn record_shutdown_failure(&self, phase: ShutdownPhase, error: &AstraError) {
        if let Some(diagnostics) = self.diagnostics.as_ref() {
            let _ = diagnostics.log_error(phase.name(), error);
        }
    }

    /// 加载或创建工作区（应用运行期入口，供 UI Adapter 在启动后调用）。
    ///
    /// 存在持久化文件时加载；否则创建默认工作区并激活。加载失败（损坏/版本
    /// 过新）时回退到新建工作区并记录错误，不阻止应用启动（§3.7 恢复策略）。
    pub fn load_or_create_workspace(&mut self) -> Result<(), AstraError> {
        let workspace = if self.workspace_path.exists() {
            match WorkspaceMapper::load(&self.workspace_path) {
                Ok(astra_workspace::WorkspaceIoResult::Loaded(loaded)) => Some(loaded),
                Ok(astra_workspace::WorkspaceIoResult::Saved) => None,
                Err(error) => {
                    if let Some(diagnostics) = self.diagnostics.as_ref() {
                        let _ = diagnostics.log_error("workspace", &error);
                    }
                    None
                }
            }
        } else {
            None
        };
        let mut workspace = workspace.unwrap_or_else(|| {
            let mut workspace = Workspace::new(astra_core::new_id(), "default");
            workspace.activate();
            workspace
        });
        workspace.activate();
        self.workspace = Some(workspace);
        Ok(())
    }

    /// 返回工作区持久化路径（供测试与 UI Adapter）。
    pub fn workspace_path(&self) -> &Path {
        &self.workspace_path
    }

    /// 返回配置路径（供测试与 UI Adapter）。
    pub fn config_path(&self) -> &Path {
        &self.config_path
    }
}

fn error_code(number: u16) -> astra_core::ErrorCode {
    astra_core::ErrorCode::new(astra_core::ErrorCategory::Plugin, number)
}

fn plugin_error(number: u16, diagnostic: impl Into<String>) -> AstraError {
    AstraError::new(error_code(number), "插件系统错误", diagnostic)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(tag: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let name = format!("astra-app-{}-{seq}-{tag}", astra_core::new_id().as_u64());
            Self(std::env::temp_dir().join(name))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn startup_runs_all_phases_and_produces_ready_context() {
        let root = TempRoot::new("startup");
        let context = StartupContext::new(root.path());
        match crate::run_startup(context) {
            crate::StartupResult::Ready(mut context) => {
                assert!(context.diagnostics().is_some());
                assert!(context.config().is_some());
                assert!(context.storage().is_some());
                assert!(context.events().is_some());
                // 启动事件已进入事件队列。
                assert!(context.events().expect("events").queue_len() >= 1);
                let drained = context.events_mut().expect("events mut").drain();
                assert!(
                    drained
                        .iter()
                        .any(|e| matches!(e, AppEvent::ApplicationStarted))
                );
            }
            crate::StartupResult::Failed { phase, error } => {
                panic!("startup failed at {phase:?}: {error}");
            }
        }
    }

    #[test]
    fn config_file_is_created_on_first_run_and_loaded_on_second() {
        let root = TempRoot::new("config");
        // 第一次启动：无配置文件 → 回退默认并创建。
        let context = StartupContext::new(root.path());
        let context = match crate::run_startup(context) {
            crate::StartupResult::Ready(c) => c,
            crate::StartupResult::Failed { phase, error } => {
                panic!("first startup failed at {phase:?}: {error}");
            }
        };
        assert!(!context.config_recovered());
        assert!(context.config_path().exists());

        // 第二次启动：加载已有配置。
        let context = StartupContext::new(root.path());
        match crate::run_startup(context) {
            crate::StartupResult::Ready(context) => {
                assert!(!context.config_recovered());
                assert_eq!(context.config().expect("config").language(), "zh-CN");
            }
            crate::StartupResult::Failed { phase, error } => {
                panic!("second startup failed at {phase:?}: {error}");
            }
        }
    }

    #[test]
    fn corrupt_config_recovers_without_blocking_startup() {
        let root = TempRoot::new("corrupt");
        std::fs::create_dir_all(root.path().join("config")).expect("create config dir");
        std::fs::write(root.path().join("config").join("config.json"), "not json")
            .expect("write corrupt");
        let context = StartupContext::new(root.path());
        match crate::run_startup(context) {
            crate::StartupResult::Ready(context) => {
                assert!(context.config_recovered());
                assert_eq!(context.config().expect("config"), &AstraConfig::default());
                // 备份文件存在。
                assert!(
                    root.path()
                        .join("config")
                        .join("config.corrupt.json")
                        .exists()
                );
            }
            crate::StartupResult::Failed { phase, error } => {
                panic!("startup must not fail on corrupt config: {phase:?} {error}");
            }
        }
    }

    #[test]
    fn workspace_persists_and_reloads() {
        let root = TempRoot::new("workspace");
        let context = StartupContext::new(root.path());
        match crate::run_startup(context) {
            crate::StartupResult::Ready(mut context) => {
                context
                    .load_or_create_workspace()
                    .expect("load or create workspace");
                let workspace = context.workspace_mut().expect("workspace");
                workspace
                    .add_panel(astra_core::Id::from_u64(1), "home")
                    .expect("add panel");
                match crate::run_shutdown(context) {
                    crate::ShutdownResult::Completed => {}
                    crate::ShutdownResult::Degraded { phase, error } => {
                        panic!("shutdown degraded at {phase:?}: {error}");
                    }
                }
                // 重新加载应恢复面板。
                let context = StartupContext::new(root.path());
                match crate::run_startup(context) {
                    crate::StartupResult::Ready(mut context) => {
                        context.load_or_create_workspace().expect("load workspace");
                        assert_eq!(context.workspace().expect("workspace").panel_count(), 1);
                    }
                    crate::StartupResult::Failed { phase, error } => {
                        panic!("reload startup failed at {phase:?}: {error}");
                    }
                }
            }
            crate::StartupResult::Failed { phase, error } => {
                panic!("startup failed at {phase:?}: {error}");
            }
        }
    }

    #[test]
    fn shutdown_without_workspace_completes() {
        let root = TempRoot::new("no-ws");
        let context = StartupContext::new(root.path());
        let context = match crate::run_startup(context) {
            crate::StartupResult::Ready(c) => c,
            crate::StartupResult::Failed { phase, error } => {
                panic!("startup failed at {phase:?}: {error}");
            }
        };
        match crate::run_shutdown(context) {
            crate::ShutdownResult::Completed => {}
            crate::ShutdownResult::Degraded { phase, error } => {
                panic!("shutdown degraded at {phase:?}: {error}");
            }
        }
    }

    #[test]
    fn plugin_discovery_registers_valid_and_rejects_invalid() {
        let root = TempRoot::new("plugins");
        let plugins_dir = root.path().join("plugins");
        std::fs::create_dir_all(&plugins_dir).expect("create dir");

        // 合法插件（astra_api 0.1 与宿主 0.1.0-p4 兼容）
        let good = plugins_dir.join("com.astra.good");
        std::fs::create_dir_all(&good).expect("create good");
        std::fs::write(
            good.join("astra-plugin.json"),
            r#"{
                "schema_version": 1,
                "id": "com.astra.good",
                "display_name": "Good Plugin",
                "category": "utility",
                "plugin_type": "gpui-shell",
                "version": "1.0.0",
                "astra_api": "0.1",
                "permissions": ["plugin.info", "storage.plugin"]
            }"#,
        )
        .expect("write good manifest");

        // 非法 ID（路径穿越）+ 不兼容 API + 坏 JSON
        let bad = plugins_dir.join("bad");
        std::fs::create_dir_all(&bad).expect("create bad");
        std::fs::write(
            bad.join("astra-plugin.json"),
            r#"{"schema_version":1,"id":"com.astra..bad","display_name":"Bad","category":"utility","plugin_type":"gpui-shell","version":"1.0.0","astra_api":"0.1"}"#,
        )
        .expect("write bad manifest");
        let incompatible = plugins_dir.join("incompatible");
        std::fs::create_dir_all(&incompatible).expect("create incompatible");
        std::fs::write(
            incompatible.join("astra-plugin.json"),
            r#"{"schema_version":1,"id":"com.astra.future","display_name":"Future","category":"utility","plugin_type":"gpui-shell","version":"1.0.0","astra_api":"9.0"}"#,
        )
        .expect("write incompatible manifest");
        let broken = plugins_dir.join("broken");
        std::fs::create_dir_all(&broken).expect("create broken");
        std::fs::write(broken.join("astra-plugin.json"), "not json").expect("write broken");

        let mut context = StartupContext::new(root.path());
        context.add_plugin_dir(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/examples"),
        );
        match crate::run_startup(context) {
            crate::StartupResult::Ready(context) => {
                let good_meta = context
                    .plugins()
                    .get("com.astra.good")
                    .expect("good registered");
                assert_eq!(good_meta.state, PluginState::PermissionPending);
                // 声明权限已注入但未批准。
                assert!(
                    context
                        .permissions()
                        .is_declared("com.astra.good", "plugin.info")
                );
                assert!(
                    !context
                        .permissions()
                        .is_effective("com.astra.good", "plugin.info")
                );
                // 非法/不兼容/损坏的插件未注册为 Validated。
                assert!(context.plugins().get("com.astra..bad").is_none());
                assert_eq!(
                    context.plugins().state_of("com.astra.future"),
                    Some(PluginState::Incompatible)
                );
                // 仓库示例插件也被发现（如 process-echo）。
                assert!(context.plugins().get("com.astra.process-echo").is_some());
            }
            crate::StartupResult::Failed { phase, error } => {
                panic!("startup failed at {phase:?}: {error}");
            }
        }
    }

    #[test]
    fn shutdown_disables_plugins_via_state_machine() {
        let root = TempRoot::new("plugin-shutdown");
        let plugins_dir = root.path().join("plugins").join("com.astra.shutdown");
        std::fs::create_dir_all(&plugins_dir).expect("create dir");
        std::fs::write(
            plugins_dir.join("astra-plugin.json"),
            r#"{"schema_version":1,"id":"com.astra.shutdown","display_name":"Shutdown","category":"utility","plugin_type":"gpui-shell","version":"1.0.0","astra_api":"0.1"}"#,
        )
        .expect("write manifest");
        let context = StartupContext::new(root.path());
        let context = match crate::run_startup(context) {
            crate::StartupResult::Ready(c) => c,
            crate::StartupResult::Failed { phase, error } => {
                panic!("startup failed at {phase:?}: {error}");
            }
        };
        assert_eq!(
            context.plugins().state_of("com.astra.shutdown"),
            Some(PluginState::PermissionPending)
        );
        match crate::run_shutdown(context) {
            crate::ShutdownResult::Completed => {}
            crate::ShutdownResult::Degraded { phase, error } => {
                panic!("shutdown degraded at {phase:?}: {error}");
            }
        }
    }

    #[test]
    fn measure_startup_orchestration_duration() {
        use std::time::Instant;
        let root = TempRoot::new("perf-startup");
        let mut samples = Vec::with_capacity(10);
        for _ in 0..10 {
            let context = StartupContext::new(root.path());
            let start = Instant::now();
            let context = match crate::run_startup(context) {
                crate::StartupResult::Ready(c) => c,
                crate::StartupResult::Failed { phase, error } => {
                    panic!("startup failed at {phase:?}: {error}");
                }
            };
            samples.push(start.elapsed());
            match crate::run_shutdown(context) {
                crate::ShutdownResult::Completed => {}
                crate::ShutdownResult::Degraded { phase, error } => {
                    panic!("shutdown degraded at {phase:?}: {error}");
                }
            }
        }
        samples.sort();
        let median = samples[samples.len() / 2];
        eprintln!(
            "[perf] startup orchestration (diagnostics+config+storage+events+workspace+plugins, N=10): median={median:?} min={:?} max={:?}",
            samples[0],
            samples[samples.len() - 1]
        );
    }

    #[test]
    fn startup_writes_log_file() {
        let root = TempRoot::new("logs");
        let context = StartupContext::new(root.path());
        let context = match crate::run_startup(context) {
            crate::StartupResult::Ready(c) => c,
            crate::StartupResult::Failed { phase, error } => {
                panic!("startup failed at {phase:?}: {error}");
            }
        };
        let log =
            std::fs::read_to_string(root.path().join("logs").join("astra.log")).expect("read log");
        assert!(log.contains("astra desktop starting"));
        assert!(log.contains("process_start"));
        // 启动后关闭应写入关闭日志。
        drop(context);
    }
}
