//! Astra 插件开发者工具（P7-02）。
//!
//! 子命令：
//!   validate <manifest.json>              校验 Astra Manifest
//!   check-api <declared>                  检查 Host API 兼容范围
//!   check-permission <manifest.json> <cap> 检查插件是否声明/需要某权限
//!   checksum <dir>                         计算插件目录完整性校验和
//!   help                                   显示帮助

use std::path::Path;

use astra_plugin::{AstraManifest, ManifestValidationResult, validate_manifest};
use astra_plugin_install::PluginInstaller;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("validate") => {
            let path = require_arg(&args, 2, "usage: validate <manifest.json>");
            let manifest = read_manifest(Path::new(path));
            match validate_manifest(&manifest) {
                ManifestValidationResult::Valid => {
                    println!("VALID: {} version {}", manifest.id, manifest.version);
                }
                ManifestValidationResult::Invalid(errors) => {
                    eprintln!("INVALID ({} errors):", errors.len());
                    for e in errors {
                        eprintln!("  - {e}");
                    }
                    std::process::exit(1);
                }
            }
        }
        Some("check-api") => {
            let declared = require_arg(&args, 2, "usage: check-api <declared>");
            if PluginInstaller::is_api_compatible(declared, astra_plugin_install::HOST_ASTRA_API) {
                println!(
                    "COMPATIBLE: {declared} vs {}",
                    astra_plugin_install::HOST_ASTRA_API
                );
            } else {
                eprintln!(
                    "INCOMPATIBLE: {declared} vs {}",
                    astra_plugin_install::HOST_ASTRA_API
                );
                std::process::exit(1);
            }
        }
        Some("check-permission") => {
            let path = require_arg(
                &args,
                2,
                "usage: check-permission <manifest.json> <capability>",
            );
            let capability = require_arg(
                &args,
                3,
                "usage: check-permission <manifest.json> <capability>",
            );
            let manifest = read_manifest(Path::new(path));
            if manifest.permissions.iter().any(|p| p == capability) {
                println!("DECLARED: {} declares {capability}", manifest.id);
            } else {
                eprintln!(
                    "NOT DECLARED: {} does not declare {capability}",
                    manifest.id
                );
                std::process::exit(1);
            }
        }
        Some("checksum") => {
            let dir = require_arg(&args, 2, "usage: checksum <dir>");
            match PluginInstaller::checksum(Path::new(dir)) {
                Ok(sum) => println!("{sum:016x}"),
                Err(e) => fatal(&format!("checksum failed: {e:?}")),
            }
        }
        Some("help") | None => help(),
        Some(other) => fatal(&format!("unknown command: {other} (try help)")),
    }
}

fn read_manifest(path: &Path) -> AstraManifest {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| fatal(&format!("cannot read {}: {e}", path.display())));
    serde_json::from_str(&text).unwrap_or_else(|e| fatal(&format!("invalid manifest JSON: {e}")))
}

fn require_arg<'a>(args: &'a [String], index: usize, usage: &str) -> &'a str {
    args.get(index)
        .map(String::as_str)
        .unwrap_or_else(|| fatal(usage))
}

fn help() {
    println!("Astra Plugin Tools (P7-02)");
    println!("commands:");
    println!("  validate <manifest.json>                 validate an Astra Manifest");
    println!("  check-api <declared>                     check Host API compatibility");
    println!("  check-permission <manifest.json> <cap>   check declared permission");
    println!("  checksum <dir>                           compute plugin directory checksum");
    println!("  help                                     show this help");
}

fn fatal(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2);
}
