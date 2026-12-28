# Astra Desktop — 应用启动/关闭编排契约 (P1-02)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-02（应用启动流程）、第 2.3/2.4 节  
**实施日期：** 2026-12-18  
**范围：** 仅 P1-02 契约骨架；具体服务接入属后续子任务

---

## 1. 目标与策略

P1-02 要求定义启动阶段与关闭阶段顺序，且"启动和关闭顺序必须可以测试"。

**执行策略（经用户确认）：先定契约骨架。** 在 P1-03~P1-08 的核心服务尚未实现时，只定义阶段枚举与顺序（可单元测试），不依赖具体服务；后续子任务完成服务后再接入真实实现。这样保持规划的编号顺序，同时避免空编排或桩代码。

---

## 2. 归属与依赖

阶段编排归属 `astra-application`（规划 §2.3 其职责含 "Startup Orchestration"，架构图 line 163-167）。

| crate | 职责 | 当前依赖 |
|---|---|---|
| `astra-application` | 应用用例与服务协调；启动/关闭编排契约 | 无（按契约骨架策略，不依赖未实现的服务） |

规划中 `astra-application` 最终将依赖 `astra-core`、`astra-config`、`astra-command`、`astra-event`、`astra-storage`、`astra-workspace`、`astra-plugin`、`astra-platform-api`（§2.4）。这些依赖将在对应服务实现后逐步加入，本次不提前声明。

**架构约束符合性：** `astra-application` 不依赖 GPUI / GPUI Kit / GPUI Shell（§1.3 UI 隔离），不持有 Shell Runtime（§1.3 Shell Runtime 隔离）。

---

## 3. 阶段契约

### 3.1 启动阶段 `StartupPhase`（9 阶段）

顺序严格来自 `实施规划.md` §8.2：

```text
ProcessStart
  → InitializeDiagnostics
  → LoadConfiguration
  → InitializeStorage
  → InitializePlatformServices
  → InitializeCoreServices
  → InitializePluginMetadata
  → InitializeUI
  → ApplicationReady
```

### 3.2 关闭阶段 `ShutdownPhase`（8 阶段）

```text
ApplicationShutdown
  → StopNewOperations
  → DisablePlugins
  → ReleaseRuntimeResources
  → PersistWorkspace
  → FlushStorage
  → StopPlatformServices
  → Exit
```

顺序保证：先停新操作、再禁用插件、释放 Runtime，最后持久化并退出——与规划一致。

### 3.3 实现形式

- 两个枚举 `StartupPhase` / `ShutdownPhase`，均 `derive(Clone, Copy, Debug, PartialEq, Eq, Hash)`。
- 各自关联常量 `SEQUENCE`（完整顺序数组），作为唯一事实来源。
- 4 个单元测试：顺序首尾与长度符合规划、序列无重复。

---

## 4. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo check --workspace` | ✅ 通过（5 crate，0 警告） |
| `cargo test --workspace` | ✅ 9 tests passed（astra-application 4 + astra-core 3 + ui-gpui 2） |
| `cargo fmt --check` | ✅ 通过 |
| `cargo clippy --workspace` | ✅ 通过（无警告） |

workspace 已通过 `[workspace.lints.cargo] unused_workspace_dependencies = "allow"` 显式允许核心 crate 在集中声明后、消费者接入前的过渡状态，编译输出干净。

---

## 5. 后续接入计划（不在本次范围）

| 阶段 | 对应服务 | 接入子任务 |
|---|---|---|
| `InitializeDiagnostics` | `astra-diagnostics` | P1-05 |
| `LoadConfiguration` | `astra-config` | P1-04 |
| `InitializeStorage` | `astra-storage` | P1-07 |
| `InitializeCoreServices` | `astra-event` / `astra-command` | P1-06 |
| `InitializePluginMetadata` | `astra-plugin` | P2 |
| `PersistWorkspace` | `astra-workspace` | P1-08 |
| `InitializeUI` | `adapters/ui-gpui` | P1-09 |

届时在 `astra-application` 中加入一个协调器，按 `SEQUENCE` 逐阶段调用服务初始化/关闭用例，并为失败路径定义回滚行为。

---

## 6. 结论

P1-02 契约骨架完成：启动/关闭阶段枚举与顺序已定义并可单测，不依赖任何未实现服务，全部编译/测试/格式/clippy 验证通过。未创建桩代码，未引入 GPUI 依赖。下一步按用户决定进入 P1-03（基础错误体系）。
