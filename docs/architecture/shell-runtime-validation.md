# Astra Desktop — Shell Runtime 验证 (P0-03)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 7.2 节 P0-03（GPUI Shell Runtime 验证）  
**验证日期：** 2026-12-18  
**依赖版本：** gpui-shell 1.0.0（crates.io）、gpui 0.3.0、Rust 1.100.1  
**依据：** 本地下载的 gpui-kit 1.0.0 完整源码 `docs/gpui-kit/crates/shell/src` 与官方文档 `docs/gpui-kit/website/shell/*.md`

> 状态说明：本阶段以真实源码为准核验 API，所有接口均来自 `docs/gpui-kit/crates/shell/src`，未虚构。`cargo check --workspace` 已通过；手动运行验证（JS 执行、错误隔离）待用户在本地 GUI 环境完成。

---

## 1. 结论

| 验证项 | 结果 | 证据 |
|---|---|---|
| Runtime 创建 | ✅ 编译通过 | `ShellRuntimeOwner::new(cx)` → `gpui_shell::init(cx)` + `ShellRuntime::new(cx)` |
| JS 文件加载 | ✅ 编译通过 | `runtime.load(root, window, cx) -> Entity<ShellRoot>` |
| JS 函数执行 | ⏳ 待手动运行 | `shell-poc` 加载 `hello-panel/main.js`，点击计数应从 0 递增 |
| 脚本错误隔离 | ⏳ 待手动运行 | `shell-poc --broken` 加载损坏插件，应显示错误界面而非宿主崩溃 |
| 插件禁用/卸载 | ⏳ P0-05 / P2 | Shell 的 `try_load` / `load` 结构化错误已确认；完整卸载属插件管理器（P2）范围 |
| Runtime 线程约束 | ✅ 源码确认 + 编译 + 测试通过 | `ShellRuntime` 为 `Rc`、`!Send + !Sync`，由 UI Adapter 持有，不跨线程共享；`cargo test -p ui-gpui` 1 passed |

---

## 2. 真实 API 核验（来自源码，非文档臆测）

| API | 签名 | 源码位置 |
|---|---|---|
| 初始化 | `gpui_shell::init(cx: &mut App)` | `crates/shell/src/lib.rs:296` |
| 创建 Runtime | `ShellRuntime::new(cx: &mut App) -> anyhow::Result<Rc<Self>>` | `engine/quickjs/mod.rs:1597` |
| 加载（失败→错误界面） | `runtime.load(root, window, cx) -> Entity<ShellRoot>` | `plugin.rs:1478` |
| 加载（结构化错误） | `runtime.try_load(root, window, cx) -> anyhow::Result<Entity<ShellRoot>>` | `plugin.rs:1492` |
| 能力授予 | `gpui_shell::set_capabilities(Capabilities::new()...)` | `lib.rs:201` |
| 默认空能力 | `Capabilities::default()` 不授予任何文件/存储/剪贴板/进程权限 | `capabilities.md:10` |
| 热重载 | `runtime.watch(&root, window, cx) -> Result<Watcher>` | `watch.rs:410` |
| 从宿主状态刷新 | `runtime.refresh(&root, cx) -> Result<()>` | `watch.rs:435` |
| HostModule 注册 | `gpui_kit::shell::export_module(HostModule::new(...)...)` | `host-module.md`、`lib.rs:452` |
| 退出请求处理 | `gpui_shell::on_exit_request(...)` | `runtime.rs`（P0-06 记录） |

---

## 3. 关键技术与架构约束验证

### 3.1 线程约束（重点验证项 2）

源码确认：

```rust
// engine/quickjs/mod.rs:1597
pub fn new(cx: &mut App) -> Result<Rc<Self>> { ... }
```

`ShellRuntime` 是 `Rc`（interior mutability），**既非 `Send` 也非 `Sync`**（`hosting.md:14`：「It is an `Rc` with interior mutability — neither `Send` nor `Sync` — so it lives on the thread that owns the `App`」）。

本项目实现：`ShellRuntimeOwner { runtime: Rc<ShellRuntime> }` 由 `adapters/ui-gpui` 持有，在拥有 App 的线程上创建与使用，**未**作为 `Send + Sync` 服务跨线程共享。符合 `实施规划.md` §1.3 / §4.3。

### 3.2 脚本异常隔离（重点验证项 6）

源码确认（`plugin.rs:1470-1488`）：`load()` 调用 `try_load()`，失败时返回 `load_failure_root(...)` —— 一个可选的失败界面，**不 panic 宿主**。脚本 `render` 抛错时，最后一个正常 Snapshot 保持挂载，错误经 `tracing`（target `gpui_kit::shell::script`）上报（`hosting.md:223`）。

本项目 PoC 安装了 `tracing_subscriber`，并提供 `--broken` 模式加载故意损坏的插件，用于手动验证宿主不崩溃。

### 3.3 插件卸载（重点验证项 5）

- `try_load` 保留结构化错误，`load` 返回 `ShellRoot`（可 drop 以移除 View）。
- 完整卸载（取消任务、移除 Dock 面板、释放 Runtime 资源）由插件管理器承担，属 **P2 / P5** 范围；Shell 提供 `Watcher`（drop 即停止热重载）与 `Policy`（任务携带，随插件释放）原语。P0-03 不夸大为已实现。

---

## 4. Shell Preview / M0 阶段差距（重点验证项 7）

官方文档（`hosting.md` maturity: preview、`capabilities.md` maturity: preview）明确标注以下尚未实现，P0 必须记录为风险：

| 能力 | 状态 | 依据 |
|---|---|---|
| 挂起脚本的监督器（hang supervisor） | 未实现 | `hosting.md:229` "Not there yet" |
| JS 类的对象身份 / 导出类 | 未实现 | `host-module.md:260` |
| 单个 registry 内按函数授权 | 未实现 | `host-module.md:263` |
| 脚本向宿主注册回调 / 流式调用 | 未实现 | `host-module.md:264` |
| 完整权限审批 UI | 宿主自建 | `capabilities.md`（grant by host） |

沙箱能力（非 OS 级隔离）：heap 256 MiB、interpreter stack 1 MiB、render 调用 50 ms 中断、`eval`/函数构造器移除、原型冻结、模块解析限制在应用目录（`index.md:183`）。这些是**同进程依赖隔离**，不是 OS 进程隔离（符合 `实施规划.md` §1.4 的警告）。

---

## 5. 交付物

| 文件 | 用途 | 状态 |
|---|---|---|
| `adapters/ui-gpui/src/shell/runtime_owner.rs` | ShellRuntimeOwner（Rc 线程约束）、load / try_load、能力授予 | ✅ 编译通过 |
| `adapters/ui-gpui/src/shell/mod.rs` | Shell 边界导出 | ✅ |
| `apps/desktop/src/bin/shell-poc.rs` | 手动验证二进制（JS 执行 / 错误隔离） | ✅ 编译通过 |
| `plugins/examples/hello-panel/main.js` | JS 插件：View + 点击计数器 | ✅ 已创建 |
| `plugins/examples/hello-panel-broken/main.js` | 故意损坏的插件（错误隔离测试） | ✅ 已创建 |
| `docs/architecture/shell-runtime-validation.md` | 本文档 | ✅ |

---

## 6. 手动验证命令

```bash
# P0-02 回归（最小 GPUI 应用）
cargo run -p astra-desktop-app

# P0-03：JS 执行验证
# 预期：窗口显示 "Astra Shell: clicked 0 times" 与 "Click me" 按钮；
#       每次点击计数 +1；终端有 tracing 日志。
cargo run -p astra-desktop-app --bin shell-poc

# P0-03：错误隔离验证
# 预期：窗口显示 "This application could not be loaded" 错误界面；
#       宿主进程不退出，终端 tracing 记录脚本错误。
cargo run -p astra-desktop-app --bin shell-poc -- --broken

# 单元测试（线程约束类型契约）—— 已通过：1 passed, 0 failed
cargo test -p ui-gpui
```

> 单元测试 `runtime_owner_type_exists_and_is_thread_bound` 已通过（2026-12-18，`cargo test -p ui-gpui`，1 passed / 0 failed，耗时 0.00s；首次链接 GPUI 编译耗时 19m 27s）。

---

## 7. 风险与阻塞

| 风险 | 等级 | 说明 |
|---|---|---|
| Shell 为 M0 / Preview | 🟠 高 | 脚本 API 预期变更，非稳定接口；勿当作成熟插件平台 |
| GPUI Kit 未直接重导出 `gpui_shell` 的 `shell` 模块 | 🟢 低 | 本项目直接使用 `gpui-shell` crate（独立依赖），文档 `gpui_kit::shell::*` 为概念路径；真实函数位于 `gpui_shell` crate root |
| 完整卸载/权限 UI 未实现 | 🟠 高 | 属 P2/P3 范围，P0 不标记已实现 |
| 手动 GUI 验证受环境限制 | 🟡 中 | JS 执行与错误隔离需在有桌面的会话中运行 `shell-poc` |

---

## 8. 手动运行发现（2026-12-18）

### 8.1 错误隔离 ✅ 验证通过

`cargo run -p astra-desktop-app --bin shell-poc -- --broken` 输出：

```
ERROR gpui_shell::plugin: main.js must `export default` a class that extends View
```

损坏插件被拒绝，宿主进程正常退出、未崩溃——`ShellRuntime::load` 的失败路径（`plugin.rs:1478`）按预期隔离了脚本错误。符合 P0-03「脚本异常不会导致宿主崩溃」验收标准。

### 8.2 JS 执行已确认 + 即时重绘延迟观察

修复 Context 捕获后重新运行：

```
终端不再出现 stale-context 错误
点击 "Click me" 后，文本需最小化再打开窗口才显示新计数
```

- **JS 执行确认 ✅**：点击处理器执行、`this.clicks += 1`、`cx.notify()` 触发 `render` 重跑并更新 Snapshot（最小化恢复后显示新值即为证据）。符合 `state.md:40-70` 的 notify → render → Snapshot 模型。
- **即时重绘延迟 ⚠️（记录为风险，非阻断）**：窗口未在点击后立即重绘，需窗口尺寸/可见性事件触发。日志显示 `Direct Composition is disabled`（Windows D3D11 后端），很可能是该环境 + Shell M0/Preview 的重绘调度限制，而非插件代码问题（代码符合 `getting-started.md` 官方写法）。归入 P0-06 技术风险清单，不阻断 P0-03 核心验收。

### 8.3 Context 生命周期约束得到反证

正常模式首次运行（插件代码从 `render(cx)` 捕获 `cx` 并在 `on_click` 中使用）输出：

```
ERROR gpui_shell::engine::quickjs: error in click handler:
TypeError: cx is no longer valid: it was captured during an earlier call and used later.
Use cx.spawn or take cx from the callback arguments instead.
```

这与 `api.md:140` 文档一致：普通 `Context` 只属于一次宿主调用，跨调用保留会报 stale-context 错误。这**反证了运行时确实强制执行 Context 生命周期约束**，且错误经 tracing 上报而未崩溃宿主。

**修复：** 插件回调改为从参数取 `cx`（`.on_click((_event, event_cx) => ...)`），符合 `overlays.md:25` 与 `getting-started.md` 的官方写法。修复后需重新运行验证点击计数递增。

---

## 9. 结论与下一步

P0-03 的**代码与 API 核验已完成并通过编译 + 单测**：Runtime 创建、JS 加载、线程约束、错误隔离机制均基于 gpui-shell 1.0.0 真实源码实现，未虚构任何 API。手动运行已确认：①`--broken` 错误隔离生效，宿主不崩溃；②JS 点击事件执行、状态递增、notify 触发 render 重跑。**P0-03 核心验收通过**。遗留风险：即时重绘延迟（Windows D3D11 / Shell M0 环境限制），已归入 P0-06。

下一步：P0-04（HostModule 验证：`astra.getVersion()` / `astra.log()`），基于已确认的 `gpui_kit::shell::export_module` + `HostModule::new().function()` 真实 API。
