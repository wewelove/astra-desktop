# Astra Desktop — 日志和诊断系统 (P1-05)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-05（日志和诊断）、第 3.3 节（astra-diagnostics 统一诊断系统）  
**实施日期：** 2026-12-18  
**范围：** 仅 P1-05；插件执行错误/IPC 错误/崩溃恢复的具体接入属后续阶段

---

## 1. 目标

P1-05 要求：结构化日志、文件日志、日志级别、日志轮转、错误追踪、诊断导出。

实现于新 crate `astra-diagnostics`，依赖 `astra-core`（错误体系 + `Diagnostics` 错误分类），不依赖 GPUI / 平台 API（§1.3）。

---

## 2. 设计

| 要求 | 实现 |
|---|---|
| 结构化日志 | `LogEntry` 序列化为 JSONL；字段遵循 §3.3 统一关联字段：`timestamp`/`level`/`component`/`operation`/`request_id`/`plugin_id`/`error_code`/`message`，另含可选 `context` |
| 文件日志 | `Diagnostics::log()` 追加写入 `astra.log`（JSONL，自动建目录） |
| 日志级别 | `LogLevel`（Trace/Debug/Info/Warn/Error，可比较），`with_min_level` 过滤低于阈值的条目 |
| 日志轮转 | 超过 `max_bytes`（默认 1 MiB）时 `astra.log → astra.log.1 → .2 → .3`，超出 `max_rotations` 的最旧文件删除 |
| 错误追踪 | `log_error()` 从 `AstraError` 提取错误码、诊断信息与上下文写入日志；用户可见信息不写入正文 |
| 诊断导出 | `export()` 按 newest-first 合并当前日志与所有轮转日志 |

**敏感数据脱敏（§3.3 强制）：** `redact()` 把 `password=`、`token=`、`secret=`、`api_key=`、`authorization=` 形式的值替换为 `***`，在写入前应用于 message。

**错误映射：** 诊断相关错误用 `ErrorCategory::Diagnostics`（P1-05 新增短码 `DIA`），通过 `AstraError::from_io` 保留 I/O 来源。编号：1=序列化失败、2=建目录失败、3=打开失败、4=写入失败、5=读取失败、6=删除旧日志失败、7/8=轮转失败。

**依赖选择：** Cargo.lock 已有 tracing/tracing-subscriber 但无 tracing-appender（文件轮转）。为不引入新依赖，文件日志与轮转自行实现；诊断 crate 仅依赖 astra-core + serde/serde_json（均为 lock 已锁版本）。

---

## 3. 测试

`cargo test -p astra-diagnostics` → 6 passed：

| 测试 | 覆盖 |
|---|---|
| `log_entry_has_correlation_fields` | 8 个统一字段齐全 |
| `log_writes_jsonl_and_filters_by_level` | 文件写入 + 级别过滤 |
| `redact_masks_sensitive_values` | 敏感数据脱敏 |
| `log_error_extracts_error_info` | 错误码/诊断/上下文提取，用户可见信息不写入 |
| `rotation_creates_numbered_files` | 轮转文件生成 |
| `export_merges_all_logs` | 诊断导出 |

临时日志目录用 `astra_core::new_id()` 保证唯一，Drop 时递归清理。

---

## 4. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-diagnostics` | ✅ 6 passed |
| `cargo test --workspace` | ✅ 28 passed（application 4 + config 7 + core 9 + diagnostics 6 + ui-gpui 2） |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 5. 结论与下一步

P1-05 完成：`astra-diagnostics` 提供结构化 JSONL 日志、级别过滤、文件轮转、错误追踪与诊断导出，满足 §3.3 统一关联字段与脱敏强制要求，6 个单测通过，全部验证干净。

下一步：P1-06（事件与命令）——实现基础事件与命令的注册和分发机制；首期不实现复杂跨进程命令。
