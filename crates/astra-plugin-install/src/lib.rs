#![allow(missing_docs)]

//! 插件本地安装、卸载、升级与回滚（P7-03）。
//!
//! 纯 Rust，不依赖 GPUI。提供：
//! - 本地安装（Manifest 校验 + 版本兼容检查 + 完整性 checksum）。
//! - 卸载。
//! - 升级（先备份旧版本，可回滚）。
//! - 权限重新审查标记（由上层 UI/权限系统调用）。
//! - 在线市场不在范围：来源可信度/签名/供应链安全需另行设计。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use astra_plugin::{AstraManifest, ManifestValidationResult, PluginVersion, validate_manifest};
use serde::{Deserialize, Serialize};

/// 当前 Host API 兼容范围（与 `astra-host-api::ASTRA_API_VERSION` 对齐；此处用字符串避免反向依赖）。
pub const HOST_ASTRA_API: &str = "0.1.0-p4";

/// 已安装插件记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledPlugin {
    pub plugin_id: String,
    pub version: String,
    pub install_path: String,
    /// 安装时计算的完整性校验和（简单 FNV-1a，非加密签名）。
    pub checksum: u64,
    /// 是否需要权限重新审查（升级后）。
    pub needs_permission_review: bool,
}

/// 安装记录文件。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct InstallDatabase {
    plugins: HashMap<String, InstalledPlugin>,
}

/// 安装错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallError {
    InvalidManifest(Vec<String>),
    IncompatibleApi {
        declared: String,
        host: String,
    },
    AlreadyInstalled(String),
    NotInstalled(String),
    IntegrityMismatch {
        plugin_id: String,
        expected: u64,
        actual: u64,
    },
    Io(String),
}

/// 插件安装管理器。
pub struct PluginInstaller {
    root: PathBuf,
}

impl PluginInstaller {
    /// 用指定根目录构造安装管理器。
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// 安装目录根。
    pub fn plugins_dir(&self) -> PathBuf {
        self.root.join("plugins")
    }

    /// 备份目录根。
    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }

    fn db_path(&self) -> PathBuf {
        self.root.join("installed.json")
    }

    fn read_db(&self) -> Result<InstallDatabase, InstallError> {
        let path = self.db_path();
        if !path.exists() {
            return Ok(InstallDatabase::default());
        }
        let text = fs::read_to_string(&path).map_err(|e| InstallError::Io(e.to_string()))?;
        serde_json::from_str(&text).map_err(|e| InstallError::Io(e.to_string()))
    }

    fn write_db(&self, db: &InstallDatabase) -> Result<(), InstallError> {
        fs::create_dir_all(&self.root).map_err(|e| InstallError::Io(e.to_string()))?;
        let text = serde_json::to_string_pretty(db).map_err(|e| InstallError::Io(e.to_string()))?;
        fs::write(self.db_path(), text).map_err(|e| InstallError::Io(e.to_string()))
    }

    /// 校验 Manifest 与 Host API 兼容性。
    pub fn check_manifest(&self, manifest: &AstraManifest) -> Result<(), InstallError> {
        match validate_manifest(manifest) {
            ManifestValidationResult::Valid => {}
            ManifestValidationResult::Invalid(errors) => {
                return Err(InstallError::InvalidManifest(
                    errors.into_iter().map(|e| e.to_string()).collect(),
                ));
            }
        }
        if !Self::is_api_compatible(&manifest.astra_api, HOST_ASTRA_API) {
            return Err(InstallError::IncompatibleApi {
                declared: manifest.astra_api.clone(),
                host: HOST_ASTRA_API.to_string(),
            });
        }
        Ok(())
    }

    /// 版本兼容检查：Host API `major` 必须相等；
    /// `0.x` 时 `minor` 也必须相等；`>=1` 时插件 minor 不得高于 host。
    pub fn is_api_compatible(plugin_declared: &str, host: &str) -> bool {
        let (pmaj, pmin, _) = parse_version_parts(plugin_declared);
        let (hmaj, hmin, _) = parse_version_parts(host);
        let (Some(pmaj), Some(pmin), Some(hmaj), Some(hmin)) = (pmaj, pmin, hmaj, hmin) else {
            return false;
        };
        if pmaj != hmaj {
            return false;
        }
        if hmaj == 0 {
            pmin == hmin
        } else {
            pmin <= hmin
        }
    }

    /// 计算某个目录的完整性校验和（对目录内所有文件内容做 FNV-1a）。
    pub fn checksum(dir: &Path) -> Result<u64, InstallError> {
        let mut hash = 0xcbf29ce484222325u64;
        let mut paths: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|e| InstallError::Io(e.to_string()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_file())
            .collect();
        paths.sort();
        for path in paths {
            let bytes = fs::read(&path).map_err(|e| InstallError::Io(e.to_string()))?;
            for b in bytes {
                hash ^= b as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
        }
        Ok(hash)
    }

    /// 安装插件：把 `source_dir` 复制到 `plugins/<plugin_id>`，并记录。
    pub fn install(
        &self,
        manifest: &AstraManifest,
        source_dir: &Path,
    ) -> Result<InstalledPlugin, InstallError> {
        self.check_manifest(manifest)?;
        let mut db = self.read_db()?;
        if db.plugins.contains_key(&manifest.id) {
            return Err(InstallError::AlreadyInstalled(manifest.id.clone()));
        }
        let target = self.plugins_dir().join(&manifest.id);
        copy_dir_recursive(source_dir, &target)?;
        let checksum = Self::checksum(&target)?;
        let record = InstalledPlugin {
            plugin_id: manifest.id.clone(),
            version: manifest.version.clone(),
            install_path: target.to_string_lossy().to_string(),
            checksum,
            needs_permission_review: false,
        };
        db.plugins.insert(manifest.id.clone(), record.clone());
        self.write_db(&db)?;
        Ok(record)
    }

    /// 校验已安装插件的完整性。
    pub fn verify(&self, plugin_id: &str) -> Result<(), InstallError> {
        let db = self.read_db()?;
        let record = db
            .plugins
            .get(plugin_id)
            .ok_or_else(|| InstallError::NotInstalled(plugin_id.to_string()))?;
        let actual = Self::checksum(Path::new(&record.install_path))?;
        if actual != record.checksum {
            return Err(InstallError::IntegrityMismatch {
                plugin_id: plugin_id.to_string(),
                expected: record.checksum,
                actual,
            });
        }
        Ok(())
    }

    /// 卸载插件：删除安装目录并移除记录。
    pub fn uninstall(&self, plugin_id: &str) -> Result<(), InstallError> {
        let mut db = self.read_db()?;
        let record = db
            .plugins
            .remove(plugin_id)
            .ok_or_else(|| InstallError::NotInstalled(plugin_id.to_string()))?;
        let _ = fs::remove_dir_all(Path::new(&record.install_path));
        // 卸载后数据保留策略：插件数据目录由 astra-storage 管理，不在此处删除。
        self.write_db(&db)
    }

    /// 升级插件：备份旧目录 → 安装新版本 → 标记权限重新审查。
    pub fn upgrade(
        &self,
        manifest: &AstraManifest,
        source_dir: &Path,
    ) -> Result<InstalledPlugin, InstallError> {
        self.check_manifest(manifest)?;
        let mut db = self.read_db()?;
        let old = db
            .plugins
            .get(&manifest.id)
            .ok_or_else(|| InstallError::NotInstalled(manifest.id.clone()))?
            .clone();
        let old_version =
            PluginVersion::parse(&old.version).map_err(|e| InstallError::Io(e.to_string()))?;
        let new_version =
            PluginVersion::parse(&manifest.version).map_err(|e| InstallError::Io(e.to_string()))?;
        if new_version <= old_version {
            return Err(InstallError::Io(
                "upgrade version must be newer".to_string(),
            ));
        }

        // 备份旧版本以便回滚。
        let backup = self
            .backups_dir()
            .join(format!("{}-{}", manifest.id, old.version));
        fs::create_dir_all(backup.parent().unwrap())
            .map_err(|e| InstallError::Io(e.to_string()))?;
        copy_dir_recursive(Path::new(&old.install_path), &backup)?;

        // 覆盖安装。
        let target = self.plugins_dir().join(&manifest.id);
        let _ = fs::remove_dir_all(&target);
        copy_dir_recursive(source_dir, &target)?;
        let checksum = Self::checksum(&target)?;
        let record = InstalledPlugin {
            plugin_id: manifest.id.clone(),
            version: manifest.version.clone(),
            install_path: target.to_string_lossy().to_string(),
            checksum,
            needs_permission_review: true,
        };
        db.plugins.insert(manifest.id.clone(), record.clone());
        self.write_db(&db)?;
        Ok(record)
    }

    /// 回滚到最近一次升级前的版本。
    pub fn rollback(&self, plugin_id: &str) -> Result<InstalledPlugin, InstallError> {
        let mut db = self.read_db()?;
        let current = db
            .plugins
            .get(plugin_id)
            .ok_or_else(|| InstallError::NotInstalled(plugin_id.to_string()))?
            .clone();
        // 找到备份目录（按版本排序取最近的）。
        let backups = self.backups_dir();
        let mut candidates: Vec<PathBuf> = fs::read_dir(&backups)
            .map_err(|e| InstallError::Io(e.to_string()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(&format!("{plugin_id}-")))
            })
            .collect();
        candidates.sort();
        let backup = candidates
            .pop()
            .ok_or_else(|| InstallError::Io("no backup to rollback to".to_string()))?;
        let target = Path::new(&current.install_path);
        let _ = fs::remove_dir_all(target);
        copy_dir_recursive(&backup, target)?;
        let checksum = Self::checksum(target)?;
        let version = backup
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_prefix(&format!("{plugin_id}-")))
            .unwrap_or("0.0.0")
            .to_string();
        let record = InstalledPlugin {
            plugin_id: plugin_id.to_string(),
            version,
            install_path: current.install_path.clone(),
            checksum,
            needs_permission_review: false,
        };
        db.plugins.insert(plugin_id.to_string(), record.clone());
        self.write_db(&db)?;
        Ok(record)
    }

    /// 查询已安装插件。
    pub fn installed(&self, plugin_id: &str) -> Option<InstalledPlugin> {
        self.read_db().ok()?.plugins.get(plugin_id).cloned()
    }

    /// 列出所有已安装插件。
    pub fn list(&self) -> Vec<InstalledPlugin> {
        let mut v: Vec<InstalledPlugin> = self
            .read_db()
            .map(|db| db.plugins.into_values().collect())
            .unwrap_or_default();
        v.sort_by(|a, b| a.plugin_id.cmp(&b.plugin_id));
        v
    }
}

/// 复制目录（递归，仅文件）。
fn copy_dir_recursive(from: &Path, to: &Path) -> Result<(), InstallError> {
    fs::create_dir_all(to).map_err(|e| InstallError::Io(e.to_string()))?;
    for entry in fs::read_dir(from).map_err(|e| InstallError::Io(e.to_string()))? {
        let entry = entry.map_err(|e| InstallError::Io(e.to_string()))?;
        let path = entry.path();
        if path.is_dir() {
            copy_dir_recursive(&path, &to.join(entry.file_name()))?;
        } else if path.is_file() {
            fs::copy(&path, to.join(entry.file_name()))
                .map_err(|e| InstallError::Io(e.to_string()))?;
        }
    }
    Ok(())
}

/// 解析版本前两段（忽略预发布后缀）。
fn parse_version_parts(s: &str) -> (Option<u32>, Option<u32>, Option<u32>) {
    let core = s.split('-').next().unwrap_or(s);
    let parts: Vec<&str> = core.split('.').collect();
    (
        parts.first().and_then(|p| p.parse().ok()),
        parts.get(1).and_then(|p| p.parse().ok()),
        parts.get(2).and_then(|p| p.parse().ok()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempRoot(PathBuf);
    impl TempRoot {
        fn new(tag: &str) -> Self {
            let seq = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!("astra-install-{tag}-{seq}"));
            let _ = fs::create_dir_all(&path);
            Self(path)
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

    fn manifest(version: &str) -> AstraManifest {
        AstraManifest {
            schema_version: 1,
            id: "com.astra.demo".to_string(),
            display_name: "Demo".to_string(),
            category: "utility".to_string(),
            plugin_type: "gpui-shell".to_string(),
            version: version.to_string(),
            astra_api: "0.1".to_string(),
            contributions: Default::default(),
            permissions: Vec::new(),
            dependencies: Default::default(),
        }
    }

    fn source_dir(root: &Path, content: &str) -> PathBuf {
        let dir = root.join("source");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("main.js"), content).unwrap();
        dir
    }

    #[test]
    fn manifest_compatibility_checks() {
        assert!(PluginInstaller::is_api_compatible("0.1", "0.1.0-p4"));
        assert!(!PluginInstaller::is_api_compatible("0.2", "0.1.0-p4"));
        assert!(!PluginInstaller::is_api_compatible("1.0", "0.1.0-p4"));
        assert!(!PluginInstaller::is_api_compatible("garbage", "0.1.0-p4"));
    }

    #[test]
    fn install_verify_uninstall() {
        let tmp = TempRoot::new("install");
        let installer = PluginInstaller::new(tmp.path());
        let src = source_dir(tmp.path(), "console.log('v1');");
        let rec = installer
            .install(&manifest("1.0.0"), &src)
            .expect("install");
        assert_eq!(rec.plugin_id, "com.astra.demo");
        assert!(!rec.needs_permission_review);
        installer.verify("com.astra.demo").expect("verify");
        assert!(installer.installed("com.astra.demo").is_some());
        assert_eq!(installer.list().len(), 1);
        installer.uninstall("com.astra.demo").expect("uninstall");
        assert!(installer.installed("com.astra.demo").is_none());
    }

    #[test]
    fn duplicate_install_rejected() {
        let tmp = TempRoot::new("dup");
        let installer = PluginInstaller::new(tmp.path());
        let src = source_dir(tmp.path(), "v1");
        installer.install(&manifest("1.0.0"), &src).unwrap();
        assert!(matches!(
            installer.install(&manifest("1.0.0"), &src),
            Err(InstallError::AlreadyInstalled(_))
        ));
    }

    #[test]
    fn integrity_mismatch_detected() {
        let tmp = TempRoot::new("integrity");
        let installer = PluginInstaller::new(tmp.path());
        let src = source_dir(tmp.path(), "original");
        installer.install(&manifest("1.0.0"), &src).unwrap();
        let installed_path = installer.installed("com.astra.demo").unwrap().install_path;
        fs::write(Path::new(&installed_path).join("main.js"), "tampered").unwrap();
        assert!(matches!(
            installer.verify("com.astra.demo"),
            Err(InstallError::IntegrityMismatch { .. })
        ));
    }

    #[test]
    fn upgrade_then_rollback() {
        let tmp = TempRoot::new("upgrade");
        let installer = PluginInstaller::new(tmp.path());
        let src1 = source_dir(tmp.path(), "v1");
        installer.install(&manifest("1.0.0"), &src1).unwrap();
        let src2 = tmp.path().join("source2");
        fs::create_dir_all(&src2).unwrap();
        fs::write(src2.join("main.js"), "v2").unwrap();
        let upgraded = installer
            .upgrade(&manifest("2.0.0"), &src2)
            .expect("upgrade");
        assert_eq!(upgraded.version, "2.0.0");
        assert!(upgraded.needs_permission_review);
        installer.verify("com.astra.demo").expect("verify upgraded");
        let rolled = installer.rollback("com.astra.demo").expect("rollback");
        assert_eq!(rolled.version, "1.0.0");
        assert!(!rolled.needs_permission_review);
        installer
            .verify("com.astra.demo")
            .expect("verify rolled back");
    }

    #[test]
    fn invalid_manifest_rejected() {
        let tmp = TempRoot::new("invalid");
        let installer = PluginInstaller::new(tmp.path());
        let mut m = manifest("1.0.0");
        m.id = "BadID".to_string();
        let src = source_dir(tmp.path(), "v1");
        assert!(matches!(
            installer.install(&m, &src),
            Err(InstallError::InvalidManifest(_))
        ));
    }

    #[test]
    fn malicious_manifest_ids_are_rejected() {
        let tmp = TempRoot::new("malicious");
        let installer = PluginInstaller::new(tmp.path());
        let src = source_dir(tmp.path(), "v1");
        for bad in [
            "../../etc/passwd",
            "com.astra..foo",
            "com.astra/../../x",
            "com.astra.foo\nmalicious",
        ] {
            let mut m = manifest("1.0.0");
            m.id = bad.to_string();
            assert!(
                matches!(
                    installer.install(&m, &src),
                    Err(InstallError::InvalidManifest(_))
                ),
                "bad id should be rejected: {bad}"
            );
        }
    }

    #[test]
    fn plugin_id_cannot_escape_install_root() {
        let tmp = TempRoot::new("escape");
        let installer = PluginInstaller::new(tmp.path());
        let src = source_dir(tmp.path(), "v1");
        let mut m = manifest("1.0.0");
        // 即便绕过 manifest 校验，包含路径分隔符的 ID 也不应落到根目录之外。
        m.id = "..".to_string();
        let result = installer.install(&m, &src);
        assert!(result.is_err(), "path-traversal-like id must be rejected");
    }
}
