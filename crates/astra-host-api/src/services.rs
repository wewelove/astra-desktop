//! Host API 服务契约与资源控制（P4-04、P4-06）。
//!
//! - [`CommandExecutor`]：命令执行抽象，由上层 Adapter 用 `astra-command` 实现注入。
//!   `astra-host-api` 不依赖 `astra-command`，保持单向依赖。
//! - [`CallLimiter`]：按插件+API 限制单位时间调用次数（重复调用限制，P4-06）。
//! - 参数校验辅助：严格提取字符串/JSON 参数，非法参数返回 `invalid_argument`。

use crate::{HostError, HostErrorCode};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// 命令执行契约（由 Adapter 注入真实 `astra-command` 实现）。
pub trait CommandExecutor: Send + Sync {
    /// 执行指定名称的命令，参数为纯 JSON 对象。
    fn execute(&self, name: &str, args: &Value) -> Result<Value, HostError>;
}

/// 默认调用频率限制：每 1 秒最多 60 次（每插件+API）。
pub const DEFAULT_MAX_CALLS_PER_WINDOW: u32 = 60;
/// 默认时间窗口。
pub const DEFAULT_CALL_WINDOW: Duration = Duration::from_secs(1);

/// 调用频率限制器（P4-06）：按 (plugin_id, api) 统计单位时间调用次数。
#[derive(Debug)]
pub struct CallLimiter {
    state: Mutex<HashMap<(String, String), (Instant, u32)>>,
    max_calls: u32,
    window: Duration,
}

impl Default for CallLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl CallLimiter {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(HashMap::new()),
            max_calls: DEFAULT_MAX_CALLS_PER_WINDOW,
            window: DEFAULT_CALL_WINDOW,
        }
    }

    pub fn with_limit(max_calls: u32, window: Duration) -> Self {
        Self {
            state: Mutex::new(HashMap::new()),
            max_calls,
            window,
        }
    }

    /// 记录一次调用；超过限制返回 `invalid_argument` 错误（调用方应拒绝执行）。
    pub fn check_and_record(&self, plugin_id: &str, api: &str) -> Result<(), HostError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| HostError::new(HostErrorCode::Internal, "call limiter lock poisoned"))?;
        let key = (plugin_id.to_string(), api.to_string());
        let now = Instant::now();
        let entry = guard.entry(key).or_insert((now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        if entry.1 >= self.max_calls {
            return Err(HostError::new(
                HostErrorCode::InvalidArgument,
                format!("too many calls to {api}"),
            ));
        }
        entry.1 += 1;
        Ok(())
    }
}

/// 从 JSON 对象参数中严格读取字符串字段。
///
/// 缺失或类型不符返回 `invalid_argument`（P4-06 参数错误处理）。
pub fn require_string(args: &Value, field: &str) -> Result<String, HostError> {
    args.get(field)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| {
            HostError::new(
                HostErrorCode::InvalidArgument,
                format!("missing or invalid string parameter: {field}"),
            )
        })
}

/// 从 JSON 对象参数中读取可选 JSON 值；缺失时返回 `Value::Null`。
pub fn optional_value(args: &Value, field: &str) -> Value {
    args.get(field).cloned().unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_string_ok() {
        let args = serde_json::json!({ "name": "workspace.open" });
        assert_eq!(require_string(&args, "name").unwrap(), "workspace.open");
    }

    #[test]
    fn require_string_rejects_missing_and_wrong_type() {
        let args = serde_json::json!({ "name": 42 });
        assert!(matches!(
            require_string(&args, "name").unwrap_err().code,
            HostErrorCode::InvalidArgument
        ));
        assert!(require_string(&args, "missing").is_err());
    }

    #[test]
    fn optional_value_defaults_to_null() {
        let args = serde_json::json!({ "a": 1 });
        assert_eq!(optional_value(&args, "b"), Value::Null);
        assert_eq!(optional_value(&args, "a"), serde_json::json!(1));
    }

    #[test]
    fn call_limiter_enforces_limit() {
        let limiter = CallLimiter::with_limit(2, Duration::from_secs(60));
        limiter
            .check_and_record("com.astra.a", "command.execute")
            .unwrap();
        limiter
            .check_and_record("com.astra.a", "command.execute")
            .unwrap();
        let err = limiter
            .check_and_record("com.astra.a", "command.execute")
            .unwrap_err();
        assert!(matches!(err.code, HostErrorCode::InvalidArgument));
    }

    #[test]
    fn call_limiter_isolated_per_plugin_and_api() {
        let limiter = CallLimiter::with_limit(1, Duration::from_secs(60));
        limiter.check_and_record("com.astra.a", "api").unwrap();
        limiter.check_and_record("com.astra.b", "api").unwrap();
        limiter.check_and_record("com.astra.a", "other").unwrap();
    }
}
