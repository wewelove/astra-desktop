//! Astra Desktop 统一命令模型。
//!
//! 命令契约包含规划 §3.5 要求的七项：CommandId、参数 Schema、权限要求、
//! 执行上下文、返回数据、错误类型与超时策略。命令由 Astra 自己的注册表
//! 管理，不依赖 GPUI Shell 的 `gpui.command` / `gpui.keymap` 贡献能力。

use std::collections::HashMap;

use astra_core::{AstraError, ErrorCategory, ErrorCode};

/// 默认超时：5 秒。
const DEFAULT_TIMEOUT_MS: u64 = 5000;

fn command_error(
    number: u16,
    user_message: impl Into<String>,
    diagnostic: impl Into<String>,
) -> AstraError {
    AstraError::new(
        ErrorCode::new(ErrorCategory::Command, number),
        user_message,
        diagnostic,
    )
}

/// 命令标识符（如 `workspace.open`）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CommandId(String);

impl CommandId {
    /// 构造命令 ID。
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// 返回命令 ID 字符串。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for CommandId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// 参数类型（参数 Schema 的一部分）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterType {
    /// 字符串。
    String,
    /// 数字。
    Number,
    /// 布尔。
    Boolean,
}

impl ParameterType {
    fn matches(&self, value: &CommandValue) -> bool {
        matches!(
            (self, value),
            (Self::String, CommandValue::String(_))
                | (Self::Number, CommandValue::Number(_))
                | (Self::Boolean, CommandValue::Bool(_))
        )
    }
}

/// 参数 Schema：名称、类型、是否必填。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParameterSchema {
    name: String,
    ty: ParameterType,
    required: bool,
}

impl ParameterSchema {
    /// 构造参数 Schema。
    pub fn new(name: impl Into<String>, ty: ParameterType, required: bool) -> Self {
        Self {
            name: name.into(),
            ty,
            required,
        }
    }

    /// 返回参数名。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 返回参数类型。
    pub fn ty(&self) -> ParameterType {
        self.ty
    }

    /// 返回是否必填。
    pub fn required(&self) -> bool {
        self.required
    }
}

/// 权限要求：执行命令所需的权限名。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionRequirement {
    name: String,
}

impl PermissionRequirement {
    /// 构造权限要求。
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// 返回权限名。
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// 执行上下文：命令在哪个层级执行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionContext {
    /// 应用级。
    Application,
    /// 工作区级。
    Workspace,
    /// 插件级。
    Plugin,
}

/// 超时策略（毫秒）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeoutPolicy {
    duration_ms: u64,
}

impl Default for TimeoutPolicy {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_TIMEOUT_MS,
        }
    }
}

impl TimeoutPolicy {
    /// 构造超时策略。
    pub fn new(duration_ms: u64) -> Self {
        Self { duration_ms }
    }

    /// 返回超时毫秒数。
    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }
}

/// 命令定义（契约）。
#[derive(Clone, Debug)]
pub struct CommandDefinition {
    id: CommandId,
    parameters: Vec<ParameterSchema>,
    permissions: Vec<PermissionRequirement>,
    context: ExecutionContext,
    timeout: TimeoutPolicy,
}

impl CommandDefinition {
    /// 构造一个命令定义（默认无参数/无权限要求/应用上下文/默认超时）。
    pub fn new(id: CommandId) -> Self {
        Self {
            id,
            parameters: Vec::new(),
            permissions: Vec::new(),
            context: ExecutionContext::Application,
            timeout: TimeoutPolicy::default(),
        }
    }

    /// 添加参数 Schema。
    pub fn with_parameter(mut self, schema: ParameterSchema) -> Self {
        self.parameters.push(schema);
        self
    }

    /// 添加权限要求。
    pub fn with_permission(mut self, permission: PermissionRequirement) -> Self {
        self.permissions.push(permission);
        self
    }

    /// 设置执行上下文。
    pub fn with_context(mut self, context: ExecutionContext) -> Self {
        self.context = context;
        self
    }

    /// 设置超时策略。
    pub fn with_timeout(mut self, timeout: TimeoutPolicy) -> Self {
        self.timeout = timeout;
        self
    }

    /// 返回命令 ID。
    pub fn id(&self) -> &CommandId {
        &self.id
    }

    /// 返回参数 Schema 列表。
    pub fn parameters(&self) -> &[ParameterSchema] {
        &self.parameters
    }

    /// 返回权限要求列表。
    pub fn permissions(&self) -> &[PermissionRequirement] {
        &self.permissions
    }

    /// 返回执行上下文。
    pub fn context(&self) -> ExecutionContext {
        self.context
    }

    /// 返回超时策略。
    pub fn timeout(&self) -> TimeoutPolicy {
        self.timeout
    }
}

/// 命令参数值。
#[derive(Clone, Debug, PartialEq)]
pub enum CommandValue {
    /// 字符串值。
    String(String),
    /// 数字值。
    Number(f64),
    /// 布尔值。
    Bool(bool),
}

/// 命令参数集合。
#[derive(Clone, Debug, Default)]
pub struct CommandArguments {
    values: HashMap<String, CommandValue>,
}

impl CommandArguments {
    /// 创建空参数集合。
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加字符串参数。
    pub fn with_string(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.values
            .insert(name.into(), CommandValue::String(value.into()));
        self
    }

    /// 添加数字参数。
    pub fn with_number(mut self, name: impl Into<String>, value: f64) -> Self {
        self.values.insert(name.into(), CommandValue::Number(value));
        self
    }

    /// 添加布尔参数。
    pub fn with_bool(mut self, name: impl Into<String>, value: bool) -> Self {
        self.values.insert(name.into(), CommandValue::Bool(value));
        self
    }

    /// 读取参数值。
    pub fn get(&self, name: &str) -> Option<&CommandValue> {
        self.values.get(name)
    }
}

/// 命令返回数据。
#[derive(Clone, Debug, PartialEq)]
pub enum CommandOutput {
    /// 无返回数据。
    None,
    /// 文本返回。
    Text(String),
    /// 布尔返回。
    Bool(bool),
    /// 数字返回。
    Number(f64),
}

/// 命令处理器类型。
pub type CommandHandler =
    Box<dyn Fn(&CommandArguments) -> Result<CommandOutput, AstraError> + Send + Sync>;

/// 命令注册表：由 Astra 管理，不假手 Shell。
#[derive(Default)]
pub struct CommandRegistry {
    definitions: HashMap<CommandId, CommandDefinition>,
    handlers: HashMap<CommandId, CommandHandler>,
}

impl CommandRegistry {
    /// 创建空注册表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册命令定义及其处理器；重复 ID 返回错误。
    pub fn register(
        &mut self,
        definition: CommandDefinition,
        handler: CommandHandler,
    ) -> Result<(), AstraError> {
        let id = definition.id().clone();
        if self.definitions.contains_key(&id) {
            return Err(command_error(
                1,
                "命令已注册",
                format!("duplicate command: {id}"),
            ));
        }
        self.definitions.insert(id.clone(), definition);
        self.handlers.insert(id, handler);
        Ok(())
    }

    /// 注销命令；若存在返回 `true`。
    pub fn unregister(&mut self, id: &CommandId) -> bool {
        self.definitions.remove(id).is_some() && self.handlers.remove(id).is_some()
    }

    /// 执行命令：先按参数 Schema 校验，再交给处理器。
    pub fn execute(
        &self,
        id: &CommandId,
        arguments: &CommandArguments,
    ) -> Result<CommandOutput, AstraError> {
        let definition = self
            .definitions
            .get(id)
            .ok_or_else(|| command_error(2, "未知命令", format!("command not registered: {id}")))?;

        for schema in definition.parameters() {
            match arguments.get(schema.name()) {
                None if schema.required() => {
                    return Err(command_error(
                        3,
                        "缺少必填参数",
                        format!("missing required parameter: {}", schema.name()),
                    ));
                }
                Some(value) if !schema.ty().matches(value) => {
                    return Err(command_error(
                        4,
                        "参数类型不匹配",
                        format!("parameter {} expects {:?}", schema.name(), schema.ty()),
                    ));
                }
                _ => {}
            }
        }

        let handler = self.handlers.get(id).ok_or_else(|| {
            command_error(2, "未知命令", format!("command handler missing: {id}"))
        })?;
        handler(arguments)
    }

    /// 查询命令定义。
    pub fn get(&self, id: &CommandId) -> Option<&CommandDefinition> {
        self.definitions.get(id)
    }

    /// 列出所有已注册命令定义。
    pub fn list(&self) -> Vec<&CommandDefinition> {
        self.definitions.values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_id() -> CommandId {
        CommandId::new("workspace.open")
    }

    fn example_definition() -> CommandDefinition {
        CommandDefinition::new(example_id())
            .with_parameter(ParameterSchema::new("path", ParameterType::String, true))
            .with_permission(PermissionRequirement::new("workspace.write"))
            .with_context(ExecutionContext::Workspace)
            .with_timeout(TimeoutPolicy::new(1000))
    }

    #[test]
    fn definition_carries_all_contract_fields() {
        let definition = example_definition();
        assert_eq!(definition.id(), &example_id());
        assert_eq!(definition.parameters()[0].name(), "path");
        assert_eq!(definition.parameters()[0].ty(), ParameterType::String);
        assert!(definition.parameters()[0].required());
        assert_eq!(definition.permissions()[0].name(), "workspace.write");
        assert_eq!(definition.context(), ExecutionContext::Workspace);
        assert_eq!(definition.timeout().duration_ms(), 1000);
    }

    #[test]
    fn register_and_execute() {
        let mut registry = CommandRegistry::new();
        registry
            .register(
                example_definition(),
                Box::new(|args| {
                    let path = match args.get("path") {
                        Some(CommandValue::String(value)) => value.clone(),
                        _ => return Err(command_error(5, "参数错误", "path must be a string")),
                    };
                    Ok(CommandOutput::Text(path))
                }),
            )
            .expect("register");
        let output = registry
            .execute(
                &example_id(),
                &CommandArguments::new().with_string("path", "demo.astra"),
            )
            .expect("execute");
        assert_eq!(output, CommandOutput::Text("demo.astra".into()));
    }

    #[test]
    fn duplicate_registration_rejected() {
        let mut registry = CommandRegistry::new();
        registry
            .register(example_definition(), Box::new(|_| Ok(CommandOutput::None)))
            .expect("first register");
        let err = registry
            .register(example_definition(), Box::new(|_| Ok(CommandOutput::None)))
            .expect_err("duplicate must fail");
        assert_eq!(err.code().number(), 1);
    }

    #[test]
    fn unregister_removes_command() {
        let mut registry = CommandRegistry::new();
        registry
            .register(example_definition(), Box::new(|_| Ok(CommandOutput::None)))
            .expect("register");
        assert!(registry.unregister(&example_id()));
        assert!(registry.get(&example_id()).is_none());
        assert!(!registry.unregister(&example_id()));
    }

    #[test]
    fn unknown_command_is_rejected() {
        let registry = CommandRegistry::new();
        let err = registry
            .execute(&example_id(), &CommandArguments::new())
            .expect_err("unknown command");
        assert_eq!(err.code().number(), 2);
    }

    #[test]
    fn missing_required_parameter_is_rejected() {
        let mut registry = CommandRegistry::new();
        registry
            .register(example_definition(), Box::new(|_| Ok(CommandOutput::None)))
            .expect("register");
        let err = registry
            .execute(&example_id(), &CommandArguments::new())
            .expect_err("missing parameter");
        assert_eq!(err.code().number(), 3);
    }

    #[test]
    fn wrong_parameter_type_is_rejected() {
        let mut registry = CommandRegistry::new();
        registry
            .register(example_definition(), Box::new(|_| Ok(CommandOutput::None)))
            .expect("register");
        let err = registry
            .execute(
                &example_id(),
                &CommandArguments::new().with_number("path", 42.0),
            )
            .expect_err("wrong type");
        assert_eq!(err.code().number(), 4);
    }

    #[test]
    fn list_returns_registered_commands() {
        let mut registry = CommandRegistry::new();
        registry
            .register(example_definition(), Box::new(|_| Ok(CommandOutput::None)))
            .expect("register");
        assert_eq!(registry.list().len(), 1);
    }
}
