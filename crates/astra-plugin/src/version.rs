//! 插件版本模型（P2-01）。
//!
//! 遵循简化语义化版本 `MAJOR.MINOR.PATCH`，提供解析、比较与兼容性判断。
//! 不引入外部 semver crate，保持依赖最小化；与 Astra API 版本策略（P2-07/P4-07）共用。

use serde::{Deserialize, Serialize};
use std::fmt;

/// 插件版本：`MAJOR.MINOR.PATCH`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PluginVersion {
    /// 主版本号（破坏性变更递增）。
    pub major: u16,
    /// 次版本号（向下兼容的新功能递增）。
    pub minor: u16,
    /// 补丁版本号（向下兼容的修复递增）。
    pub patch: u16,
}

impl PluginVersion {
    /// 解析版本字符串，如 `"1.2.3"`。
    ///
    /// 拒绝前导零（`"01.2.3"`）、空段、`"1.2"`、`"1.2.3.4"` 等非法形式。
    pub fn parse(s: &str) -> Result<Self, PluginVersionError> {
        let parts: Vec<&str> = s.split('.').collect();
        if parts.len() != 3 {
            return Err(PluginVersionError::InvalidFormat(s.to_string()));
        }
        let major = parse_u16(parts[0], "major")?;
        let minor = parse_u16(parts[1], "minor")?;
        let patch = parse_u16(parts[2], "patch")?;
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    /// 判断 `self` 是否兼容于 `requirement`（同一个插件不同版本间的兼容）。
    ///
    /// 主版本号相同且 `self >= requirement` 视为兼容：插件的 `major` 必须与
    /// 要求的 `major` 一致，且插件版本不低于要求的最小版本。
    pub fn is_compatible_with(self, requirement: PluginVersion) -> bool {
        self.major == requirement.major && self >= requirement
    }
}

impl PartialOrd for PluginVersion {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PluginVersion {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
    }
}

impl fmt::Display for PluginVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

fn parse_u16(segment: &str, field: &str) -> Result<u16, PluginVersionError> {
    if segment.is_empty() {
        return Err(PluginVersionError::EmptySegment(field.to_string()));
    }
    // 拒绝前导零（如 "01"），但允许单独的 "0"。
    if segment.len() > 1 && segment.starts_with('0') {
        return Err(PluginVersionError::LeadingZero(field.to_string()));
    }
    segment
        .parse::<u16>()
        .map_err(|_| PluginVersionError::NonNumeric(field.to_string()))
}

/// 插件版本解析错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginVersionError {
    InvalidFormat(String),
    EmptySegment(String),
    LeadingZero(String),
    NonNumeric(String),
}

impl fmt::Display for PluginVersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat(s) => write!(f, "invalid version format: {s}"),
            Self::EmptySegment(field) => write!(f, "empty {field} segment"),
            Self::LeadingZero(field) => write!(f, "leading zero in {field}"),
            Self::NonNumeric(field) => write!(f, "non-numeric {field}"),
        }
    }
}

impl std::error::Error for PluginVersionError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_version() {
        let v = PluginVersion::parse("1.2.3").expect("valid");
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, 3);
        assert_eq!(v.to_string(), "1.2.3");
    }

    #[test]
    fn parse_zero_version() {
        let v = PluginVersion::parse("0.0.0").expect("zero");
        assert_eq!(
            v,
            PluginVersion {
                major: 0,
                minor: 0,
                patch: 0
            }
        );
    }

    #[test]
    fn parse_rejects_wrong_segment_count() {
        assert!(PluginVersion::parse("1.2").is_err());
        assert!(PluginVersion::parse("1.2.3.4").is_err());
        assert!(PluginVersion::parse("1").is_err());
    }

    #[test]
    fn parse_rejects_leading_zero() {
        assert!(PluginVersion::parse("01.2.3").is_err());
        assert!(PluginVersion::parse("1.02.3").is_err());
        assert!(PluginVersion::parse("1.2.03").is_err());
    }

    #[test]
    fn parse_rejects_empty_segment() {
        assert!(PluginVersion::parse("1..3").is_err());
        assert!(PluginVersion::parse(".2.3").is_err());
        assert!(PluginVersion::parse("1.2.").is_err());
    }

    #[test]
    fn parse_rejects_non_numeric() {
        assert!(PluginVersion::parse("1.a.3").is_err());
        assert!(PluginVersion::parse("1.2.x").is_err());
    }

    #[test]
    fn version_ordering() {
        assert!(PluginVersion::parse("1.0.0").unwrap() < PluginVersion::parse("1.0.1").unwrap());
        assert!(PluginVersion::parse("1.0.1").unwrap() < PluginVersion::parse("1.1.0").unwrap());
        assert!(PluginVersion::parse("1.1.0").unwrap() < PluginVersion::parse("2.0.0").unwrap());
    }

    #[test]
    fn compatibility_same_major_gte() {
        let req = PluginVersion::parse("1.2.0").unwrap();
        assert!(
            PluginVersion::parse("1.2.0")
                .unwrap()
                .is_compatible_with(req)
        );
        assert!(
            PluginVersion::parse("1.3.0")
                .unwrap()
                .is_compatible_with(req)
        );
        assert!(
            PluginVersion::parse("1.10.5")
                .unwrap()
                .is_compatible_with(req)
        );
    }

    #[test]
    fn compatibility_differs_major_false() {
        let req = PluginVersion::parse("1.2.0").unwrap();
        assert!(
            !PluginVersion::parse("2.0.0")
                .unwrap()
                .is_compatible_with(req)
        );
        assert!(
            !PluginVersion::parse("0.9.0")
                .unwrap()
                .is_compatible_with(req)
        );
    }

    #[test]
    fn compatibility_lower_minor_false() {
        let req = PluginVersion::parse("1.5.0").unwrap();
        assert!(
            !PluginVersion::parse("1.4.9")
                .unwrap()
                .is_compatible_with(req)
        );
    }
}
