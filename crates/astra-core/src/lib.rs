//! Astra Desktop 基础类型层。
//!
//! 本 crate 是 Core Modules 层的最底层，只提供跨模块复用的基础类型，
//! **不得**依赖 GPUI / GPUI Kit / GPUI Shell、平台 API 或任何 UI 类型
//! （`实施规划.md` §1.3、§2.3）。
//!
//! 当前内容：进程内通用标识符 [`Id`] 及其生成器 [`new_id`]，
//! 以及跨模块统一错误体系（[`AstraError`] 等，见 [`error`] 模块）。

pub mod error;

pub use error::{AstraError, ErrorCategory, ErrorCode, Recoverability};

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

/// 进程内通用标识符。
///
/// 用 newtype 封装 `u64`，避免与裸整数或其它模块的 ID 混用。
/// 可直接作为工作区、插件等实体的 ID 基础类型（P1-08 起使用）。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Id(u64);

impl Id {
    /// 从裸 `u64` 构造 `Id`（用于反序列化或恢复持久化状态）。
    pub const fn from_u64(raw: u64) -> Self {
        Self(raw)
    }

    /// 返回裸 `u64` 值（用于持久化或跨进程传输）。
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({})", self.0)
    }
}

/// 进程内单调递增 ID 的起点。
const FIRST_ID: u64 = 1;

/// 下一个待分配的 ID。
static NEXT_ID: AtomicU64 = AtomicU64::new(FIRST_ID);

/// 分配一个新的进程内唯一 `Id`。
///
/// 使用 Relaxed 顺序即可：只需要唯一性，不需要与其它内存操作建立 happens-before 关系。
pub fn new_id() -> Id {
    Id(NEXT_ID.fetch_add(1, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_id_is_unique_across_calls() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
    }

    #[test]
    fn id_roundtrips_through_u64() {
        let raw = 42u64;
        assert_eq!(Id::from_u64(raw).as_u64(), raw);
    }

    #[test]
    fn id_formats_for_display_and_debug() {
        let id = Id::from_u64(7);
        assert_eq!(id.to_string(), "7");
        assert_eq!(format!("{id:?}"), "Id(7)");
    }
}
