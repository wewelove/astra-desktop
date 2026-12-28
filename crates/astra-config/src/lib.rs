//! Astra Desktop 配置系统。
//!
//! 负责配置模型的定义、加载、校验、版本管理、迁移、保存与损坏恢复。
//! 使用 JSON 作为持久化格式（serde），错误统一通过 `astra-core` 的
//! [`AstraError`] 返回。本模块不依赖 UI、平台 API 或存储实现（§1.3）。

use std::fs;
use std::path::{Path, PathBuf};

use astra_core::{AstraError, ErrorCategory, ErrorCode};
use serde::{Deserialize, Serialize};

/// 当前配置文件版本。
pub const CURRENT_VERSION: u32 = 1;

/// 旧版配置（无 `version` 字段或 `version = 0`）被视为此版本并迁移。
const LEGACY_VERSION: u64 = 0;

fn config_error(
    number: u16,
    user_message: impl Into<String>,
    diagnostic: impl Into<String>,
) -> AstraError {
    AstraError::new(
        ErrorCode::new(ErrorCategory::Configuration, number),
        user_message,
        diagnostic,
    )
}

fn io_error(number: u16, err: std::io::Error, user_message: impl Into<String>) -> AstraError {
    AstraError::from_io(
        ErrorCode::new(ErrorCategory::Configuration, number),
        err,
        user_message,
    )
}

/// 外观模式配置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// 跟随系统。
    #[default]
    System,
    /// 浅色。
    Light,
    /// 深色。
    Dark,
}

/// Astra 配置模型。
///
/// 字段私有，通过 [`Default::default`] 与 `with_*` builder 构造，读取用访问器。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AstraConfig {
    version: u32,
    appearance: Appearance,
    language: String,
}

impl Default for AstraConfig {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            appearance: Appearance::System,
            language: "zh-CN".to_owned(),
        }
    }
}

impl AstraConfig {
    /// 返回配置版本。
    pub fn version(&self) -> u32 {
        self.version
    }

    /// 返回外观模式。
    pub fn appearance(&self) -> Appearance {
        self.appearance
    }

    /// 返回语言标签（BCP-47）。
    pub fn language(&self) -> &str {
        &self.language
    }

    /// 设置外观模式。
    pub fn with_appearance(mut self, appearance: Appearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// 设置语言标签。
    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = language.into();
        self
    }

    /// 校验配置内容。
    ///
    /// 检查版本范围与必填字段。返回的错误包含用户可见信息与诊断信息。
    pub fn validate(&self) -> Result<(), AstraError> {
        if self.version == 0 {
            return Err(config_error(2, "配置文件版本无效", "version is 0"));
        }
        if self.version > CURRENT_VERSION {
            return Err(config_error(
                4,
                "配置文件版本过新",
                format!("version={} > {CURRENT_VERSION}", self.version),
            ));
        }
        if self.language.trim().is_empty() {
            return Err(config_error(3, "语言配置不能为空", "language is empty"));
        }
        Ok(())
    }
}

/// 将反序列化后的 JSON 值解码为配置，并执行必要的版本迁移。
fn decode(value: &serde_json::Value) -> Result<AstraConfig, AstraError> {
    let raw_version = value
        .get("version")
        .and_then(|v| v.as_u64())
        .unwrap_or(LEGACY_VERSION);

    if raw_version == LEGACY_VERSION {
        // 旧格式（无版本字段）迁移到当前版本：缺失字段用默认值补齐。
        let mut config = AstraConfig::default();
        if let Some(appearance) = value.get("appearance").and_then(|v| v.as_str()) {
            config.appearance = match appearance {
                "light" => Appearance::Light,
                "dark" => Appearance::Dark,
                _ => Appearance::System,
            };
        }
        if let Some(language) = value.get("language").and_then(|v| v.as_str()) {
            config.language = language.to_owned();
        }
        config.version = CURRENT_VERSION;
        return Ok(config);
    }

    if raw_version == u64::from(CURRENT_VERSION) {
        return serde_json::from_value(value.clone())
            .map_err(|e| config_error(1, "配置文件内容无效", e.to_string()));
    }

    Err(config_error(
        4,
        "配置文件版本过新",
        format!("version={raw_version} > {CURRENT_VERSION}"),
    ))
}

/// 从文件加载配置。
///
/// 文件不存在或内容损坏时返回错误；调用方可用 [`load_or_default`] 做损坏恢复。
pub fn load(path: &Path) -> Result<AstraConfig, AstraError> {
    let text = fs::read_to_string(path).map_err(|e| io_error(5, e, "无法读取配置文件"))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| config_error(1, "配置文件格式错误", e.to_string()))?;
    let config = decode(&value)?;
    config.validate()?;
    Ok(config)
}

/// 保存配置到文件（自动创建父目录，格式为人可读的 JSON）。
pub fn save(config: &AstraConfig, path: &Path) -> Result<(), AstraError> {
    config.validate()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| io_error(6, e, "无法创建配置目录"))?;
    }
    let text = serde_json::to_string_pretty(config)
        .map_err(|e| config_error(7, "无法生成配置内容", e.to_string()))?;
    fs::write(path, text).map_err(|e| io_error(8, e, "无法保存配置文件"))?;
    Ok(())
}

/// 配置加载结果。
#[derive(Debug)]
pub enum LoadOutcome {
    /// 成功加载。
    Loaded(AstraConfig),
    /// 加载或校验失败，已回退到默认配置。
    Recovered {
        /// 回退后的默认配置。
        config: AstraConfig,
        /// 导致回退的错误（供诊断导出）。
        error: AstraError,
        /// 损坏文件的备份路径（若原文件存在且备份成功）。
        backup: Option<PathBuf>,
    },
}

/// 加载配置；若文件损坏则备份原文件并返回默认配置。
///
/// 损坏恢复的策略：不因配置文件损坏而阻止应用启动，保留现场供诊断。
pub fn load_or_default(path: &Path) -> LoadOutcome {
    match load(path) {
        Ok(config) => LoadOutcome::Loaded(config),
        Err(error) => {
            let backup = if path.exists() {
                let backup_path = path.with_extension("corrupt.json");
                fs::copy(path, &backup_path).ok().map(|_| backup_path)
            } else {
                None
            };
            LoadOutcome::Recovered {
                config: AstraConfig::default(),
                error,
                backup,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use astra_core::new_id;

    use super::*;

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    /// 临时配置文件，Drop 时自动清理。
    struct TempFile(PathBuf);

    impl TempFile {
        fn new(tag: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let name = format!("astra-config-{}-{seq}-{tag}.json", new_id().as_u64());
            Self(std::env::temp_dir().join(name))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
            let backup = self.0.with_extension("corrupt.json");
            let _ = fs::remove_file(backup);
        }
    }

    #[test]
    fn default_config_is_valid() {
        let config = AstraConfig::default();
        assert!(config.validate().is_ok());
        assert_eq!(config.version(), CURRENT_VERSION);
        assert_eq!(config.appearance(), Appearance::System);
        assert_eq!(config.language(), "zh-CN");
    }

    #[test]
    fn save_and_load_roundtrip() {
        let file = TempFile::new("roundtrip");
        let config = AstraConfig::default()
            .with_appearance(Appearance::Dark)
            .with_language("en");
        save(&config, file.path()).expect("save config");
        let loaded = load(file.path()).expect("load config");
        assert_eq!(loaded, config);
    }

    #[test]
    fn validate_rejects_empty_language() {
        let config = AstraConfig::default().with_language("");
        let err = config.validate().expect_err("empty language must fail");
        assert_eq!(err.code().number(), 3);
    }

    #[test]
    fn migrates_legacy_config_without_version() {
        let file = TempFile::new("legacy");
        fs::write(file.path(), r#"{"appearance":"dark","language":"en"}"#)
            .expect("write legacy config");
        let config = load(file.path()).expect("migrate legacy config");
        assert_eq!(config.version(), CURRENT_VERSION);
        assert_eq!(config.appearance(), Appearance::Dark);
        assert_eq!(config.language(), "en");
    }

    #[test]
    fn rejects_future_version() {
        let file = TempFile::new("future");
        fs::write(file.path(), r#"{"version":99,"language":"en"}"#).expect("write future config");
        let err = load(file.path()).expect_err("future version must fail");
        assert_eq!(err.code().number(), 4);
    }

    #[test]
    fn corrupt_file_recovers_to_default_with_backup() {
        let file = TempFile::new("corrupt");
        fs::write(file.path(), "this is not json").expect("write corrupt config");
        match load_or_default(file.path()) {
            LoadOutcome::Recovered {
                config,
                error,
                backup,
            } => {
                assert_eq!(config, AstraConfig::default());
                assert_eq!(error.code().number(), 1);
                assert!(backup.is_some());
            }
            LoadOutcome::Loaded(_) => panic!("corrupt file must not load successfully"),
        }
    }

    #[test]
    fn missing_file_reports_error_without_backup() {
        let file = TempFile::new("missing");
        match load_or_default(file.path()) {
            LoadOutcome::Recovered { backup, .. } => assert!(backup.is_none()),
            LoadOutcome::Loaded(_) => panic!("missing file must not load"),
        }
    }
}
