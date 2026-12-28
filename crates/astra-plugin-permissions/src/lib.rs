//! Astra Desktop 插件权限管理（P3）。
//!
//! 提供与 GPUI Shell Capability 分离的产品级权限系统：
//! 权限分类与声明、授权记录、策略检查、权限撤销、权限审计。
//! GPUI Shell 的 Capability 是底层运行能力控制，不替代 Astra 的权限管理（§10.1）。
//!
//! 本 crate 不依赖 GPUI / 平台 API，可独立单元测试（§10.4）。
//!
//! 权限模型区分三层（§10.3）：
//!   声明权限（插件 Manifest 声明） → 批准权限（用户授权） → 运行时可用权限（实际可用）。
//! 声明权限不等于批准权限。

mod audit;
mod grant;
mod manager;
mod permission;
mod policy;
pub mod ui_model;

pub use audit::PermissionAudit;
pub use grant::{GrantDecision, PermissionGrant};
pub use manager::PermissionManager;
pub use permission::{Permission, PermissionRisk};
pub use policy::{PermissionPolicy, PolicyDecision};
pub use ui_model::{
    PermissionDisplay, PermissionDisplayStatus, all_permission_displays,
    permission_display_from_grant, permission_displays,
};
