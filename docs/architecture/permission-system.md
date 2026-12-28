# Astra Desktop — 权限管理系统 (P3)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 10 章 P3（权限管理系统）  
**实施日期：** 2026-12-21  
**范围：** P3-01 ~ P3-07（P3-08 权限 UI 属于 UI Adapter 层，由 `adapters/ui-gpui` 在接入阶段实现）  
**状态：** `completed`

---

## 1. 目标

建立 Astra 自己的权限授权、撤销、策略和审计系统。GPUI Shell 的 Capability 是底层运行能力控制，**不替代** Astra 的产品级权限管理（§10.1）。

核心能力（§10.4 验收标准）：

- 未声明权限的插件不能调用对应能力。
- 已声明但未授权的权限不能使用。
- 用户拒绝权限后调用失败。
- 撤销权限后后续调用失败。
- 每插件有独立策略。
- Shell Capability 与 Astra 策略同时生效（映射接口留待 P3-05 依据真实 API 填充）。
- 权限变更有审计记录。
- 不允许通过 HostModule 绕过授权。

---

## 2. 实现

全部代码位于新 crate `crates/astra-plugin-permissions`，仅依赖 `serde`（不依赖 `astra-core`、`GPUI`、`平台 API`），可独立单元测试。

### 2.1 模块结构

| 模块 | 职责 | 对应 P3 子任务 |
|---|---|---|
| `permission.rs` | `Permission` 能力枚举 + `PermissionRisk` 风险等级 | P3-01 权限分类 |
| `grant.rs` | `PermissionGrant` 授权记录 + `GrantDecision` | P3-02 声明、P3-03 授权模型 |
| `policy.rs` | `PermissionPolicy` 策略检查引擎 + `PolicyDecision` | P3-04 策略检查 |
| `audit.rs` | `PermissionAudit` 审计日志 + 事件类型 | P3-07 权限审计 |
| `manager.rs` | `PermissionManager`（策略+审计+声明统一入口） | P3-04/P3-05/P3-06 综合 |

### 2.2 三层权限模型（§10.3）

```
声明权限（插件 Manifest 声明，记录于 declared）
    ↓
批准权限（用户/系统决策，记录于 PermissionPolicy）
    ↓
运行时可用权限（Approved 且未过期，由 check() 强制）
```

声明权限不等于批准权限：声明后不自动生效，必须走 `request_permission → approve` 才能使用。

### 2.3 权限分类与风险等级（P3-01）

`Permission` 枚举（10 种能力），每个关联能力字符串名（与 `astra-plugin` Manifest `permissions` 字段对齐）和风险等级：

| 权限 | 能力名 | 风险 |
|---|---|---|
| 插件基本信息 | `plugin.info` | 低 |
| 工作区只读 | `workspace.read` | 低 |
| 工作区修改 | `workspace.write` | 中 |
| 插件私有存储 | `storage.plugin` | 中 |
| 用户指定目录读取 | `fs.user.read` | 中 |
| 用户指定目录写入 | `fs.user.write` | 高 |
| 网络访问 | `network` | 高 |
| 剪贴板读取 | `clipboard.read` | 高 |
| 子进程执行 | `process.execute` | 极高 |
| 插件间通信 | `plugin.communicate` | 极高 |

### 2.4 授权记录（P3-03）

`PermissionGrant`：`plugin_id`、`capability`、`scope`（可选资源范围）、`decision`（Approved/Denied/Revoked/Pending）、`granted_at_millis`、`updated_at_millis`、`policy_version`、`expires_at_millis`（可选过期）、`audit_correlation_id`（可选审计关联 ID）。

提供 `approve()`/`deny()`/`revoke()` 状态变更，自动更新时间戳。

### 2.5 策略检查（P3-04）

`PermissionPolicy` 维护 `(plugin_id, capability) → PermissionGrant`，提供 `check(plugin_id, capability) → PolicyDecision{Allowed, Denied{reason}}`。

生效条件：存在授权记录、决策为 Approved、未过期、未撤销。所有 Host API 在执行前必须调用 `check`；不允许通过 HostModule 绕过授权。

### 2.6 权限撤销（P3-06）

`PermissionManager::revoke(plugin_id, capability)`：撤销策略记录、阻止后续调用、写入 `Revoked` 审计条目。

### 2.7 权限审计（P3-07）

`PermissionAudit` 记录：`Applied`/`Approved`/`Denied`/`Revoked`/`CheckFailed`/`HighRiskInvoke`，每条含时间戳、插件 ID、能力、事件、决策、关联 ID、详情。支持按插件查询。

### 2.8 Shell Capability 对接（P3-05）

`PermissionManager::shell_capability_for(permission) → Option<String>`：映射接口声明，**当前返回 `None`**，故意不假设 GPUI Shell 支持哪些未经验证的权限字段；映射表须在 P3-05 依据真实 GPUI Shell API 填充，由上层 Adapter 注入。

### 2.9 不在 P3 范围

- P3-08 权限 UI（申请展示、风险提示、授权/拒绝、已授权查看、撤销）：属于 UI Adapter 层，由 `adapters/ui-gpui` 在接入阶段实现，本 crate 不做 UI。

---

## 3. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-plugin-permissions` | ✅ 25 passed |
| `cargo test --workspace` | ✅ 98 passed（含 astra-plugin-permissions 25） |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 4. 结论

P3 全部 7 个可独立实现的子任务完成：权限分类、声明、授权记录、策略检查、撤销、审计、Shell Capability 对接接口。权限系统可独立单元测试，不依赖 GPUI，与 P1/P2 核心模块保持单向依赖，无循环依赖。

是否进入 P4（Astra Host API，HostModule 注册与 JS-Rust 桥接）？
