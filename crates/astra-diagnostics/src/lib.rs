//! Astra Desktop 诊断系统。
//!
//! 提供结构化日志（JSONL）、文件日志、日志轮转、错误追踪与诊断导出。
//! 关联字段遵循 `实施规划.md` §3.3 的统一约定，敏感数据在写入前脱敏。
//! 不依赖 GPUI / 平台 API（§1.3）。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use astra_core::{AstraError, ErrorCategory, ErrorCode};
use serde::{Deserialize, Serialize};

/// 主日志文件名。
const LOG_FILE: &str = "astra.log";
/// 默认单文件上限：1 MiB。
const DEFAULT_MAX_BYTES: u64 = 1024 * 1024;
/// 默认保留的轮转文件数。
const DEFAULT_MAX_ROTATIONS: usize = 3;

fn diag_error(
    number: u16,
    user_message: impl Into<String>,
    diagnostic: impl Into<String>,
) -> AstraError {
    AstraError::new(
        ErrorCode::new(ErrorCategory::Diagnostics, number),
        user_message,
        diagnostic,
    )
}

fn diag_io(number: u16, err: std::io::Error, user_message: impl Into<String>) -> AstraError {
    AstraError::from_io(
        ErrorCode::new(ErrorCategory::Diagnostics, number),
        err,
        user_message,
    )
}

/// 当前 Unix 时间戳（毫秒）。
fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// 对 `key=value` 形式的敏感字段值做脱敏（替换为 `***`）。
///
/// 敏感键：password、token、secret、api_key、authorization。
pub fn redact(text: &str) -> String {
    const SENSITIVE_KEYS: [&str; 5] = ["password", "token", "secret", "api_key", "authorization"];
    let mut result = text.to_owned();
    for key in SENSITIVE_KEYS {
        let needle = format!("{key}=");
        let mut from = 0;
        while from + needle.len() <= result.len() {
            let Some(relative) = result[from..].find(&needle) else {
                break;
            };
            let value_start = from + relative + needle.len();
            let value_end = result[value_start..]
                .find(char::is_whitespace)
                .map(|offset| value_start + offset)
                .unwrap_or(result.len());
            if value_end > value_start {
                result.replace_range(value_start..value_end, "***");
                from = value_start + 3;
            } else {
                from = value_end + 1;
            }
        }
    }
    result
}

/// 日志级别（可由小到大比较用于过滤）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// 追踪。
    Trace,
    /// 调试。
    Debug,
    /// 信息。
    Info,
    /// 警告。
    Warn,
    /// 错误。
    Error,
}

/// 结构化日志条目。
///
/// 字段对应规划 §3.3 的统一关联字段：timestamp、level、component、
/// operation、request_id、plugin_id、error_code、message；另含可选错误上下文。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    timestamp: u64,
    level: LogLevel,
    component: String,
    operation: Option<String>,
    request_id: Option<String>,
    plugin_id: Option<String>,
    error_code: Option<String>,
    message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    context: Vec<(String, String)>,
}

impl LogEntry {
    /// 构造一条日志条目（时间戳自动填充）。
    pub fn new(level: LogLevel, component: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            timestamp: now_millis(),
            level,
            component: component.into(),
            operation: None,
            request_id: None,
            plugin_id: None,
            error_code: None,
            message: message.into(),
            context: Vec::new(),
        }
    }

    /// 设置操作名。
    pub fn with_operation(mut self, operation: impl Into<String>) -> Self {
        self.operation = Some(operation.into());
        self
    }

    /// 设置请求 ID。
    pub fn with_request_id(mut self, request_id: impl Into<String>) -> Self {
        self.request_id = Some(request_id.into());
        self
    }

    /// 设置插件 ID。
    pub fn with_plugin_id(mut self, plugin_id: impl Into<String>) -> Self {
        self.plugin_id = Some(plugin_id.into());
        self
    }

    /// 设置错误码。
    pub fn with_error_code(mut self, error_code: impl Into<String>) -> Self {
        self.error_code = Some(error_code.into());
        self
    }

    /// 追加一条错误上下文。
    pub fn with_context(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.context.push((key.into(), value.into()));
        self
    }

    /// 返回日志级别。
    pub fn level(&self) -> LogLevel {
        self.level
    }

    /// 返回错误码（若有）。
    pub fn error_code(&self) -> Option<&str> {
        self.error_code.as_deref()
    }
}

/// 诊断系统：管理日志文件、轮转与导出。
#[derive(Debug)]
pub struct Diagnostics {
    log_dir: PathBuf,
    min_level: LogLevel,
    max_bytes: u64,
    max_rotations: usize,
}

impl Diagnostics {
    /// 在指定目录创建诊断系统（默认级别 Info、单文件 1 MiB、保留 3 个轮转）。
    pub fn new(log_dir: impl Into<PathBuf>) -> Self {
        Self {
            log_dir: log_dir.into(),
            min_level: LogLevel::Info,
            max_bytes: DEFAULT_MAX_BYTES,
            max_rotations: DEFAULT_MAX_ROTATIONS,
        }
    }

    /// 设置最低记录级别。
    pub fn with_min_level(mut self, level: LogLevel) -> Self {
        self.min_level = level;
        self
    }

    /// 设置单文件字节上限。
    pub fn with_max_bytes(mut self, max_bytes: u64) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    /// 设置保留的轮转文件数。
    pub fn with_max_rotations(mut self, max_rotations: usize) -> Self {
        self.max_rotations = max_rotations;
        self
    }

    /// 返回日志目录。
    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }

    /// 写入一条结构化日志（JSONL）。
    ///
    /// 低于最低级别时静默忽略；写入前对 message 做敏感信息脱敏。
    pub fn log(&self, mut entry: LogEntry) -> Result<(), AstraError> {
        if entry.level < self.min_level {
            return Ok(());
        }
        entry.message = redact(&entry.message);
        let line = serde_json::to_string(&entry)
            .map_err(|e| diag_error(1, "无法序列化日志", e.to_string()))?;

        fs::create_dir_all(&self.log_dir).map_err(|e| diag_io(2, e, "无法创建日志目录"))?;
        let path = self.log_dir.join(LOG_FILE);
        if fs::metadata(&path)
            .map(|meta| meta.len() + line.len() as u64 + 1 > self.max_bytes)
            .unwrap_or(false)
        {
            self.rotate()?;
        }

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| diag_io(3, e, "无法打开日志文件"))?;
        writeln!(file, "{line}").map_err(|e| diag_io(4, e, "无法写入日志"))?;
        Ok(())
    }

    /// 记录一个 `AstraError` 的诊断信息。
    ///
    /// 提取错误码、诊断信息与上下文；用户可见信息不写入日志正文（避免误导出给用户）。
    pub fn log_error(&self, component: &str, error: &AstraError) -> Result<(), AstraError> {
        let mut entry = LogEntry::new(LogLevel::Error, component, error.diagnostic())
            .with_error_code(error.code().to_string());
        for (key, value) in error.context() {
            entry = entry.with_context(key.clone(), value.clone());
        }
        self.log(entry)
    }

    /// 导出诊断包：按时间顺序合并当前日志与所有轮转日志。
    pub fn export(&self) -> Result<String, AstraError> {
        let mut output = String::new();
        for path in self.log_paths() {
            if !path.exists() {
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|e| diag_io(5, e, "无法读取诊断日志"))?;
            output.push_str(&text);
        }
        Ok(output)
    }

    /// 轮转日志文件：删除最旧文件，其余依次后移，当前文件变为 `.1`。
    fn rotate(&self) -> Result<(), AstraError> {
        let oldest = self.rotated_path(self.max_rotations);
        if oldest.exists() {
            fs::remove_file(&oldest).map_err(|e| diag_io(6, e, "无法删除最旧日志"))?;
        }
        if self.max_rotations > 1 {
            for index in (1..self.max_rotations).rev() {
                let source = self.rotated_path(index);
                if source.exists() {
                    let destination = self.rotated_path(index + 1);
                    fs::rename(&source, &destination).map_err(|e| diag_io(7, e, "无法轮转日志"))?;
                }
            }
        }
        let current = self.log_dir.join(LOG_FILE);
        if current.exists() {
            let destination = self.rotated_path(1);
            fs::rename(&current, &destination).map_err(|e| diag_io(8, e, "无法轮转当前日志"))?;
        }
        Ok(())
    }

    fn rotated_path(&self, index: usize) -> PathBuf {
        self.log_dir.join(format!("{LOG_FILE}.{index}"))
    }

    /// 当前日志与轮转日志的路径（ newest first ）。
    fn log_paths(&self) -> Vec<PathBuf> {
        let mut paths = vec![self.log_dir.join(LOG_FILE)];
        for index in (1..=self.max_rotations).rev() {
            paths.push(self.rotated_path(index));
        }
        paths
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use astra_core::{ErrorCode, new_id};

    use super::*;

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let name = format!("astra-diag-{}-{seq}-{tag}", new_id().as_u64());
            Self(std::env::temp_dir().join(name))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn log_entry_has_correlation_fields() {
        let entry = LogEntry::new(LogLevel::Warn, "config", "low disk")
            .with_operation("load")
            .with_request_id("r-1")
            .with_plugin_id("p-1")
            .with_error_code("CFG-0005");
        let json = serde_json::to_value(&entry).expect("serialize entry");
        let object = json.as_object().expect("object");
        for field in [
            "timestamp",
            "level",
            "component",
            "operation",
            "request_id",
            "plugin_id",
            "error_code",
            "message",
        ] {
            assert!(object.contains_key(field), "missing field: {field}");
        }
        assert_eq!(entry.error_code(), Some("CFG-0005"));
    }

    #[test]
    fn log_writes_jsonl_and_filters_by_level() {
        let dir = TempDir::new("jsonl");
        let diagnostics = Diagnostics::new(dir.path()).with_min_level(LogLevel::Info);
        diagnostics
            .log(LogEntry::new(LogLevel::Debug, "test", "filtered"))
            .expect("log debug");
        diagnostics
            .log(LogEntry::new(LogLevel::Info, "test", "kept"))
            .expect("log info");
        let text = fs::read_to_string(dir.path().join(LOG_FILE)).expect("read log");
        assert_eq!(text.lines().count(), 1);
        assert!(text.contains("kept"));
        assert!(!text.contains("filtered"));
    }

    #[test]
    fn redact_masks_sensitive_values() {
        let text = "token=abc123 user=bob password=hunter2";
        assert_eq!(redact(text), "token=*** user=bob password=***");
    }

    #[test]
    fn log_error_extracts_error_info() {
        let dir = TempDir::new("error");
        let diagnostics = Diagnostics::new(dir.path());
        let error = AstraError::new(
            ErrorCode::new(ErrorCategory::Storage, 9),
            "用户可见",
            "内部诊断细节",
        )
        .with_context("path", "data.db");
        diagnostics.log_error("storage", &error).expect("log error");
        let text = fs::read_to_string(dir.path().join(LOG_FILE)).expect("read log");
        assert!(text.contains("STO-0009"));
        assert!(text.contains("内部诊断细节"));
        assert!(!text.contains("用户可见"));
        assert!(text.contains("data.db"));
    }

    #[test]
    fn rotation_creates_numbered_files() {
        let dir = TempDir::new("rotate");
        let diagnostics = Diagnostics::new(dir.path())
            .with_max_bytes(1)
            .with_max_rotations(2);
        diagnostics
            .log(LogEntry::new(LogLevel::Info, "test", "first"))
            .expect("log first");
        diagnostics
            .log(LogEntry::new(LogLevel::Info, "test", "second"))
            .expect("log second");
        assert!(dir.path().join(format!("{LOG_FILE}.1")).exists());
    }

    #[test]
    fn export_merges_all_logs() {
        let dir = TempDir::new("export");
        let diagnostics = Diagnostics::new(dir.path());
        diagnostics
            .log(LogEntry::new(LogLevel::Info, "test", "alpha"))
            .expect("log alpha");
        let exported = diagnostics.export().expect("export");
        assert!(exported.contains("alpha"));
    }
}
