# Astra Desktop — 配置系统 (P1-04)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-04（配置系统）、第 3.2 节（配置约束）  
**实施日期：** 2026-12-18  
**范围：** 仅 P1-04；配置目录位置由 P1-07（存储）提供，本次不接受目录服务依赖

---

## 1. 目标

P1-04 要求：默认配置、配置加载、配置校验、配置版本、配置迁移、配置保存、配置损坏恢复。

实现于新 crate `astra-config`，依赖 `astra-core` 的错误体系与 ID 类型，不依赖 UI / 平台 API / 存储实现（§1.3）。

---

## 2. 设计

| 项 | 实现 |
|---|---|
| 持久化格式 | JSON（serde 1.0.230 / serde_json 1.0.157，均为 Cargo.lock 已锁定版本） |
| 版本 | `CURRENT_VERSION = 1`；`AstraConfig::version()` |
| 默认配置 | `AstraConfig::default()`：version=1、appearance=System、language=zh-CN |
| 校验 | `validate()`：版本范围（0 无效 / 超过当前版本无效）、语言非空 |
| 迁移 | `decode()`：无 `version` 字段或 `version=0` 视为旧格式，补齐缺失字段并升级到当前版本 |
| 保存 | `save()`：`to_string_pretty`，自动创建父目录 |
| 损坏恢复 | `load_or_default()` → `LoadOutcome::{Loaded, Recovered{config, error, backup}}`：载入失败时备份损坏文件（`.corrupt.json`）并返回默认配置 |

**配置模型**（私有字段 + builder + 访问器）：
- `AstraConfig`：`version`、`appearance: Appearance`、`language: String`
- `Appearance`：`System`（默认）/ `Light` / `Dark`，serde 用 lowercase 序列化

**错误映射**（全部通过 `astra-core::AstraError`）：
- 配置分类短码 `CFG`，编号：1=内容无效/格式错误、2=版本无效、3=语言为空、4=版本过新、5=读取失败、6=创建目录失败、7=生成内容失败、8=写入失败。
- I/O 错误用 `AstraError::from_io` 转为可恢复错误并保留来源。

**约束遵循（§3.2）：** 不实现"插件直接修改全局配置"的通道；插件私有配置的命名空间属 P2 范围，本次不涉及。

---

## 3. 测试

`cargo test -p astra-config` → 7 passed：

| 测试 | 覆盖 |
|---|---|
| `default_config_is_valid` | 默认配置 |
| `save_and_load_roundtrip` | 保存 → 加载一致性 |
| `validate_rejects_empty_language` | 校验 |
| `migrates_legacy_config_without_version` | 版本迁移 |
| `rejects_future_version` | 版本过新拒绝 |
| `corrupt_file_recovers_to_default_with_backup` | 损坏恢复 + 备份 |
| `missing_file_reports_error_without_backup` | 文件缺失（无备份） |

测试用临时文件带 Drop 清理，路径由 `astra_core::new_id()` 保证唯一，避免并发冲突。

---

## 4. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-config` | ✅ 7 passed |
| `cargo test --workspace` | ✅ 22 passed（application 4 + config 7 + core 9 + ui-gpui 2） |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 5. 结论与下一步

P1-04 完成：`astra-config` 提供完整配置生命周期（默认/加载/校验/版本/迁移/保存/损坏恢复），依赖 `astra-core` 错误体系，7 个单测覆盖关键路径，全部验证通过。

下一步：P1-05（日志和诊断）——创建 `astra-diagnostics`，实现结构化日志、文件日志、日志级别、轮转、错误追踪与诊断导出。
