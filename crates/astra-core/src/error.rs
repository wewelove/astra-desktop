//! 基础错误体系。
//!
//! 提供跨模块统一错误类型 [`AstraError`]，包含错误分类、错误码、错误上下文、
//! 错误来源与可恢复性标记，并严格分离**用户可见信息**与**内部诊断信息**。
//! 本模块不依赖 GPUI 或平台 API（`实施规划.md` §1.3）。

use std::error::Error;
use std::fmt;

/// 错误分类。
///
/// 用于区分错误所属子系统，并决定错误码的短码前缀。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorCategory {
    /// 配置加载、校验或迁移错误。
    Configuration,
    /// 存储读写或迁移错误。
    Storage,
    /// 插件发现、加载或执行错误。
    Plugin,
    /// 工作区模型或持久化错误。
    Workspace,
    /// 平台服务抽象层错误。
    Platform,
    /// 通用 I/O 错误。
    Io,
    /// 输入校验错误。
    Validation,
    /// 日志与诊断系统错误。
    Diagnostics,
    /// 事件系统错误。
    Event,
    /// 命令系统错误。
    Command,
    /// 内部不可预期错误。
    Internal,
}

impl ErrorCategory {
    /// 该分类的错误码短码（如 `"CFG"`）。
    pub const fn code(self) -> &'static str {
        match self {
            Self::Configuration => "CFG",
            Self::Storage => "STO",
            Self::Plugin => "PLG",
            Self::Workspace => "WSP",
            Self::Platform => "PLT",
            Self::Io => "IO",
            Self::Validation => "VAL",
            Self::Diagnostics => "DIA",
            Self::Event => "EVT",
            Self::Command => "CMD",
            Self::Internal => "INT",
        }
    }
}

/// 错误码：分类短码 + 分类内四位编号。
///
/// 显示形如 `CFG-0001`。同一分类内编号由各模块自行约定。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ErrorCode {
    category: ErrorCategory,
    number: u16,
}

impl ErrorCode {
    /// 构造一个错误码。
    pub const fn new(category: ErrorCategory, number: u16) -> Self {
        Self { category, number }
    }

    /// 返回该错误码的分类。
    pub const fn category(self) -> ErrorCategory {
        self.category
    }

    /// 返回该错误码的分类内编号。
    pub const fn number(self) -> u16 {
        self.number
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{:04}", self.category.code(), self.number)
    }
}

/// 错误可恢复性标记。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recoverability {
    /// 可恢复：调用方可重试、降级或跳过该操作。
    Recoverable,
    /// 致命：当前操作无法继续，通常需要终止流程或重置状态。
    Fatal,
}

/// Astra 统一错误类型。
///
/// 字段均为私有，通过构造器与读取方法访问。用户可见信息 [`AstraError::user_message`]
/// 与内部诊断信息 [`AstraError::diagnostic`] 分离：`Display` 只输出前者，
/// 后者供日志与诊断导出使用（P1-05）。
#[derive(Debug)]
pub struct AstraError {
    code: ErrorCode,
    recoverability: Recoverability,
    user_message: String,
    diagnostic: String,
    context: Vec<(String, String)>,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl AstraError {
    /// 构造一个错误。
    ///
    /// 默认可恢复性为 [`Recoverability::Fatal`]，需显式调用
    /// [`AstraError::recoverable`] 标记为可恢复。
    pub fn new(
        code: ErrorCode,
        user_message: impl Into<String>,
        diagnostic: impl Into<String>,
    ) -> Self {
        Self {
            code,
            recoverability: Recoverability::Fatal,
            user_message: user_message.into(),
            diagnostic: diagnostic.into(),
            context: Vec::new(),
            source: None,
        }
    }

    /// 将错误标记为可恢复。
    pub fn recoverable(mut self) -> Self {
        self.recoverability = Recoverability::Recoverable;
        self
    }

    /// 追加一条错误上下文（键值对）。
    pub fn with_context(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.context.push((key.into(), value.into()));
        self
    }

    /// 设置底层错误来源，供 `std::error::Error::source` 读取。
    pub fn with_source<E>(mut self, source: E) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        self.source = Some(Box::new(source));
        self
    }

    /// 从一个 I/O 错误构造可恢复的 `AstraError`。
    pub fn from_io(code: ErrorCode, err: std::io::Error, user_message: impl Into<String>) -> Self {
        let diagnostic = err.to_string();
        Self::new(code, user_message, diagnostic)
            .recoverable()
            .with_source(err)
    }

    /// 返回错误码。
    pub fn code(&self) -> ErrorCode {
        self.code
    }

    /// 返回可恢复性标记。
    pub fn recoverability(&self) -> Recoverability {
        self.recoverability
    }

    /// 返回用户可见信息（可安全展示给终端用户）。
    pub fn user_message(&self) -> &str {
        &self.user_message
    }

    /// 返回内部诊断信息（仅供日志/诊断导出，不展示给用户）。
    pub fn diagnostic(&self) -> &str {
        &self.diagnostic
    }

    /// 返回错误上下文键值对列表。
    pub fn context(&self) -> &[(String, String)] {
        &self.context
    }
}

impl fmt::Display for AstraError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 用户可见信息 + 错误码；不含内部诊断与上下文细节。
        write!(f, "[{}] {}", self.code, self.user_message)
    }
}

impl Error for AstraError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_ref()
            .map(|source| source.as_ref() as &(dyn Error + 'static))
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    fn sample_code() -> ErrorCode {
        ErrorCode::new(ErrorCategory::Configuration, 1)
    }

    #[test]
    fn error_code_formats_as_category_and_number() {
        assert_eq!(sample_code().to_string(), "CFG-0001");
        assert_eq!(sample_code().category(), ErrorCategory::Configuration);
        assert_eq!(sample_code().number(), 1);
    }

    #[test]
    fn display_excludes_internal_diagnostic() {
        let err = AstraError::new(sample_code(), "无法加载配置", "parse failed at line 42");
        let shown = err.to_string();
        assert!(shown.contains("无法加载配置"));
        assert!(shown.contains("CFG-0001"));
        assert!(!shown.contains("parse failed"));
    }

    #[test]
    fn user_message_and_diagnostic_are_separate() {
        let err = AstraError::new(sample_code(), "用户可见", "内部诊断");
        assert_eq!(err.user_message(), "用户可见");
        assert_eq!(err.diagnostic(), "内部诊断");
    }

    #[test]
    fn default_is_fatal_and_can_be_marked_recoverable() {
        let fatal = AstraError::new(sample_code(), "m", "d");
        assert_eq!(fatal.recoverability(), Recoverability::Fatal);
        let recoverable = fatal.recoverable();
        assert_eq!(recoverable.recoverability(), Recoverability::Recoverable);
    }

    #[test]
    fn context_is_recorded() {
        let err = AstraError::new(sample_code(), "m", "d")
            .with_context("path", "settings.toml")
            .with_context("line", "42");
        assert_eq!(err.context().len(), 2);
        assert_eq!(err.context()[0], ("path".into(), "settings.toml".into()));
    }

    #[test]
    fn io_error_becomes_recoverable_with_source() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "missing file");
        let err = AstraError::from_io(sample_code(), io_err, "文件不存在");
        assert_eq!(err.recoverability(), Recoverability::Recoverable);
        assert!(Error::source(&err).is_some());
    }
}
