//! Astra Desktop 存储层。
//!
//! 提供数据/配置/缓存/插件数据/工作区数据五类目录的常量、初始化与创建，以及
//! 简单的迁移机制（version tag 与原位迁移记录）。平台目录由 `astra-platform-api`
//! 契约提供（后续子任务接入）；本 crate 只负责目录布局与迁移元数据。
//! 不依赖 GPUI / 平台 API（§1.3）。

use std::fs;
use std::path::{Path, PathBuf};

use astra_core::{AstraError, ErrorCategory, ErrorCode};

const CONFIG_DIR_NAME: &str = "config";
const DATA_DIR_NAME: &str = "data";
const CACHE_DIR_NAME: &str = "cache";
const PLUGIN_DATA_DIR_NAME: &str = "plugins";
const WORKSPACE_DATA_DIR_NAME: &str = "workspaces";

/// 默认迁移表版本号（与配置系统解耦；存储迁移表独立编号）。
const MIGRATION_TABLE_VERSION: u64 = 1;

fn storage_error(
    number: u16,
    user_message: impl Into<String>,
    diagnostic: impl Into<String>,
) -> AstraError {
    AstraError::new(
        ErrorCode::new(ErrorCategory::Storage, number),
        user_message,
        diagnostic,
    )
}

/// 目录类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageDir {
    /// 应用配置目录（单用户配置文件）。
    Config,
    /// 应用数据目录（可由用户查阅的数据）。
    Data,
    /// 应用缓存目录（可被系统/用户清理）。
    Cache,
    /// 插件数据目录（每插件子目录命名空间由上层管理）。
    PluginData,
    /// 工作区数据目录（工作区持久化文件）。
    WorkspaceData,
}

impl StorageDir {
    /// 返回目录名。
    pub const fn name(self) -> &'static str {
        match self {
            Self::Config => CONFIG_DIR_NAME,
            Self::Data => DATA_DIR_NAME,
            Self::Cache => CACHE_DIR_NAME,
            Self::PluginData => PLUGIN_DATA_DIR_NAME,
            Self::WorkspaceData => WORKSPACE_DATA_DIR_NAME,
        }
    }
}

/// 存储根目录：存储所有 Astra 应用数据的基路径。
///
/// 由平台适配器在 P1-07 后续阶段通过 `astra-platform-api` 契约提供（macOS
/// Library/Application Support、Windows AppData、Linux XDG_DATA_HOME）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageRoot {
    root: PathBuf,
}

impl StorageRoot {
    /// 用给定根路径构造存储根目录。
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// 返回根目录路径。
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 返回某类目录的完整路径（不自动创建，由 [`ensure_dir`] 创建）。
    pub fn dir_path(&self, dir: StorageDir) -> PathBuf {
        self.root.join(dir.name())
    }

    /// 初始化所有目录：为每类目录创建目录（若不存在），并写入迁移记录。
    pub fn initialize(&self) -> Result<(), AstraError> {
        for dir in [
            StorageDir::Config,
            StorageDir::Data,
            StorageDir::Cache,
            StorageDir::PluginData,
            StorageDir::WorkspaceData,
        ] {
            self.ensure_dir(dir)?;
        }
        self.write_migration_record(MIGRATION_TABLE_VERSION)
    }

    /// 确保某类目录存在，缺失时创建。
    pub fn ensure_dir(&self, dir: StorageDir) -> Result<(), AstraError> {
        let path = self.dir_path(dir);
        fs::create_dir_all(&path)
            .map_err(|err| storage_error(2, "无法创建存储目录", err.to_string()))?;
        Ok(())
    }

    /// 写入迁移记录（标记当前迁移表版本与应用时间，便于诊断与回滚）。
    pub fn write_migration_record(&self, version: u64) -> Result<(), AstraError> {
        let path = self.root.join("migration.json");
        let content = format!("version={};migrated_at={}", version, chrono_millis());
        fs::create_dir_all(&self.root)
            .map_err(|err| storage_error(2, "无法创建存储目录", err.to_string()))?;
        fs::write(&path, content)
            .map_err(|err| storage_error(3, "无法写入迁移记录", err.to_string()))?;
        Ok(())
    }

    /// 读取当前迁移记录的版本号（格式 `version=N;migrated_at=T`）。
    pub fn read_migration_version(&self) -> Result<Option<u64>, AstraError> {
        let path = self.root.join("migration.json");
        let Ok(text) = fs::read_to_string(&path) else {
            return Ok(None);
        };
        let Some(prefix) = text.strip_prefix("version=") else {
            return Ok(None);
        };
        let version = prefix
            .split(';')
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or_else(|| storage_error(5, "迁移记录缺少版本字段", text))?;
        Ok(Some(version))
    }

    /// 运行一次迁移：若存储的版本低于目标版本，执行迁移并更新记录。
    ///
    /// 返回 `Ok(true)` 表示已执行迁移，`Ok(false)` 表示已是目标版本或无记录。
    pub fn migrate_if_needed(&self, target_version: u64) -> Result<bool, AstraError> {
        let current = self.read_migration_version()?;
        if let Some(version) = current
            && version >= target_version
        {
            return Ok(false);
        }
        self.run_migration(target_version)?;
        fs::create_dir_all(&self.root)
            .map_err(|err| storage_error(2, "无法创建存储目录", err.to_string()))?;
        self.write_migration_record(target_version)?;
        Ok(true)
    }

    /// 执行实际迁移（当前仅做占位：上层在 P1-07 后续阶段将真实迁移步骤注册到这里）。
    fn run_migration(&self, _target_version: u64) -> Result<(), AstraError> {
        // 实际迁移步骤由上层在注册表中实现，本 crate 只保留骨架。
        Ok(())
    }

    /// 返回平台目录供上层使用（当前返回存储根，由平台契约在后续阶段覆盖）。
    pub fn platform_data_dir(&self) -> &Path {
        &self.root
    }
}

/// 当前 UTC 毫秒时间戳（不引入 chrono，避免新依赖）。
fn chrono_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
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
            let name = format!("astra-storage-{tag}-{seq}");
            Self(std::env::temp_dir().join(name))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn directory_names_are_unique() {
        let names: Vec<&str> = [
            StorageDir::Config,
            StorageDir::Data,
            StorageDir::Cache,
            StorageDir::PluginData,
            StorageDir::WorkspaceData,
        ]
        .into_iter()
        .map(StorageDir::name)
        .collect();
        assert_eq!(
            names.len(),
            names.iter().collect::<std::collections::HashSet<_>>().len()
        );
    }

    #[test]
    fn initialize_creates_all_dirs_and_migration_record() {
        let root = TempRoot::new("init");
        let storage = StorageRoot::new(root.path());
        storage.initialize().expect("initialize");

        for dir in [
            StorageDir::Config,
            StorageDir::Data,
            StorageDir::Cache,
            StorageDir::PluginData,
            StorageDir::WorkspaceData,
        ] {
            assert!(storage.dir_path(dir).is_dir(), "{:?} dir missing", dir);
        }
        assert!(storage.root().join("migration.json").exists());
    }

    #[test]
    fn ensure_dir_is_idempotent() {
        let root = TempRoot::new("idempotent");
        let storage = StorageRoot::new(root.path());
        storage.ensure_dir(StorageDir::Cache).expect("ensure dir");
        assert!(storage.dir_path(StorageDir::Cache).is_dir());
        storage
            .ensure_dir(StorageDir::Cache)
            .expect("ensure dir again");
    }

    #[test]
    fn migration_version_is_written_and_read() {
        let root = TempRoot::new("migration");
        let storage = StorageRoot::new(root.path());
        storage.initialize().expect("initialize");
        assert_eq!(
            storage.read_migration_version().expect("read version"),
            Some(MIGRATION_TABLE_VERSION)
        );
    }

    #[test]
    fn migrate_if_needed_is_idempotent() {
        let root = TempRoot::new("migrate");
        let storage = StorageRoot::new(root.path());
        storage.initialize().expect("initialize");
        storage.initialize().expect("initialize");
        let result = storage.migrate_if_needed(MIGRATION_TABLE_VERSION);
        match &result {
            Ok(first) => assert!(!*first, "expected no migration on same version"),
            Err(e) => panic!("migrate first failed: {:?}", e),
        }
        // 再次调用仍应返回 false（幂等）。
        assert!(
            !storage
                .migrate_if_needed(MIGRATION_TABLE_VERSION)
                .expect("migrate second")
        );
        // 目标版本相同，不应再次执行。
        assert!(
            !storage
                .migrate_if_needed(MIGRATION_TABLE_VERSION)
                .expect("migrate second")
        );
    }

    #[test]
    fn migrate_if_needed_upgrades() {
        let root = TempRoot::new("upgrade");
        let storage = StorageRoot::new(root.path());
        storage.initialize().expect("initialize");
        // 先写一个旧版本记录（覆盖 initialize 写入的当前版本）。
        storage
            .write_migration_record(MIGRATION_TABLE_VERSION - 1)
            .expect("write old record");
        assert!(
            storage
                .migrate_if_needed(MIGRATION_TABLE_VERSION)
                .expect("migrate upgrade")
        );
        assert_eq!(
            storage.read_migration_version().expect("read new version"),
            Some(MIGRATION_TABLE_VERSION)
        );
    }
}
