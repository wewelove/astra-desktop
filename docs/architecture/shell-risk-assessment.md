# Astra Desktop — GPUI Shell 技术风险评估 (P0-06)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 4.6 节（Shell 当前技术风险）、第 7.2 节 P0-06  
**评估日期：** 2026-12-18  
**依赖版本：** gpui-kit 1.0.0、gpui-shell 1.0.0、gpui 0.3.0、Rust 1.100.1  
**证据原则：** 所有结论来自锁定版本的真实源码/文档或本机实测；未实测项一律显式标注，不虚构数字。

---

## 1. 摘要

P0-01~P0-05 已验证 GPUI Shell 的**基础能力可用**：Runtime 加载/错误隔离、HostModule 双向调用、Dock Panel 贡献与卸载均端到端通过。但 Shell 整体仍标记 `preview`，且 Astra 的产品级能力（权限、命令注册、生命周期）不在 Shell 的承诺范围内。本评估按 `实施规划.md` P0-06 的八项要求逐项给出证据与缓解建议。

**总体判断：** 技术路线成立，可进入 P1；但有三项硬约束必须写入架构设计——(1) Runtime 线程绑定，(2) 同进程沙箱不等于 OS 隔离，(3) 权限/命令/生命周期由 Astra 自建，不可假手 Shell。

---

## 2. 风险矩阵

| # | 评估项 | 等级 | 结论 |
|---|---|---|---|
| 1 | Shell Preview / M0 功能差距 | 🟠 高 | 所有 shell 文档 `maturity: [preview]`；部分贡献注册/管理能力未完成 |
| 2 | Runtime 线程约束 | 🟠 高 | `Rc<ShellRuntime>` 为 `!Send + !Sync`，只能留在 UI 线程 |
| 3 | 二进制体积影响 | 🟡 中 | debug 实测约 59 MiB/二进制；release 未实测 |
| 4 | 权限模型差距 | 🟠 高 | Shell Capability 是底层能力控制，Astra 产品级权限系统（P3）尚未实现 |
| 5 | 命令与快捷键贡献能力差距 | 🟡 中 | 底层 `bind_keys`/`on_action` 可用，但 Astra 命令注册表需自建 |
| 6 | 跨平台差异 | 🟡 中 | 仅 Windows 实测；Direct Composition 禁用导致重绘延迟 |
| 7 | 性能初步测量 | 🟡 中 | 无基准实测数据；QuickJS 无 JIT，存在结构性开销 |
| 8 | 可替代方案 | 🟢 低 | 三种插件模式 + GPUI Fast 后端均为已规划退路 |

---

## 3. 逐项证据与建议

### 3.1 Shell Preview / M0 功能差距 🟠 高

**证据：**
- `website/shell/` 下 `dock.md`、`api.md`、`styling.md`、`getting-started.md`、`state.md`、`overlays.md`、`dependencies.md`、`capabilities.md` 全部标注 `maturity: [preview]`。
- `实施规划.md:889-903`：Shell 文档描述基础 Runtime、插件加载、Capability、Dock Panel、HostModule，但明确指出部分插件贡献注册和管理能力仍未完成；要求不得假设完整权限审批 UI、完整命令注册和快捷键贡献机制、Astra 生命周期管理已由 Shell 实现；不得把同进程沙箱等同于 OS 进程隔离。
- `website/shell/overlays.md:235`：dedicated tooltip 与 context-menu API 尚未暴露。
- `website/shell/dock.md:45`：base 不画任何 chrome，tab bar / dock frame / drag handle 全部由脚本返回元素——这是设计特性，但意味着 Astra 必须自建所有面板外观。

**建议：**
- 把 Shell 定位为「UI 脚本运行时 + 受控宿主桥」，不当作完整插件市场平台。
- 对 Shell 暴露面做版本锁定与回归清单；升级 gpui-shell 时重跑 P0 全部 PoC。
- P1 起所有 UI 外观由 Astra 的 `adapters/ui-gpui` 统一承担，不复用 Shell 示例的临时样式。

### 3.2 Runtime 线程约束 🟠 高

**证据：**
- `adapters/ui-gpui/src/shell/runtime_owner.rs:5-7, 23-27`：`ShellRuntime` 是 `Rc`（interior mutability），**既非 `Send` 也非 `Sync`**，必须 living on the thread that owns the `App`。
- 源码锚点：`engine/quickjs/mod.rs` `pub struct ShellRuntime`，`new(cx: &mut App) -> Rc<Self>`（P0-03 已核验）。
- P0-03 实测：在插件 render 中捕获 GPUI `cx` 会触发 `cx is no longer valid: it was captured during an earlier call`，修复方式是用事件回调参数 `(_event, event_cx)` 或 `cx.spawn` / `AsyncContext`（`website/shell/state.md:113-135`）。
- 单测 `runtime_owner_type_exists_and_is_thread_bound` 记录类型契约。

**建议（写入架构硬约束）：**
- `astra-plugin` 只持元数据/状态/权限/生命周期决策，**绝不持有** GPUI Window、Context 或 Shell Runtime（`实施规划.md:220`）。
- Runtime 只存在于 `adapters/ui-gpui` 的 UI 线程；禁止放入 `Arc` 跨线程池共享。
- 所有异步工作用 `cx.spawn` / `AsyncContext`，不使用捕获的 render `cx`。

### 3.3 二进制体积影响 🟡 中

**实测（本机，2026-12-18）：**

| 二进制 | 字节 | 约 MiB | profile |
|---|---|---|---|
| `target\debug\shell-poc.exe` | 62,163,456 | 59.27 | dev（optimized + debuginfo） |
| `target\debug\host-api-poc.exe` | 62,215,168 | 59.33 | dev（optimized + debuginfo） |

**限制声明：** 以上为 **debug** 构建，含调试信息，明显大于 release；未做 release 构建体积测量，**不推断 release 数字**。两个 PoC 二进制共享同一 Shell Runtime，体积不可简单相加。

**建议：**
- 进入发布准备时测量 release + `strip` 后的体积，并对比「含 Shell」与「不含 Shell（仅 Built-in）」两个配置。
- 若体积敏感，评估把 QuickJS 运行时按需加载/动态库化；此为 P4+ 议题，不影响 P1。

### 3.4 权限模型差距 🟠 高

**证据：**
- `website/shell/capabilities.md:10`：脚本默认什么都没有；`Capabilities::default()` 为空集；无文件、剪贴板、进程、网络权限。View 加载时冻结 capabilities（:14）。
- P0 PoC 只授予 `read_roots`（`grant_read_root`），未授予 storage/clipboard/process/network。
- `实施规划.md:255`：QuickJS 能力限制不等于 OS 级进程隔离；不得把同进程脚本沙箱描述为绝对安全边界。
- `实施规划.md:889-903` 与 §5.3/§10：Astra 自己的权限分类/声明/授权/撤销/审计系统属于 P3，尚未实现。
- `docs/architecture/host-module-validation.md`：HostModule 注册表是进程全局的；权限策略须在每个 Host 函数内部检查。

**建议：**
- P3 之前，`astra` HostModule 的每个函数都要显式做最小权限检查，不依赖 Shell 的 Capability 作为产品级授权。
- 高风险/重依赖插件走 Out-of-process 模式（`实施规划.md:232`），不塞进同进程 QuickJS。
- P3 建立「声明权限 ≠ 批准权限 ≠ 运行权限」三态模型与审计日志。

### 3.5 命令与快捷键贡献能力差距 🟡 中

**证据：**
- `website/shell/api.md:145` `bind_keys`、`(:186)` `dispatch_action`、(:620) `on_action("save", ...)`、(:636-649) `cx.bind_keys` + `key_context` 示例——**底层 UI 级能力真实存在**。
- `api.md:649` 限制：`on_action`/`key_context` 等仅在 div/h_flex/v_flex/Button/Link/Checkbox/Switch/Radio/Toggle/Tabs/Tab 上生效，其他组件上不会到达 GPUI，仅记日志——插件 UI 需包装。
- `实施规划.md:899`：不得假设完整命令注册和快捷键贡献机制已存在。
- `实施规划.md:414, 624`：`astra-command` 的命令定义/注册/执行契约由 Astra 自己的命令注册表管理，插件命令不直接复用 Shell 机制。

**建议：**
- Astra 产品级命令模型（命令名、权限要求、可撤销、快捷键映射）自建；Shell 的 `on_action` 只用于插件 View 内部交互。
- 避免把 Shell 的 `bind_keys` 当作 Astra 全局快捷键系统——两者作用域不同，需在 P1-06 明确边界。

### 3.6 跨平台差异 🟡 中

**证据：**
- 本机实测日志（P0-02~P0-05 各次运行）：`gpui_renderer_d3d11::directx_renderer: Direct Composition is disabled.`，GPU 为 `Intel(R) UHD Graphics 630`，Direct3D 11.1。
- 实测现象：点击后界面可能不立即重绘，最小化再打开后可见——记录于 P0-03/P0-04/P0-05 验证文档。
- `实施规划.md` 平台支持：macOS (aarch64/x86_64)、Linux (x86_64)、Windows (x86_64)。

**限制声明：** 仅 Windows + D3D11 环境实测；macOS（Metal）、Linux（Vulkan/OpenGL）**未验证**，不能推断行为一致。

**建议：**
- 把「即时重绘延迟」作为已知限制写入用户文档，P1 GUI 验收时以状态文本/日志为判断依据，不以视觉即时刷新为准。
- CI 需在 macOS/Linux 跑同一组 PoC；重绘问题若在其它平台不复现，则归因为 Windows D3D11 特定问题。

### 3.7 性能初步测量 🟡 中

**限制声明：** 未采集 FPS、帧耗时、内存占用等基准数据，**不给出性能数字**。以下为源码/文档层面的结构性特征。

**证据：**
- `website/shell/state.md:54`：QuickJS 无 JIT（"QuickJS has no JIT to amortize it"）；为 Every View 套 `Proxy` 做自动追踪会在 render 路径上产生永久成本，故采用显式 `notify` 模型。
- `getting-started.md:100`：`render` 只在 View 失效时运行，不是每帧。
- `website/shell/dock.md:160`：chrome 描述按 handler + resolved state 缓存，未变化的帧在 Rust 中重放，不进入 JavaScript。
- `state.md:304`：取消 `cx.sleep` 会让 promise 永久 pending——异步取消语义需在插件生命周期设计中考虑。

**建议：**
- P1 建立性能基线：插件数量、render 频率、chrome 帧重放率、内存增长；用 `gpui-fps`（`getting-started.md:98`）做叠加观测。
- GPUI Fast 后端留到基准测试阶段决定（`实施规划.md:718-727`），当前不启用以降变量。

### 3.8 可替代方案 🟢 低

**来源：** `实施规划.md` §1.4、§4.1、§7.2。

| 方案 | 适用场景 | 状态 |
|---|---|---|
| Rust Built-in | 可信系统级功能、高系统权限 | 已规划；编译进主程序 |
| GPUI Shell Plugin | 普通扩展、脚本面板、轻量业务 | 本 P0 验证通过 |
| Out-of-process Plugin | 高风险/重依赖/需崩溃隔离 | 已规划；独立进程 |
| GPUI Fast 后端 | 性能替代 | 留待基准测试后决定 |
| Rune | — | **已排除**，不保留兼容层 |

**建议：** 三种插件模式并存是已定架构，不需要在 P1 重新选型；当某插件触及权限/稳定性边界时，按模式迁移而非强行扩展同进程 Shell 能力。

---

## 4. 已验证 / 未验证边界

**已实证（P0-01~P0-05）：** 依赖真实性、窗口启动退出、JS 执行与错误隔离、Context 生命周期约束、HostModule 调用/参数/错误返回、Dock 面板贡献与 `remove_panel` 卸载。

**未实测（明确声明）：**
- release 二进制体积
- macOS / Linux 跨平台行为
- FPS / 帧耗时 / 内存基准
- 完整插件卸载生命周期（任务取消 + 模块撤销，属 P2）
- 权限审批 UI、产品级命令注册表（属 P1/P3）

---

## 5. 结论

P0-06 完成。八项风险均有真实证据或明确的未实测声明。GPUI Shell 可作为 Astra 的 UI 脚本运行时继续推进 P1，但必须同时落实三条架构硬约束：**Runtime 线程绑定**、**沙箱非 OS 隔离**、**权限/命令/生命周期由 Astra 自建**。下一步按 `实施规划.md` 进入 P1，并优先处理 §3.1/§3.2/§3.4 三项高风险项的架构落地。
