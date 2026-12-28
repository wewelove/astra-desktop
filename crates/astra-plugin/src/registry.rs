//! 插件注册表与发现（P2-02、P2-06）。
//!
//! `PluginRegistry` 维护进程内所有已发现插件的元数据与生命周期状态，
//! 提供：注册（拒绝重复插件 ID）、从 Manifest 发现、依赖版本兼容检查、
//! 循环依赖检测、状态查询与受控状态转换。
//!
//! 不依赖 GPUI / 平台 API，可独立单元测试。

use std::collections::{HashMap, HashSet};

use crate::id::PluginId;
use crate::manifest::{AstraManifest, ManifestValidationResult, validate_manifest};
use crate::metadata::PluginMetadata;
use crate::state::{PluginState, StateTransitionRecord, transition};
use crate::version::PluginVersion;

/// 插件注册表：按插件声明 ID（`com.astra.foo`）与进程内 ID 索引元数据。
#[derive(Clone, Debug, Default)]
pub struct PluginRegistry {
    /// 声明 ID -> 元数据。
    by_plugin_id: HashMap<String, PluginMetadata>,
    /// 进程内 ID -> 声明 ID。
    by_internal_id: HashMap<PluginId, String>,
}

/// 注册错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// 插件声明 ID 已存在。
    ///
    /// `plugin_id` 是重复的插件声明 ID。
    DuplicatePluginId {
        /// 重复的插件声明 ID。
        plugin_id: String,
    },
    /// Manifest 校验失败。
    ///
    /// `Vec<String>` 是所有校验错误的描述。
    InvalidManifest(Vec<String>),
    /// 插件未注册。
    ///
    /// `plugin_id` 是查找失败的插件声明 ID。
    NotFound {
        /// 查找失败的插件声明 ID。
        plugin_id: String,
    },
    /// 依赖缺失。
    MissingDependency {
        /// 依赖该插件的声明 ID。
        plugin_id: String,
        /// 缺失的依赖声明 ID。
        dependency: String,
        /// 要求的依赖版本。
        required: PluginVersion,
    },
    /// 依赖版本不兼容。
    IncompatibleDependency {
        /// 依赖该插件的声明 ID。
        plugin_id: String,
        /// 不兼容的依赖声明 ID。
        dependency: String,
        /// 要求的依赖版本。
        required: PluginVersion,
        /// 实际找到的依赖版本。
        found: PluginVersion,
    },
    /// 检测到依赖环。
    ///
    /// `cycle` 是构成环的插件声明 ID 路径。
    DependencyCycle {
        /// 构成环的插件声明 ID 路径。
        cycle: Vec<String>,
    },
    /// 非法状态转换。
    IllegalStateTransition {
        /// 转换前状态。
        from: PluginState,
        /// 转换后状态。
        to: PluginState,
    },
}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicatePluginId { plugin_id } => {
                write!(f, "duplicate plugin id: {plugin_id}")
            }
            Self::InvalidManifest(errors) => {
                write!(f, "invalid manifest: {}", errors.join(", "))
            }
            Self::NotFound { plugin_id } => write!(f, "plugin not found: {plugin_id}"),
            Self::MissingDependency {
                plugin_id,
                dependency,
                required,
            } => write!(
                f,
                "plugin {plugin_id} missing dependency {dependency} >= {required}"
            ),
            Self::IncompatibleDependency {
                plugin_id,
                dependency,
                required,
                found,
            } => write!(
                f,
                "plugin {plugin_id} dependency {dependency}: required >= {required}, found {found}"
            ),
            Self::DependencyCycle { cycle } => {
                write!(f, "dependency cycle: {}", cycle.join(" -> "))
            }
            Self::IllegalStateTransition { from, to } => {
                write!(f, "illegal state transition from {from} to {to}")
            }
        }
    }
}

impl std::error::Error for RegistryError {}

impl PluginRegistry {
    /// 创建空注册表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册表中的插件数量。
    pub fn len(&self) -> usize {
        self.by_plugin_id.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.by_plugin_id.is_empty()
    }

    /// 返回所有元数据的快照。
    pub fn all_metadata(&self) -> Vec<PluginMetadata> {
        let mut v: Vec<PluginMetadata> = self.by_plugin_id.values().cloned().collect();
        v.sort_by(|a, b| a.plugin_id.cmp(&b.plugin_id));
        v
    }

    /// 返回声明 ID 对应的元数据引用。
    pub fn get(&self, plugin_id: &str) -> Option<&PluginMetadata> {
        self.by_plugin_id.get(plugin_id)
    }

    /// 返回声明 ID 对应的生命周期状态。
    pub fn state_of(&self, plugin_id: &str) -> Option<PluginState> {
        self.by_plugin_id.get(plugin_id).map(|m| m.state)
    }

    /// 从已校验通过的 Manifest 注册一个插件。
    ///
    /// 拒绝重复的插件声明 ID。`plugin_id` 由调用方分配（进程内唯一）。
    pub fn register(
        &mut self,
        manifest: &AstraManifest,
        plugin_id: PluginId,
        install_path: impl Into<String>,
    ) -> Result<PluginMetadata, RegistryError> {
        if self.by_plugin_id.contains_key(&manifest.id) {
            return Err(RegistryError::DuplicatePluginId {
                plugin_id: manifest.id.clone(),
            });
        }
        let metadata = crate::manifest::manifest_to_metadata(manifest, plugin_id, install_path)
            .map_err(|e| RegistryError::InvalidManifest(vec![e.to_string()]))?;
        self.by_plugin_id
            .insert(manifest.id.clone(), metadata.clone());
        self.by_internal_id.insert(plugin_id, manifest.id.clone());
        Ok(metadata)
    }

    /// 从 Manifest 列表批量发现并注册插件。
    ///
    /// 返回成功注册的元数据；任何单个 Manifest 非法或重复 ID 都会使整个
    /// 批次失败（原子发现），避免部分注册导致状态不一致。
    pub fn discover(
        &mut self,
        manifests: &[(AstraManifest, PluginId, String)],
    ) -> Result<Vec<PluginMetadata>, RegistryError> {
        // 预校验：所有 Manifest 合法且无重复 ID（含与已注册的重复）。
        for (manifest, _, _) in manifests {
            match validate_manifest(manifest) {
                ManifestValidationResult::Valid => {}
                ManifestValidationResult::Invalid(errors) => {
                    return Err(RegistryError::InvalidManifest(
                        errors.into_iter().map(|e| e.to_string()).collect(),
                    ));
                }
            }
            if self.by_plugin_id.contains_key(&manifest.id) {
                return Err(RegistryError::DuplicatePluginId {
                    plugin_id: manifest.id.clone(),
                });
            }
        }
        // 声明 ID 互不重复。
        let mut seen: HashSet<&str> = HashSet::new();
        for (manifest, _, _) in manifests {
            if !seen.insert(manifest.id.as_str()) {
                return Err(RegistryError::DuplicatePluginId {
                    plugin_id: manifest.id.clone(),
                });
            }
        }
        let mut registered = Vec::with_capacity(manifests.len());
        for (manifest, plugin_id, install_path) in manifests {
            // 已在预校验中校验，这里不会失败。
            // PluginId 是 Copy，无需 clone。
            let metadata = self.register(manifest, *plugin_id, install_path.clone())?;
            registered.push(metadata);
        }
        Ok(registered)
    }

    /// 将插件状态按受控状态机转换（P2-04）。记录转换历史由上层持有。
    pub fn set_state(
        &mut self,
        plugin_id: &str,
        to: PluginState,
        trigger: impl Into<String>,
    ) -> Result<StateTransitionRecord, RegistryError> {
        let metadata =
            self.by_plugin_id
                .get_mut(plugin_id)
                .ok_or_else(|| RegistryError::NotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        let from = metadata.state;
        let record = transition(from, to, trigger).map_err(|e| match e {
            crate::state::PluginStateError::NoChange => {
                RegistryError::IllegalStateTransition { from, to }
            }
            crate::state::PluginStateError::IllegalTransition { from, to } => {
                RegistryError::IllegalStateTransition { from, to }
            }
        })?;
        metadata.state = to;
        Ok(record)
    }

    /// 校验所有已注册插件的依赖：缺失、版本不兼容、循环依赖。
    ///
    /// 返回第一个发现的错误；依赖图中未注册的插件视为缺失。
    pub fn validate_dependencies(&self) -> Result<(), RegistryError> {
        // 1. 缺失与版本不兼容。
        for metadata in self.by_plugin_id.values() {
            for (dep_id, required_version) in &metadata.dependencies {
                let dep = match self.by_plugin_id.get(dep_id) {
                    Some(d) => d,
                    None => {
                        return Err(RegistryError::MissingDependency {
                            plugin_id: metadata.plugin_id.clone(),
                            dependency: dep_id.clone(),
                            required: *required_version,
                        });
                    }
                };
                if !dep.version.is_compatible_with(*required_version) {
                    return Err(RegistryError::IncompatibleDependency {
                        plugin_id: metadata.plugin_id.clone(),
                        dependency: dep_id.clone(),
                        required: *required_version,
                        found: dep.version,
                    });
                }
            }
        }
        // 2. 循环依赖检测（DFS 三色标记，递归实现更易正确）。
        let mut color: HashMap<String, u8> = HashMap::new(); // 0=未访问,1=在栈,2=完成
        for start in self.by_plugin_id.keys() {
            if color.get(start).copied().unwrap_or(0) != 0 {
                continue;
            }
            Self::detect_cycle_from(start, self, &mut color)?;
        }
        Ok(())
    }

    /// 从 `node` 开始 DFS 检测依赖环。`path` 是从根到当前节点的路径（不含 node）。
    fn detect_cycle_from(
        node: &str,
        registry: &PluginRegistry,
        color: &mut HashMap<String, u8>,
    ) -> Result<(), RegistryError> {
        match color.get(node).copied().unwrap_or(0) {
            2 => return Ok(()), // 已完成，无需再访
            1 => {
                // 回边：发现环。path 需由调用方维护；这里返回一个简化环（仅含 node）。
                return Err(RegistryError::DependencyCycle {
                    cycle: vec![node.to_string()],
                });
            }
            _ => {}
        }
        color.insert(node.to_string(), 1);
        let meta = registry.by_plugin_id.get(node).unwrap();
        for (dep_id, _) in &meta.dependencies {
            if registry.by_plugin_id.contains_key(dep_id) {
                Self::detect_cycle_from(dep_id, registry, color)?;
            }
        }
        color.insert(node.to_string(), 2);
        Ok(())
    }

    /// 返回指定插件的直接依赖列表（声明 ID -> 要求版本）。
    pub fn dependencies_of(&self, plugin_id: &str) -> Option<&Vec<(String, PluginVersion)>> {
        self.by_plugin_id.get(plugin_id).map(|m| &m.dependencies)
    }

    /// 返回直接依赖当前插件的插件列表（反向依赖）。
    pub fn dependents_of(&self, plugin_id: &str) -> Vec<String> {
        self.by_plugin_id
            .iter()
            .filter(|(_, m)| m.dependencies.iter().any(|(d, _)| d.as_str() == plugin_id))
            .map(|(id, _)| id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(plugin_id: &str, version: &str, runtime: &str) -> AstraManifest {
        AstraManifest {
            schema_version: 1,
            id: plugin_id.to_string(),
            display_name: plugin_id.to_string(),
            category: "workspace".to_string(),
            plugin_type: runtime.to_string(),
            version: version.to_string(),
            astra_api: "1".to_string(),
            contributions: Default::default(),
            permissions: Vec::new(),
            dependencies: Default::default(),
        }
    }

    #[test]
    fn register_and_get() {
        let mut reg = PluginRegistry::new();
        let m = manifest("com.astra.foo", "1.0.0", "gpui-shell");
        let id = PluginId::from_u64(1);
        let meta = reg.register(&m, id, "/plugins/foo").expect("register");
        assert_eq!(meta.state, crate::state::PluginState::Discovered);
        assert_eq!(reg.len(), 1);
        assert_eq!(reg.state_of("com.astra.foo"), Some(PluginState::Discovered));
        assert_eq!(reg.get("com.astra.foo").unwrap().id, id);
    }

    #[test]
    fn duplicate_id_rejected() {
        let mut reg = PluginRegistry::new();
        let m = manifest("com.astra.foo", "1.0.0", "gpui-shell");
        reg.register(&m, PluginId::from_u64(1), "/plugins/foo")
            .expect("first");
        let err = reg
            .register(&m, PluginId::from_u64(2), "/plugins/foo")
            .expect_err("dup");
        assert!(matches!(err, RegistryError::DuplicatePluginId { .. }));
    }

    #[test]
    fn invalid_manifest_rejected() {
        let mut reg = PluginRegistry::new();
        let mut m = manifest("com.astra.bad", "1.2", "gpui-shell"); // bad version
        let err = reg
            .register(&m, PluginId::from_u64(1), "/x")
            .expect_err("bad manifest");
        assert!(matches!(err, RegistryError::InvalidManifest(_)));
    }

    #[test]
    fn discover_atomic_on_failure() {
        let mut reg = PluginRegistry::new();
        let good = manifest("com.astra.good", "1.0.0", "gpui-shell");
        let bad = manifest("com.astra.bad", "not-a-version", "gpui-shell");
        let err = reg
            .discover(&[
                (good, PluginId::from_u64(1), "/g".to_string()),
                (bad, PluginId::from_u64(2), "/b".to_string()),
            ])
            .expect_err("atomic");
        assert!(matches!(err, RegistryError::InvalidManifest(_)));
        assert_eq!(reg.len(), 0);
    }

    #[test]
    fn set_state_uses_state_machine() {
        let mut reg = PluginRegistry::new();
        let m = manifest("com.astra.foo", "1.0.0", "gpui-shell");
        reg.register(&m, PluginId::from_u64(1), "/plugins/foo")
            .expect("register");
        reg.set_state("com.astra.foo", PluginState::Validated, "manifest ok")
            .expect("validated");
        assert_eq!(reg.state_of("com.astra.foo"), Some(PluginState::Validated));
        let err = reg
            .set_state("com.astra.foo", PluginState::Enabled, "skip")
            .expect_err("skip steps");
        assert!(matches!(err, RegistryError::IllegalStateTransition { .. }));
    }

    #[test]
    fn missing_dependency_detected() {
        let mut reg = PluginRegistry::new();
        let host = AstraManifest {
            schema_version: 1,
            id: "com.astra.host".to_string(),
            display_name: "host".to_string(),
            category: "workspace".to_string(),
            plugin_type: "gpui-shell".to_string(),
            version: "1.0.0".to_string(),
            astra_api: "1".to_string(),
            contributions: Default::default(),
            permissions: Vec::new(),
            dependencies: [("com.astra.dep".to_string(), "1.0.0".to_string())]
                .into_iter()
                .collect(),
        };
        reg.register(&host, PluginId::from_u64(1), "/host")
            .expect("register");
        let err = reg.validate_dependencies().expect_err("missing dep");
        assert!(matches!(err, RegistryError::MissingDependency { .. }));
    }

    #[test]
    fn incompatible_dependency_detected() {
        let mut reg = PluginRegistry::new();
        let dep = manifest("com.astra.dep", "0.9.0", "gpui-shell");
        reg.register(&dep, PluginId::from_u64(1), "/dep")
            .expect("register");
        let host = AstraManifest {
            schema_version: 1,
            id: "com.astra.host".to_string(),
            display_name: "host".to_string(),
            category: "workspace".to_string(),
            plugin_type: "gpui-shell".to_string(),
            version: "1.0.0".to_string(),
            astra_api: "1".to_string(),
            contributions: Default::default(),
            permissions: Vec::new(),
            dependencies: [("com.astra.dep".to_string(), "1.0.0".to_string())]
                .into_iter()
                .collect(),
        };
        reg.register(&host, PluginId::from_u64(2), "/host")
            .expect("register");
        let err = reg.validate_dependencies().expect_err("incompatible");
        assert!(matches!(err, RegistryError::IncompatibleDependency { .. }));
    }

    #[test]
    fn dependency_cycle_detected() {
        let mut reg = PluginRegistry::new();
        let a = AstraManifest {
            schema_version: 1,
            id: "com.astra.a".to_string(),
            display_name: "a".to_string(),
            category: "workspace".to_string(),
            plugin_type: "gpui-shell".to_string(),
            version: "1.0.0".to_string(),
            astra_api: "1".to_string(),
            contributions: Default::default(),
            permissions: Vec::new(),
            dependencies: [("com.astra.b".to_string(), "1.0.0".to_string())]
                .into_iter()
                .collect(),
        };
        let b = AstraManifest {
            schema_version: 1,
            id: "com.astra.b".to_string(),
            display_name: "b".to_string(),
            category: "workspace".to_string(),
            plugin_type: "gpui-shell".to_string(),
            version: "1.0.0".to_string(),
            astra_api: "1".to_string(),
            contributions: Default::default(),
            permissions: Vec::new(),
            dependencies: [("com.astra.a".to_string(), "1.0.0".to_string())]
                .into_iter()
                .collect(),
        };
        reg.register(&a, PluginId::from_u64(1), "/a")
            .expect("register a");
        reg.register(&b, PluginId::from_u64(2), "/b")
            .expect("register b");
        let err = reg.validate_dependencies().expect_err("cycle");
        assert!(matches!(err, RegistryError::DependencyCycle { .. }));
    }

    #[test]
    fn all_dependencies_valid_passes() {
        let mut reg = PluginRegistry::new();
        let dep = manifest("com.astra.dep", "1.5.0", "gpui-shell");
        reg.register(&dep, PluginId::from_u64(1), "/dep")
            .expect("register dep");
        let host = AstraManifest {
            schema_version: 1,
            id: "com.astra.host".to_string(),
            display_name: "host".to_string(),
            category: "workspace".to_string(),
            plugin_type: "gpui-shell".to_string(),
            version: "1.0.0".to_string(),
            astra_api: "1".to_string(),
            contributions: Default::default(),
            permissions: Vec::new(),
            dependencies: [("com.astra.dep".to_string(), "1.0.0".to_string())]
                .into_iter()
                .collect(),
        };
        reg.register(&host, PluginId::from_u64(2), "/host")
            .expect("register host");
        reg.validate_dependencies().expect("all deps valid");
    }

    #[test]
    fn dependents_and_dependencies() {
        let mut reg = PluginRegistry::new();
        let dep = manifest("com.astra.dep", "1.0.0", "gpui-shell");
        reg.register(&dep, PluginId::from_u64(1), "/dep")
            .expect("dep");
        let host = AstraManifest {
            schema_version: 1,
            id: "com.astra.host".to_string(),
            display_name: "host".to_string(),
            category: "workspace".to_string(),
            plugin_type: "gpui-shell".to_string(),
            version: "1.0.0".to_string(),
            astra_api: "1".to_string(),
            contributions: Default::default(),
            permissions: Vec::new(),
            dependencies: [("com.astra.dep".to_string(), "1.0.0".to_string())]
                .into_iter()
                .collect(),
        };
        reg.register(&host, PluginId::from_u64(2), "/host")
            .expect("host");
        assert_eq!(reg.dependents_of("com.astra.dep"), vec!["com.astra.host"]);
        assert_eq!(reg.dependencies_of("com.astra.host").unwrap().len(), 1);
    }
}
