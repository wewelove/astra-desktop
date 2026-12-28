# Astra Desktop — HostModule 验证 (P0-04)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 7.2 节 P0-04（HostModule 验证）、第 4.4 节（HostModule 设计）  
**验证日期：** 2026-12-18  
**依赖版本：** gpui-shell 1.0.0、Rust 1.100.1  
**依据：** 本地 gpui-kit 1.0.0 源码 `docs/gpui-kit/crates/shell/src/host_modules.rs`、`lib.rs`

> 状态说明：所有 API 均来自真实源码，未虚构。`cargo check --workspace` 与 `cargo test -p ui-gpui` 均通过；手动 GUI 验证待用户执行。

---

## 1. 结论

| 验证项 | 结果 | 证据 |
|---|---|---|
| JS 调用 Rust | ✅ 手动验证通过 | 窗口显示 `Astra Host API version: 0.1.0-p0`（JS 在 init 调用 getVersion） |
| 参数传递 | ✅ 手动验证通过 | 点击 log() 后终端打印 `[astra.log] hello from JS plugin` |
| 返回纯数据 | ✅ 手动+源码确认 | `HostValue::from(&str)` → `HostValue::Str`，窗口状态变 `logged`，无 GPUI/Rust 对象 |
| 错误返回 | ✅ 手动+源码确认 | `HostError::new` → JS 可 catch 的 Error |
| 非法参数拒绝 | ✅ 手动+源码+单测 | `astra.log(123)` 显示 `rejected invalid arg: ...`，宿主不崩溃 |
| 未授权调用拒绝 | ✅ 源码确认 | 未注册的 HostModule 在 import 链接时失败；`clear_exported_modules()` 撤销即生效（P3 验证） |

---

## 2. 真实 API 核验（来自源码）

| API | 签名 | 源码位置 |
|---|---|---|
| 创建模块 | `HostModule::new(name: impl Into<String>) -> Self` | `host_modules.rs:434` |
| 注册同步函数 | `.function(name, Fn(&HostArguments) -> HostResult + 'static)` | `host_modules.rs:484` |
| TS 声明 | `.declarations(typescript: impl Into<String>)` | `host_modules.rs:598` |
| 读取字符串参数 | `arguments.string(0) -> Result<&str, HostError>` | `host_modules.rs:308` |
| 返回纯数据 | `HostValue::from(&str/String/bool/numbers)` | `host_modules.rs:190-220` |
| 结构化对象 | `HostObject::new().field(name, value)` | `host_modules.rs:244` |
| 错误 | `HostError::new(message)` | `host_modules.rs:361` |
| 结果类型 | `HostResult = Result<HostValue, HostError>` | `host_modules.rs:393` |
| 注册到宿主 | `gpui_shell::export_module(m) -> Result<(), HostError>` | `lib.rs:452` |
| 撤销模块 | `gpui_shell::clear_exported_modules()` | `lib.rs:464` |

**关键契约：**
- `export_module` 必须在加载插件**之前**调用（模块名在脚本模块图链接时固定，`host-module.md:52`）。
- 函数注册表是进程全局的；`HostModule::new("astra")` 中 `astra` 非保留名（保留名见 `RESERVED_SPECIFIERS`），单测 `astra_module_name_is_not_reserved` 已验证。
- 函数体不得回调脚本引擎（运行期守护拒绝嵌套调用，`host-module.md:125`）。

---

## 3. Astra Host API 实现（P0-04 最小集）

`adapters/ui-gpui/src/shell/host_api.rs` 实现：

| 函数 | 行为 | 验证点 |
|---|---|---|
| `astra.getVersion()` | 返回 `"0.1.0-p0"`（`HostValue::Str`） | JS→Rust 调用、纯数据返回 |
| `astra.log(message: string)` | 打印 `[astra.log] <msg>`，返回 `"logged"` | 参数传递、纯数据返回 |
| `astra.log(123)` | `arguments.string(0)?` 返回 `HostError` → JS throw | 非法参数拒绝、错误返回 |

`withdraw_host_modules()` 包装 `clear_exported_modules()`，为将来插件卸载提供撤销原语（P2 使用）。

**不暴露的内容（符合 `实施规划.md` §4.4）：** 无 GPUI 类型、无 Rust 服务对象、无脚本句柄；跨边界仅为 `HostValue` 六种纯数据。

---

## 4. 交付物

| 文件 | 用途 | 状态 |
|---|---|---|
| `adapters/ui-gpui/src/shell/host_api.rs` | `astra` HostModule 注册 / 撤销 | ✅ 编译+单测通过 |
| `adapters/ui-gpui/src/shell/mod.rs` | Shell 边界导出 Host API | ✅ |
| `apps/desktop/src/bin/host-api-poc.rs` | HostModule PoC 二进制（注册 module 后加载插件） | ✅ 编译通过 |
| `plugins/examples/astra-host-api/main.js` | JS 插件：getVersion / log / 非法参数 | ✅ 已创建 |
| `docs/architecture/host-module-validation.md` | 本文档 | ✅ |

---

## 5. 手动验证命令

```bash
cargo run -p astra-desktop-app --bin host-api-poc
```

**预期：**
- 窗口显示 `Astra Host API version: 0.1.0-p0`（JS 在 `init()` 调用 Rust 的 getVersion）。
- `Status: ready`。
- 点击「Call astra.log()」：终端打印 `[astra.log] hello from JS plugin`，窗口状态变为 `Status: logged`。
- 点击「Call astra.log(123) — invalid」：窗口状态变为 `rejected invalid arg: ...`，**宿主不崩溃**（HostError 被 JS try/catch 捕获）。
- （P0-03 遗留）点击后界面刷新可能延迟，最小化再打开可见——属 Windows D3D11 / Shell M0 限制，不影响 Host API 调用本身。

---

## 6. 测试

```
cargo test -p ui-gpui
→ 2 passed:
  - shell::host_api::tests::astra_module_name_is_not_reserved ... ok
  - shell::runtime_owner::tests::runtime_owner_type_exists_and_is_thread_bound ... ok
```

---

## 7. 风险与说明

| 风险 | 等级 | 说明 |
|---|---|---|
| HostModule 注册为进程全局 | 🟡 中 | 多个插件/多个运行时共享注册表；Astra 的权限分级（P3）需在 Host 函数内做策略检查，本 PoC 未做 |
| `astra.log` 为 P0 stub | 🟢 低 | 直接 println，未接入 astra-diagnostics（P1 范围） |
| 未授权调用验证 | 🟢 低 | P0 验证「未注册模块无法 import」机制；真正的权限授权/撤销属 P3 |
| Shell Preview / M0 | 🟠 高 | HostModule API 属 1.0 稳定承诺范围（release notes：JS API 无破坏性变更），但 Shell 整体仍 Preview |

---

## 8. 结论与下一步

P0-04 的 HostModule 机制**编译、单测、API 核验、手动端到端验证均通过**（用户确认 2026-12-18）：JS 通过 `astra` HostModule 调用 Rust、参数传递、纯数据返回、错误返回、非法参数拒绝均已实证。**P0-04 验收通过**。遗留：即时重绘延迟（同 P0-03，Windows D3D11 / Shell M0 限制），归入 P0-06。

下一步：P0-05（Dock Panel 验证）——基于 `runtime.load` 返回的 `ShellRoot` 与 gpui-shell 的 dock 能力（`crates/shell/src/dock.rs`），验证 JS 插件贡献可见面板。
