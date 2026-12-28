# Astra Desktop — Workspace 工程基座 (P1-01)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 8.2 节 P1-01（Workspace 建设）、第 1.3/2.3/2.4 节  
**实施日期：** 2026-12-18  
**范围：** 仅 P1-01；P1-02~P1-09 未实现

---

## 1. 目标与策略

P1-01 要求：统一版本、统一 lint、统一 feature、清晰内部依赖、禁止循环依赖、所有 crate 可独立测试。

**执行策略（经用户确认）：逐步执行，只创建 P1 阶段真正用到的 crate（带真实内容，不建空壳）。**

规划目标共有 17 个 crate；P1 阶段需要 8 个核心 crate（`astra-core`、`astra-config`、`astra-diagnostics`、`astra-event`、`astra-command`、`astra-storage`、`astra-workspace`、`astra-application`）。本子任务只创建第一个基础 crate `astra-core`，其余在各自子任务中创建——避免一次性建 17 个空壳，符合"不创建空/unused crates、不大规模修改项目"的项目规则。

---

## 2. 统一配置

| 配置项 | 位置 | 说明 |
|---|---|---|
| 版本 | `[workspace.package] version = "0.1.0"` | 所有 crate 用 `version.workspace = true` 继承 |
| Edition | `[workspace.package] edition = "2024"` | 所有 crate 用 `edition.workspace = true` 继承 |
| 发布策略 | `[workspace.package] publish = false` | 内部 crate 不发布 |
| Lint（Rust） | `[workspace.lints.rust]`：`unsafe_code = "forbid"`、`missing_docs = "warn"` | 所有 crate 用 `[lints] workspace = true` 继承 |
| Lint（Clippy） | `[workspace.lints.clippy]`：`all = warn` | 只启稳定低噪音 lint，不启 pedantic |
| 格式 | `rustfmt.toml`：`edition = 2024`、`max_width = 100` | 移除 nightly-only 的 `imports_granularity`，使 stable `cargo fmt --check` 干净通过 |
| 依赖版本 | `[workspace.dependencies]`：`gpui-kit = "=1.0.0"`、`gpui-shell = "=1.0.0"`、`astra-core = { path = ... }` | P0 锁定的真实版本不变 |

---

## 3. 当前 crate 结构

| 成员 | 包名 | 职责 | 依赖 |
|---|---|---|---|
| `crates/astra-core` | `astra-core` | 基础 ID、通用类型（P1-03 将加入错误体系） | 无 |
| `adapters/ui-gpui` | `ui-gpui` | GPUI Kit UI、Dock、Panel、Shell Owner | gpui-kit、gpui-shell |
| `apps/desktop` | `astra-desktop-app` | Composition Root / bootstrap | gpui-kit、gpui-shell、ui-gpui |
| （根） | `astra-desktop` | workspace 根包（空 lib） | 无 |

**依赖图（无循环）：**

```text
apps/desktop (astra-desktop-app)
  └── ui-gpui
        ├── gpui-kit  (=1.0.0)
        └── gpui-shell (=1.0.0)

crates/astra-core   → 无依赖
(astra-core 将由 P1-03+ 的核心 crate 引用)
```

**架构约束符合性：**
- `astra-core` 不依赖 GPUI / GPUI Kit / GPUI Shell / 平台 API（§1.3）。
- Shell Runtime 仍只由 `adapters/ui-gpui` 的 `ShellRuntimeOwner` 持有（§1.3）。
- 根包不再重复 pin gpui 依赖——该角色已由 workspace 成员承担。

---

## 4. astra-core 内容（真实内容，非空壳）

| 项 | 说明 |
|---|---|
| `Id` | `u64` newtype，`from_u64` / `as_u64`，实现 `Display` / `Debug` |
| `new_id()` | 进程内单调递增 ID 生成器（`AtomicU64`，Relaxed） |
| 单元测试 | 3 个：唯一性、u64 往返、Display/Debug 格式 |

错误类型体系属于 P1-03，未在此处提前实现。

---

## 5. 验证结果

| 命令 | 结果 |
|---|---|
| `cargo check --workspace` | ✅ 通过（4 crate check） |
| `cargo test --workspace` | ✅ 5 tests passed（astra-core 3 + ui-gpui 2） |
| `cargo fmt --check` | ✅ 通过 |
| `cargo clippy --workspace` | ✅ 通过（无代码 lint 警告） |

**已知过渡警告：** `unused workspace dependency astra-core`——当前尚无 crate 引用它；P1-03 创建依赖 `astra-core` 的 crate 后自然消失。已保留 workspace 统一声明以维持"统一依赖版本"的架构意图。

---

## 6. 结论与下一步

P1-01 完成：统一 workspace 基座建立，第一个基础 crate `astra-core` 带真实内容与单测，全部编译/测试/格式/clippy 验证通过。未创建空壳 crate，未大规模改造项目。

**顺序建议：** P1-02（应用启动流程）在规划中列于 P1-03~P1-08 之前，但它需要编排所有核心服务。建议两种处理方式之一：
1. P1-02 先定义**启动/关闭阶段契约与顺序骨架**（可测试），不依赖具体服务；待 P1-03~P1-08 完成后再接入实现。
2. 把 P1-02 移到 P1-08 之后执行，避免空编排。

下一步由用户决定 P1-02 的执行方式。
