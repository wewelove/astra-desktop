//! GPUI Kit UI adapter for Astra Desktop.
//!
//! All GPUI-dependent code lives here. Core modules (astra-core, astra-application, ...)
//! must not depend on GPUI. The ShellRuntimeOwner is held by this adapter
//! (see 实施规划.md §1.3, §4.3).

pub mod app;
pub mod shell;
pub mod views;

pub use app::run;
