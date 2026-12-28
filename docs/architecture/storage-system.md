# Astra Desktop — 存储系统 (P1-07)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-07（存储）、第 3.6 节（astra-storage 职责）  
**实施日期：** 2026-12-18  
**范围：** 仅 P1-07；平台目录由 `astra-platform-api` 契约在后续阶段提供

---

## 1. 目标

P1-07 要求：数据目录、配置目录、缓存目录、插件数据目录、工作区数据目录，以及迁移机制。

实现于新 crate `astra-storage`，依赖 `astra-core`（错误体系），不依赖 GPUI / 平台 API（§1.3）。平台目录（macOS Library/Application Support、Windows AppData、Linux XDG_DATA_HOME）由 `astra-platform-api` 契约提供，本 crate 只负责目录布局与迁移元数据。

---

## 2. 设计

| 能力 | 实现 |
|---|---|
| 五类目录常量 | `StorageDir::{Config, Data, Cache, PluginData, WorkspaceData}`，各自 `name()` |
| 存储根目录 | `StorageRoot { root }`，由平台适配器在后续阶段注入 |
| 初始化 | `initialize()`：创建五类目录 + 写入迁移记录 |
| 目录创建 | `ensure_dir(dir)`：`create_dir_all`，幂等 |
| 迁移机制 | `Migration 版本表`（`MIGRATION_TABLE_VERSION = 1`），`migration.json` 记录 `version=1;migrated_at=T` |
| 迁移执行 | `migrate_if_needed(target)`：低于目标版本时执行并更新记录，已是目标版本时返回 `false`（幂等）；`run_migration()` 预留骨架，由上层在后续阶段注册真实步骤 |
| 错误映射 | `ErrorCategory::Storage`（STO），短码编号 2=创建目录失败、3=写入迁移记录失败、4/5=迁移记录格式/缺少版本 |

**约束遵循：** `StorageRoot` 不持有平台 API，只封装路径操作；平台目录注入在 `astra-platform-api` 子任务进行。

---

## 3. 测试

`cargo test -p astra-storage` → 6 passed：

| 测试 | 覆盖 |
|---|---|
| `directory_names_are_unique` | 五类目录名互不相同 |
| `initialize_creates_all_dirs_and_migration_record` | 初始化创建全部目录 + 迁移记录 |
| `ensure_dir_is_idempotent` | 重复创建不报错 |
| `migration_version_is_written_and_read` | 迁移记录读写一致 |
| `migrate_if_needed_is_idempotent` | 同版本重复调用不重复执行 |
| `migrate_if_needed_upgrades` | 旧版本可升级到当前版本 |

临时目录由 `astra_core::new_id()` 保证唯一，Drop 时递归清理。

---

## 4. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-storage` | ✅ 6 passed |
| `cargo test --workspace` | ✅ 48 passed（storage 新增 6，累计 42→48） |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 5. 结论与下一步

P1-07 完成：`astra-storage` 提供五类目录常量、初始化、幂等创建、迁移记录与幂等迁移机制，6 个单测通过，check/test/fmt/clippy 全干净。

下一步：P1-08（工作区模型）——创建 `astra-workspace`，实现 Astra Workspace DTO（创建/加载/保存/激活/基础布局模型），不追求复杂 Dock 拖拽交互（§8.2）。
