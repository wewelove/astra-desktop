# Astra Desktop — 项目上下文

**架构基线：** `实施规划.md`  
**状态追踪：** `.ai/implementation-status.md`  
**更新日期：** 2026-12-28

## 1. 项目定位
Rust Modular Monolith + GPUI Kit 1.0 + GPUI Shell + Astra Plugin Management + Process Plugin IPC。  
目标平台 Windows / macOS / Linux；插件模式 Rust Built-in + GPUI Shell + Out-of-process（ADR-004）。

## 2. 关键依赖锁定
| 依赖 | 版本 | 备注 |
|---|---|---|
| Rust | `1.100.1`（`rust-toolchain.toml`） | 1.96.0 因 `gpui-macros` 不稳定特性失败 |
| `gpui-kit` | `=1.0.0` | 默认官方 GPUI 后端，未启用 GPUI Fast |
| `gpui-shell` | `=1.0.0` | 与 gpui-kit 共享 `gpui 0.3.0`；官方 Preview/M0 |
| `serde` / `serde_json` | 1.0.x | 纯数据序列化 |

## 3. 当前 crate 清单与职责
| Crate | 职责 | GPUI |
|---|---|---|
| `astra-core` | Id、统一错误体系 | 否 |
| `astra-application` | 启动/关闭真实编排 + `StartupContext` 服务容器 | 否 |
| `astra-config` | 配置模型/加载/校验/迁移/损坏恢复 | 否 |
| `astra-diagnostics` | JSONL 结构化日志/轮转/脱敏/导出 | 否 |
| `astra-event` | 有界事件总线/订阅取消 | 否 |
| `astra-command` | 命令契约/参数 Schema/注册表 | 否 |
| `astra-storage` | 五类目录/迁移记录 | 否 |
| `astra-workspace` | Workspace DTO + Split/Tabs 布局 + Mapper | 否 |
| `astra-plugin` | 插件模型/Manifest 校验/发现/状态机/依赖 | 否 |
| `astra-plugin-permissions` | 权限模型/授权/策略/撤销/审计/Shell 映射/UI 模型 | 否 |
| `astra-host-api` | HostApi trait + DefaultHostApi + 9 API + 服务契约 + 版本兼容 | 否 |
| `astra-shell-ui` | UI 贡献 DTO/面板持久化/命令注册表 | 否 |
| `astra-plugin-process` | IPC 协议/传输/状态机/权限闸门 | 否 |
| `astra-plugin-install` | 安装/卸载/升级/回滚/完整性 | 否 |
| `ui-gpui` | GPUI UI、ShellRuntimeOwner、HostModule、权限 UI、服务装配 | 是 |
| `apps/desktop`、`apps/plugin-host`、`apps/plugin-tools` | 二进制入口与工具 | `desktop` 是 |

## 4. 与实施规划 §2.3 的命名/结构偏离（规则 E 记录）

| 规划中的名称 | 实际 | 原因与影响 |
|---|---|---|
| `astra-plugin-api` | `astra-host-api` | 实际承载插件与宿主之间的 Host API 契约与桥接；职责等价，命名更贴合 §4.4/§11。无影响。 |
| `astra-plugin-shell` | `adapters/ui-gpui::shell/*` + `astra-shell-ui` | 为避免 UI Runtime 所有权跨界（ADR-007），Shell 集成边界放在 UI Adapter；纯数据贡献模型放 `astra-shell-ui`。 |
| `astra-permissions` | `astra-plugin-permissions` | 明确权限归属插件系统，与 §5.3 一致。 |
| `astra-theme`、`astra-i18n` | 未创建 | 规划 §2.1 明确「每个 crate 在对应阶段真正需要时创建，避免空目录和无意义抽象」；当前主题/本地化尚未进入实现范围。 |
| `astra-platform-api` + `platform/*` | 未创建 | 平台目录当前由 `adapters/ui-gpui::shell::services::resolve_data_root()` 解析（唯一平台感知点，位于 UI Adapter，符合 §1.3）；`InitializePlatformServices` 启动阶段如实记为 deferred。 |
| `resources/` | 未创建 | 图标/主题/本地化资源尚未进入范围。 |

> 上述偏离均保持依赖方向与 UI/平台隔离约束；如未来引入平台服务契约或主题系统，应新建 ADR 记录。

## 5. 架构决策索引
`docs/decisions/ADR-001` ~ `ADR-009` + `docs/architecture/ipc-adr.md`，详见 `docs/decisions/`。

## 6. 当前未完成项
见 `.ai/implementation-status.md` §5 阻塞项与 §6 下一步建议（P2 注册表应用接入、P5 示例插件端到端确认、跨平台真机、安装包/签名/性能基准）。
