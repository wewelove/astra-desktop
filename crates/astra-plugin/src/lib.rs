#![allow(dead_code)]
#![allow(missing_docs)]

//! Astra Desktop 插件管理内核（P2）。
//!
//! 提供与具体运行时（GPUI Shell / 独立进程 / Rust 内建）解耦的插件管理模型：
//! 插件元数据、Astra Manifest、版本、运行时类型、生命周期状态、安装记录、
//! 依赖、兼容性、插件发现与 Manifest 校验。
//!
//! 本 crate 不依赖 GPUI / GPUI Shell / 平台 API，可独立单元测试（§9.4）。
//! 不包含空壳：每个模块均配套单元测试。

mod id;
mod manifest;
mod metadata;
mod registry;
mod runtime;
mod runtime_type;
mod state;
mod version;

pub use id::PluginId;
pub use manifest::{
    AstraManifest, ManifestValidationError, ManifestValidationResult, PluginContributions,
    validate_manifest,
};
pub use metadata::PluginMetadata;
pub use registry::{PluginRegistry, RegistryError};
pub use runtime::{PluginRuntime, PluginRuntimeError};
pub use runtime_type::PluginRuntimeType;
pub use state::{PluginState, StateTransitionRecord};
pub use version::PluginVersion;
