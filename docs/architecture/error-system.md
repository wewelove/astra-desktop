# Astra Desktop — 基础错误体系 (P1-03)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-03（基础错误体系）、第 2.3 节（astra-core 职责）  
**实施日期：** 2026-12-18  
**范围：** 仅 P1-03；详细 Host API 错误码规范属 P4

---

## 1. 目标

P1-03 要求统一错误类型，具备：错误分类、错误码、错误上下文、错误来源、可恢复性标记、用户可见信息与内部诊断信息分离。

实现于 `astra-core`（规划 §2.3 其职责含"错误"）。不依赖 GPUI / 平台 API（§1.3）。

---

## 2. 设计

| 类型 | 职责 | 关键设计 |
|---|---|---|
| `ErrorCategory` | 错误分类 | 8 类：Configuration/Storage/Plugin/Workspace/Platform/Io/Validation/Internal；`code()` 给出短码前缀 |
| `ErrorCode` | 错误码 | 分类 + 分类内 `u16` 编号；`Display` 形如 `CFG-0001` |
| `Recoverability` | 可恢复性标记 | `Recoverable` / `Fatal`，默认 `Fatal`，需显式调用 `.recoverable()` |
| `AstraError` | 统一错误类型 | 私有字段 + builder 方法；实现 `Display` 与 `std::error::Error` |

**用户可见 / 内部诊断分离：**
- `user_message()`：可安全展示给终端用户。
- `diagnostic()`：仅供日志与诊断导出（P1-05 使用）。
- `Display` 只输出 `[错误码] 用户可见信息`，不含诊断细节与上下文。

**错误处理模式：**
- `with_context(key, value)`：追加键值对上下文（可多次调用）。
- `with_source(err)`：设置底层错误来源，实现 `Error::source()`。
- `from_io(code, err, user_message)`：从 `std::io::Error` 构造**可恢复**错误并保留来源。
- 无 `unwrap()` 处理可恢复错误（规划 §16）。

---

## 3. 六项要求满足对照

| 要求 | 实现 | 证据 |
|---|---|---|
| 错误分类 | `ErrorCategory`（8 类） | `error.rs` enum + `code()` |
| 错误码 | `ErrorCode`，`Display` = `CFG-0001` | 单测 `error_code_formats_as_category_and_number` |
| 错误上下文 | `Vec<(String, String)>` + `with_context()` | 单测 `context_is_recorded` |
| 错误来源 | `Option<Box<dyn Error + Send + Sync>>` + `Error::source()` | 单测 `io_error_becomes_recoverable_with_source` |
| 可恢复性标记 | `Recoverability` enum | 单测 `default_is_fatal_and_can_be_marked_recoverable` |
| 用户可见/诊断分离 | `user_message()` vs `diagnostic()`，`Display` 只含前者 | 单测 `display_excludes_internal_diagnostic`、`user_message_and_diagnostic_are_separate` |

---

## 4. 测试

`cargo test -p astra-core` → 9 passed（错误体系 6 + ID 3）：

- `error_code_formats_as_category_and_number`
- `display_excludes_internal_diagnostic`
- `user_message_and_diagnostic_are_separate`
- `default_is_fatal_and_can_be_marked_recoverable`
- `context_is_recorded`
- `io_error_becomes_recoverable_with_source`
- （ID 相关 3 项见 P1-01）

---

## 5. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo test -p astra-core` | ✅ 9 passed |
| `cargo test --workspace` | ✅ 15 passed（application 4 + core 9 + ui-gpui 2） |
| `cargo fmt --check` | ✅ |
| `cargo clippy --workspace` | ✅ 0 警告 |

---

## 6. 结论与下一步

P1-03 完成：`astra-core` 现已提供统一错误体系，满足全部六项要求，9 个单测覆盖关键行为，check/test/fmt/clippy 全通过。错误类型不含 GPUI / 平台依赖，符合架构约束。

下一步：P1-04（配置系统）——创建 `astra-config`，实现默认配置、加载、校验、版本、迁移、保存与损坏恢复。
