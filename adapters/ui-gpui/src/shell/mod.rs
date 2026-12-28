//! Shell integration boundary.
//!
//! GPUI Shell Runtime 由 UI Adapter 持有，不得暴露给 Application 层
//! (see 实施规划.md §1.3, §4.3)。所有 API 均基于 gpui-shell 1.0.0 真实源码验证。

pub mod capability_bridge;
pub mod host_api;
pub mod panel_bridge;
pub mod runtime_owner;
pub mod services;

pub use host_api::{
    ASTRA_API_VERSION, register_astra_host_module, register_astra_host_module_with_identity,
    register_astra_host_module_with_services, register_astra_host_module_with_shared_permissions,
    withdraw_host_modules,
};
pub use runtime_owner::{ShellRuntimeOwner, grant_read_root};
pub use services::{AppServices, AstraCommandExecutor, FileSystemPluginStorage, resolve_data_root};
