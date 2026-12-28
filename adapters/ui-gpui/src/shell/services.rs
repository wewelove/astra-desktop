//! Host API 真实服务接入（P4-04、P4-05）。
//!
//! 本模块把 P1 已完成的核心 crate（`astra-command`、`astra-storage`）包装为
//! `astra-host-api` 定义的 trait 对象，由 `ui-gpui` 在注册 HostModule 时注入。
//! 遵循单向依赖：`ui-gpui` → `astra-host-api` → 核心 crate；核心 crate 不依赖 UI。

use astra_host_api::{HostError, HostErrorCode};
use astra_storage::{StorageDir, StorageRoot};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

/// 基于文件系统的插件私有存储（P4-05）。
///
/// 每个插件有独立子目录 `<root>/plugins/<plugin_id>/store.json`，按 key 读写 JSON。
/// 访问按 `plugin_id` 隔离；数据大小限制由 `astra-host-api` 的 trait 默认上限控制，
/// 这里额外在写入前检查序列化字节数。
#[derive(Debug)]
pub struct FileSystemPluginStorage {
    root: StorageRoot,
    max_value_bytes: usize,
}

impl FileSystemPluginStorage {
    /// 用指定 Astra 存储根目录构造插件私有存储。
    pub fn new(root: StorageRoot) -> Self {
        Self {
            root,
            max_value_bytes: astra_host_api::storage::DEFAULT_MAX_VALUE_BYTES,
        }
    }

    fn store_path(&self, plugin_id: &str) -> PathBuf {
        self.root
            .dir_path(StorageDir::PluginData)
            .join(plugin_id)
            .join("store.json")
    }

    fn read_map(&self, plugin_id: &str) -> HashMap<String, Value> {
        let path = self.store_path(plugin_id);
        let Ok(text) = std::fs::read_to_string(path) else {
            return HashMap::new();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn write_map(&self, plugin_id: &str, map: &HashMap<String, Value>) -> Result<(), HostError> {
        let path = self.store_path(plugin_id);
        let dir = path.parent().ok_or_else(|| {
            HostError::new(HostErrorCode::Internal, "invalid plugin storage path")
        })?;
        std::fs::create_dir_all(dir).map_err(|e| {
            HostError::new(
                HostErrorCode::Internal,
                format!("cannot create plugin storage dir: {e}"),
            )
        })?;
        let text = serde_json::to_string_pretty(map).map_err(|e| {
            HostError::new(
                HostErrorCode::Internal,
                format!("cannot serialize storage: {e}"),
            )
        })?;
        std::fs::write(path, text).map_err(|e| {
            HostError::new(
                HostErrorCode::Internal,
                format!("cannot write plugin storage: {e}"),
            )
        })
    }
}

impl astra_host_api::PluginStorage for FileSystemPluginStorage {
    fn get(&self, plugin_id: &str, key: &str) -> Option<Value> {
        self.read_map(plugin_id).get(key).cloned()
    }

    fn set(&self, plugin_id: &str, key: &str, value: &Value) -> Result<(), HostError> {
        let bytes = serde_json::to_string(value)
            .map(|s| s.len())
            .unwrap_or(usize::MAX);
        if bytes > self.max_value_bytes {
            return Err(HostError::new(
                HostErrorCode::InvalidArgument,
                format!("storage value too large ({bytes} bytes)"),
            ));
        }
        let mut map = self.read_map(plugin_id);
        map.insert(key.to_string(), value.clone());
        self.write_map(plugin_id, &map)
    }

    fn max_value_bytes(&self) -> usize {
        self.max_value_bytes
    }
}

/// 基于 `astra-command::CommandRegistry` 的命令执行器（P4-04）。
pub struct AstraCommandExecutor {
    registry: astra_command::CommandRegistry,
}

impl AstraCommandExecutor {
    /// 用指定命令注册表构造执行器。
    pub fn new(registry: astra_command::CommandRegistry) -> Self {
        Self { registry }
    }
}

impl astra_host_api::CommandExecutor for AstraCommandExecutor {
    fn execute(&self, name: &str, args: &Value) -> Result<Value, HostError> {
        use astra_command::{CommandArguments, CommandId, CommandValue};

        let mut cmd_args = CommandArguments::new();
        if let Some(obj) = args.as_object() {
            for (key, value) in obj {
                let converted = match value {
                    Value::String(s) => Some(CommandValue::String(s.clone())),
                    Value::Number(n) => n.as_f64().map(CommandValue::Number),
                    Value::Bool(b) => Some(CommandValue::Bool(*b)),
                    _ => None,
                };
                if let Some(v) = converted {
                    cmd_args = with_value(cmd_args, key, v);
                }
            }
        }

        match self.registry.execute(&CommandId::new(name), &cmd_args) {
            Ok(astra_command::CommandOutput::None) => Ok(Value::Null),
            Ok(astra_command::CommandOutput::Text(s)) => Ok(Value::String(s)),
            Ok(astra_command::CommandOutput::Bool(b)) => Ok(Value::Bool(b)),
            Ok(astra_command::CommandOutput::Number(n)) => Ok(serde_json::json!(n)),
            Err(err) => Err(HostError::new(
                HostErrorCode::NotFound,
                err.user_message().to_string(),
            )),
        }
    }
}

/// 辅助：把单个 `CommandValue` 插入 `CommandArguments`。
fn with_value(
    args: astra_command::CommandArguments,
    key: &str,
    value: astra_command::CommandValue,
) -> astra_command::CommandArguments {
    use astra_command::CommandValue;
    match value {
        CommandValue::String(s) => args.with_string(key, s),
        CommandValue::Number(n) => args.with_number(key, n),
        CommandValue::Bool(b) => args.with_bool(key, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astra_host_api::{CommandExecutor, PluginStorage};

    #[test]
    fn filesystem_storage_roundtrip_and_isolation() {
        let dir = std::env::temp_dir().join(format!(
            "astra-host-storage-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = StorageRoot::new(&dir);
        let storage = FileSystemPluginStorage::new(root);

        storage
            .set("com.astra.a", "k", &serde_json::json!({"v": 1}))
            .expect("set a");
        storage
            .set("com.astra.b", "k", &serde_json::json!({"v": 2}))
            .expect("set b");
        assert_eq!(
            storage.get("com.astra.a", "k"),
            Some(serde_json::json!({"v": 1}))
        );
        assert_eq!(
            storage.get("com.astra.b", "k"),
            Some(serde_json::json!({"v": 2}))
        );
        assert_eq!(storage.get("com.astra.c", "k"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn command_executor_returns_text() {
        use astra_command::{CommandDefinition, CommandId};
        let mut registry = astra_command::CommandRegistry::new();
        registry
            .register(
                CommandDefinition::new(CommandId::new("test.echo")),
                Box::new(|args| {
                    let value = match args.get("text") {
                        Some(astra_command::CommandValue::String(s)) => s.clone(),
                        _ => String::new(),
                    };
                    Ok(astra_command::CommandOutput::Text(value))
                }),
            )
            .expect("register");
        let executor = AstraCommandExecutor::new(registry);
        let result = executor
            .execute("test.echo", &serde_json::json!({"text": "hello"}))
            .expect("execute");
        assert_eq!(result, Value::String("hello".to_string()));
    }

    #[test]
    fn command_executor_unknown_command_is_host_error() {
        let executor = AstraCommandExecutor::new(astra_command::CommandRegistry::new());
        let err = executor
            .execute("does.not.exist", &serde_json::json!({}))
            .unwrap_err();
        assert_eq!(err.code, HostErrorCode::NotFound);
    }
}
