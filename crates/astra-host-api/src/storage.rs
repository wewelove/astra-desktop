//! 插件私有存储（P4-05）。
//!
//! 每个插件按 `plugin_id` 隔离数据；提供 Key/Value 读写、单值大小限制、
//! 访问隔离。实际文件系统目录由 `astra-storage` 的 `StorageDir::PluginData`
//! 提供（上层 Adapter 注入实现）；本模块定义契约与内存实现，便于独立单元测试
//! （不依赖 GPUI、不依赖平台 API）。
//!
//! 卸载后的数据保留策略：默认保留，由用户/管理员手动清理（本模块不删除数据）。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::{HostError, HostErrorCode};
use serde_json::Value;

/// 默认单值大小上限（字节）：1 MiB。
pub const DEFAULT_MAX_VALUE_BYTES: usize = 1024 * 1024;

/// 插件私有存储契约。
///
/// 实现者按 `plugin_id` 隔离数据；不同插件使用相同 key 互不影响。
pub trait PluginStorage: Send + Sync {
    /// 读取插件的一个键；不存在返回 `None`。
    fn get(&self, plugin_id: &str, key: &str) -> Option<Value>;

    /// 写入插件的一个键；超过大小限制返回 `HostError`。
    fn set(&self, plugin_id: &str, key: &str, value: &Value) -> Result<(), HostError>;

    /// 返回单值大小上限（字节）。
    fn max_value_bytes(&self) -> usize {
        DEFAULT_MAX_VALUE_BYTES
    }
}

/// 线程安全的内存插件私有存储（测试与 PoC 用；真实目录存储由 Adapter 注入）。
#[derive(Debug, Default)]
pub struct SharedPluginStorage {
    /// (plugin_id, key) -> value。
    data: Mutex<HashMap<(String, String), Value>>,
    max_value_bytes: usize,
}

impl SharedPluginStorage {
    /// 创建使用默认大小上限的存储。
    pub fn new() -> Self {
        Self {
            data: Mutex::new(HashMap::new()),
            max_value_bytes: DEFAULT_MAX_VALUE_BYTES,
        }
    }

    /// 用指定单值大小上限构造（用于测试限制）。
    pub fn with_max_value_bytes(max_value_bytes: usize) -> Self {
        Self {
            max_value_bytes,
            ..Self::new()
        }
    }

    /// 已存储条目数量（测试用）。
    pub fn len(&self) -> usize {
        self.data.lock().map(|d| d.len()).unwrap_or(0)
    }

    /// 是否为空（测试用）。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl PluginStorage for SharedPluginStorage {
    fn get(&self, plugin_id: &str, key: &str) -> Option<Value> {
        self.data
            .lock()
            .ok()
            .and_then(|d| d.get(&(plugin_id.to_string(), key.to_string())).cloned())
    }

    fn set(&self, plugin_id: &str, key: &str, value: &Value) -> Result<(), HostError> {
        let bytes = serde_json::to_string(value)
            .map(|s| s.len())
            .unwrap_or(usize::MAX);
        if bytes > self.max_value_bytes {
            return Err(HostError::new(
                HostErrorCode::InvalidArgument,
                format!(
                    "storage value too large ({bytes} > {} bytes)",
                    self.max_value_bytes
                ),
            ));
        }
        let mut guard = self
            .data
            .lock()
            .map_err(|_| HostError::new(HostErrorCode::Internal, "storage lock poisoned"))?;
        guard.insert((plugin_id.to_string(), key.to_string()), value.clone());
        Ok(())
    }

    fn max_value_bytes(&self) -> usize {
        self.max_value_bytes
    }
}

/// Arc 包裹的共享存储，便于注入 `HostApi`。
pub type SharedStorageRef = Arc<dyn PluginStorage>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_isolated_per_plugin() {
        let storage = SharedPluginStorage::new();
        storage
            .set("com.astra.a", "key", &serde_json::json!(1))
            .expect("set a");
        storage
            .set("com.astra.b", "key", &serde_json::json!(2))
            .expect("set b");
        assert_eq!(
            storage.get("com.astra.a", "key"),
            Some(serde_json::json!(1))
        );
        assert_eq!(
            storage.get("com.astra.b", "key"),
            Some(serde_json::json!(2))
        );
        assert_eq!(storage.get("com.astra.c", "key"), None);
    }

    #[test]
    fn missing_key_returns_none() {
        let storage = SharedPluginStorage::new();
        assert_eq!(storage.get("com.astra.a", "missing"), None);
    }

    #[test]
    fn value_size_limit_enforced() {
        let storage = SharedPluginStorage::with_max_value_bytes(16);
        let big = Value::String("x".repeat(100));
        let err = storage
            .set("com.astra.a", "key", &big)
            .expect_err("too large");
        assert!(matches!(err.code, HostErrorCode::InvalidArgument));
    }

    #[test]
    fn overwrite_works() {
        let storage = SharedPluginStorage::new();
        storage
            .set("com.astra.a", "key", &serde_json::json!(1))
            .expect("first");
        storage
            .set("com.astra.a", "key", &serde_json::json!(2))
            .expect("second");
        assert_eq!(
            storage.get("com.astra.a", "key"),
            Some(serde_json::json!(2))
        );
        assert_eq!(storage.len(), 1);
    }
}
