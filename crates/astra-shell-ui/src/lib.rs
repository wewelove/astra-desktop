#![allow(missing_docs)]

//! Astra Desktop Shell UI 插件与工作区集成（P5）。
//!
//! 纯 Rust，不依赖 GPUI / GPUI Shell / 平台 API，可独立单元测试。
//! 定义 Astra 自己的 UI 贡献协议与生命周期模型，由 `adapters/ui-gpui`
//! 在真实 Dock/Window 集成时消费（§12.1、§12.4：
//! GPUI Dock 内部状态不成为 Astra 持久化格式）。

pub mod commands;
pub mod contribution;
pub mod panel_registry;
pub mod persistence;

pub use commands::{ContributionError, Keybinding, PluginCommand, PluginCommandRegistry};
pub use contribution::{PanelContribution, PanelLocation, PanelState, PanelVisibility};
pub use panel_registry::{PanelRegistry, PanelRegistryError};
pub use persistence::{PanelLayoutSnapshot, PanelRestoreResult, PanelWorkspaceMapper};
