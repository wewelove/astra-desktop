//! Host API 版本与兼容性（P4-07）。
//!
//! Astra Host API 使用 `major.minor.patch` 三段版本（可带 `-p4` 预发布后缀，
//! 解析时忽略后缀）。插件在 Astra Manifest 中声明 `astra_api`（如 `1` 或
//! `0.1`），表示兼容的 Host API 范围。
//!
//! 兼容规则（与 `实施规划.md` §11.2 P4-07 对齐）：
//! - Host 版本 `major=0` 时，miner 版本变化视为不兼容（0.x 无向后兼容承诺）。
//! - Host `major>=1` 时，插件声明 `major` 必须相等；插件 `minor` 不得高于 Host `minor`
//!   （插件不能要求比宿主更新的 API）。
//! - 插件声明只有 `major`（如 `1`）时，兼容该 major 下任意 minor/patch。
//! - 声明无法解析时视为不兼容，拒绝加载（不猜测）。

use serde::{Deserialize, Serialize};

/// 三段 API 版本号（忽略 `-p4` 之类的预发布后缀）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ApiVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl ApiVersion {
    /// 解析版本字符串（如 `0.1.0-p4` / `1` / `1.2`）。
    ///
    /// 允许 1~3 段数字；段数不足时补 0；`-` 之后的内容忽略。
    pub fn parse(s: &str) -> Option<Self> {
        let core = s.split('-').next().unwrap_or(s);
        let parts: Vec<&str> = core.split('.').collect();
        if parts.is_empty() || parts.len() > 3 {
            return None;
        }
        let mut nums = [0u32; 3];
        for (i, part) in parts.iter().enumerate() {
            nums[i] = part.parse::<u32>().ok()?;
        }
        Some(Self {
            major: nums[0],
            minor: nums[1],
            patch: nums[2],
        })
    }

    /// 格式化为 `major.minor.patch`。
    pub fn to_string_canonical(self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl std::fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// 兼容性结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compatibility {
    /// 兼容，允许加载/调用。
    Compatible,
    /// 插件要求更新的 API（插件 minor 高于宿主）。
    PluginRequiresNewer {
        /// 宿主版本。
        host: ApiVersion,
        /// 插件声明版本。
        plugin: ApiVersion,
    },
    /// 主版本不匹配（不兼容）。
    MajorMismatch {
        host: ApiVersion,
        plugin: ApiVersion,
    },
    /// 插件声明无法解析（拒绝，不猜测）。
    Unparseable {
        /// 原始声明字符串。
        declared: String,
    },
}

impl std::fmt::Display for Compatibility {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Compatible => f.write_str("compatible"),
            Self::PluginRequiresNewer { host, plugin } => {
                write!(f, "plugin requires Host API {plugin} but host is {host}")
            }
            Self::MajorMismatch { host, plugin } => {
                write!(f, "Host API major mismatch: host {host}, plugin {plugin}")
            }
            Self::Unparseable { declared } => {
                write!(f, "unparseable astra_api declaration: {declared}")
            }
        }
    }
}

/// 校验插件声明的 `astra_api` 是否与当前 Host API 版本兼容。
///
/// `host` 为宿主实际版本（如 [`crate::ASTRA_API_VERSION`] 解析结果），
/// `plugin_declared` 为插件 Manifest 中的声明字符串（如 `1` / `0.1`）。
pub fn check_api_compatibility(host: ApiVersion, plugin_declared: &str) -> Compatibility {
    let plugin = match ApiVersion::parse(plugin_declared) {
        Some(v) => v,
        None => {
            return Compatibility::Unparseable {
                declared: plugin_declared.to_string(),
            };
        }
    };

    if host.major != plugin.major {
        return Compatibility::MajorMismatch { host, plugin };
    }

    if host.major == 0 && host.minor != plugin.minor {
        // 0.x：minor 变化视为不兼容。
        return if plugin.minor > host.minor {
            Compatibility::PluginRequiresNewer { host, plugin }
        } else {
            // 宿主 minor 高于插件声明（插件声明旧版本）在 0.x 下也不兼容，
            // 用 MajorMismatch 表达“范围不匹配”。
            Compatibility::MajorMismatch { host, plugin }
        };
    }

    if host.major >= 1 && plugin.minor > host.minor {
        return Compatibility::PluginRequiresNewer { host, plugin };
    }

    Compatibility::Compatible
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_versions() {
        assert_eq!(
            ApiVersion::parse("0.1.0-p4"),
            Some(ApiVersion {
                major: 0,
                minor: 1,
                patch: 0
            })
        );
        assert_eq!(
            ApiVersion::parse("1"),
            Some(ApiVersion {
                major: 1,
                minor: 0,
                patch: 0
            })
        );
        assert_eq!(
            ApiVersion::parse("1.2"),
            Some(ApiVersion {
                major: 1,
                minor: 2,
                patch: 0
            })
        );
        assert_eq!(ApiVersion::parse(""), None);
        assert_eq!(ApiVersion::parse("a.b.c"), None);
        assert_eq!(ApiVersion::parse("1.2.3.4"), None);
    }

    #[test]
    fn current_api_version_parses() {
        let v = ApiVersion::parse(crate::ASTRA_API_VERSION).expect("current version parses");
        assert_eq!(v.major, 0);
        assert_eq!(v.minor, 1);
    }

    #[test]
    fn compatible_same_minor() {
        let host = ApiVersion::parse("0.1.0-p4").unwrap();
        assert_eq!(
            check_api_compatibility(host, "0.1"),
            Compatibility::Compatible
        );
        assert_eq!(
            check_api_compatibility(host, "0.1.0"),
            Compatibility::Compatible
        );
        assert_eq!(
            check_api_compatibility(host, "0.1.3"),
            Compatibility::Compatible
        );
    }

    #[test]
    fn zero_minor_mismatch_is_incompatible() {
        let host = ApiVersion::parse("0.1.0-p4").unwrap();
        assert!(matches!(
            check_api_compatibility(host, "0.2"),
            Compatibility::PluginRequiresNewer { .. }
        ));
        assert!(matches!(
            check_api_compatibility(host, "0.0"),
            Compatibility::MajorMismatch { .. }
        ));
    }

    #[test]
    fn major_mismatch_is_incompatible() {
        let host = ApiVersion::parse("0.1.0-p4").unwrap();
        assert!(matches!(
            check_api_compatibility(host, "1"),
            Compatibility::MajorMismatch { .. }
        ));
    }

    #[test]
    fn unparseable_is_rejected() {
        let host = ApiVersion::parse("0.1.0-p4").unwrap();
        assert!(matches!(
            check_api_compatibility(host, "latest"),
            Compatibility::Unparseable { .. }
        ));
    }

    #[test]
    fn major_one_newer_minor_rejected() {
        let host = ApiVersion::parse("1.2.0").unwrap();
        assert_eq!(
            check_api_compatibility(host, "1.2"),
            Compatibility::Compatible
        );
        assert_eq!(
            check_api_compatibility(host, "1.1"),
            Compatibility::Compatible
        );
        assert!(matches!(
            check_api_compatibility(host, "1.3"),
            Compatibility::PluginRequiresNewer { .. }
        ));
    }
}
