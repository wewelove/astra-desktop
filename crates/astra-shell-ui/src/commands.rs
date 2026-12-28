//! 插件命令与快捷键注册表（P5-04）。
//!
//! 由 Astra 自己维护，**不依赖 GPUI Shell 文档尚未完成的插件命令注册功能**。
//! 提供：插件命令注册表、快捷键注册表、命令权限、冲突检测、插件卸载清理。
//! 纯 Rust，不依赖 GPUI。

use std::collections::{HashMap, HashSet};

/// 插件命令定义（与 `astra-command::CommandDefinition` 解耦，只存元数据）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginCommand {
    /// 命令 ID（如 `com.astra.foo.open`）。
    pub command_id: String,
    /// 拥有该命令的插件声明 ID。
    pub plugin_id: String,
    /// 所需权限能力名（P3/P4 权限检查使用）。
    pub permission: String,
}

/// 快捷键绑定。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Keybinding {
    /// 快捷键字符串（如 `cmd-shift-p`）。
    pub keys: String,
    /// 触发的命令 ID。
    pub command_id: String,
}

/// 注册错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContributionError {
    /// 命令 ID 冲突（已被其它插件注册）。
    CommandConflict {
        command_id: String,
        existing_plugin: String,
    },
    /// 快捷键冲突（已被其它命令占用）。
    KeybindingConflict {
        keys: String,
        existing_command: String,
    },
}

impl std::fmt::Display for ContributionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CommandConflict {
                command_id,
                existing_plugin,
            } => write!(
                f,
                "command conflict: {command_id} already registered by {existing_plugin}"
            ),
            Self::KeybindingConflict {
                keys,
                existing_command,
            } => {
                write!(
                    f,
                    "keybinding conflict: {keys} already bound to {existing_command}"
                )
            }
        }
    }
}

/// 插件命令与快捷键注册表。
#[derive(Debug, Default)]
pub struct PluginCommandRegistry {
    commands: HashMap<String, PluginCommand>,
    keybindings: HashMap<String, Keybinding>,
}

impl PluginCommandRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一条插件命令；重复 ID 返回冲突错误。
    pub fn register_command(&mut self, command: PluginCommand) -> Result<(), ContributionError> {
        if let Some(existing) = self.commands.get(&command.command_id) {
            return Err(ContributionError::CommandConflict {
                command_id: command.command_id.clone(),
                existing_plugin: existing.plugin_id.clone(),
            });
        }
        self.commands.insert(command.command_id.clone(), command);
        Ok(())
    }

    /// 绑定快捷键到命令；快捷键已绑定返回冲突错误。
    pub fn bind_key(&mut self, binding: Keybinding) -> Result<(), ContributionError> {
        if let Some(existing) = self.keybindings.get(&binding.keys) {
            return Err(ContributionError::KeybindingConflict {
                keys: binding.keys.clone(),
                existing_command: existing.command_id.clone(),
            });
        }
        self.keybindings.insert(binding.keys.clone(), binding);
        Ok(())
    }

    /// 查询命令。
    pub fn command(&self, command_id: &str) -> Option<&PluginCommand> {
        self.commands.get(command_id)
    }

    /// 查询快捷键绑定的命令 ID。
    pub fn command_for_key(&self, keys: &str) -> Option<&str> {
        self.keybindings.get(keys).map(|b| b.command_id.as_str())
    }

    /// 返回指定插件注册的所有命令 ID。
    pub fn commands_of(&self, plugin_id: &str) -> Vec<String> {
        self.commands
            .values()
            .filter(|c| c.plugin_id == plugin_id)
            .map(|c| c.command_id.clone())
            .collect()
    }

    /// 插件卸载清理：移除该插件所有命令及其快捷键绑定，返回清理的命令数。
    pub fn unregister_plugin(&mut self, plugin_id: &str) -> usize {
        let ids: Vec<String> = self
            .commands
            .values()
            .filter(|c| c.plugin_id == plugin_id)
            .map(|c| c.command_id.clone())
            .collect();
        let id_set: HashSet<String> = ids.iter().cloned().collect();
        self.keybindings
            .retain(|_, b| !id_set.contains(&b.command_id));
        let mut removed = 0;
        for id in ids {
            if self.commands.remove(&id).is_some() {
                removed += 1;
            }
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(id: &str, plugin: &str) -> PluginCommand {
        PluginCommand {
            command_id: id.to_string(),
            plugin_id: plugin.to_string(),
            permission: "command.execute".to_string(),
        }
    }

    #[test]
    fn register_and_query_command() {
        let mut reg = PluginCommandRegistry::new();
        reg.register_command(cmd("com.astra.a.open", "com.astra.a"))
            .expect("register");
        assert_eq!(
            reg.command("com.astra.a.open").unwrap().permission,
            "command.execute"
        );
    }

    #[test]
    fn command_conflict_detected() {
        let mut reg = PluginCommandRegistry::new();
        reg.register_command(cmd("shared.open", "com.astra.a"))
            .expect("first");
        let err = reg
            .register_command(cmd("shared.open", "com.astra.b"))
            .expect_err("conflict");
        assert!(matches!(err, ContributionError::CommandConflict { .. }));
    }

    #[test]
    fn keybinding_conflict_detected() {
        let mut reg = PluginCommandRegistry::new();
        reg.bind_key(Keybinding {
            keys: "cmd-shift-p".to_string(),
            command_id: "com.astra.a.open".to_string(),
        })
        .expect("first");
        let err = reg
            .bind_key(Keybinding {
                keys: "cmd-shift-p".to_string(),
                command_id: "com.astra.b.open".to_string(),
            })
            .expect_err("conflict");
        assert!(matches!(err, ContributionError::KeybindingConflict { .. }));
    }

    #[test]
    fn keybinding_resolves_command() {
        let mut reg = PluginCommandRegistry::new();
        reg.bind_key(Keybinding {
            keys: "cmd-1".to_string(),
            command_id: "com.astra.a.open".to_string(),
        })
        .expect("bind");
        assert_eq!(reg.command_for_key("cmd-1"), Some("com.astra.a.open"));
    }

    #[test]
    fn unregister_plugin_cleans_commands_and_keybindings() {
        let mut reg = PluginCommandRegistry::new();
        reg.register_command(cmd("com.astra.a.open", "com.astra.a"))
            .expect("cmd");
        reg.bind_key(Keybinding {
            keys: "cmd-1".to_string(),
            command_id: "com.astra.a.open".to_string(),
        })
        .expect("bind");
        assert_eq!(reg.unregister_plugin("com.astra.a"), 1);
        assert!(reg.command("com.astra.a.open").is_none());
        assert!(reg.command_for_key("cmd-1").is_none());
    }

    #[test]
    fn commands_of_filters_by_plugin() {
        let mut reg = PluginCommandRegistry::new();
        reg.register_command(cmd("a.open", "com.astra.a")).unwrap();
        reg.register_command(cmd("a.close", "com.astra.a")).unwrap();
        reg.register_command(cmd("b.open", "com.astra.b")).unwrap();
        let mut ids = reg.commands_of("com.astra.a");
        ids.sort();
        assert_eq!(ids, vec!["a.close", "a.open"]);
    }
}
