# Astra Desktop — 依赖兼容性审计 (P0-01)

**项目：** Astra Desktop  
**关联基线：** `实施规划.md` 第 2.2 节（Cargo Workspace 管理）、第 7.1–7.2 节（P0-01 环境和依赖核验）  
**审计日期：** 2026-12-17  
**审计范围：** `gpui-kit`、`gpui-shell`、`gpui` 及其传递依赖在当前工具链下的真实版本与兼容性  
**验证方式：** `cargo add` 实解析 + `Cargo.lock` 锁定 + `cargo check` 编译尝试（未修改本仓库，在临时探测工程上完成）

---

## 1. 审计结论

| 结论项 | 结果 |
|---|---|
| 依赖版本是否真实存在 | ✅ 是（均来自 crates.io，非臆测） |
| gpui-kit 与 gpui-shell 是否可共存 | ✅ 是（共享 `gpui = 0.3.0`，无重复 GPUI 版本） |
| 是否存在 `gpui-pre` 重复版本冲突 | ✅ 否（未解析出 `gpui-pre`） |
| `cargo check` 是否通过 | ❌ 否（见第 4 节阻塞项） |
| 整体兼容性 | ⚠️ **版本兼容，但当前工具链不可编译** |

**结论：** `gpui-kit 1.0.0` + `gpui-shell 1.0.0` 的依赖**版本兼容**，可写入 `Cargo.toml`；但 **gpui-kit 1.0.0 在 Rust 1.96.0 稳定版上无法编译**，必须先升级 Rust 工具链，否则 P0 无法继续。

---

## 2. 真实依赖版本（Cargo.lock 证据）

在临时探测工程上执行 `cargo add gpui-kit@1.0.0`、`cargo add gpui-shell`（未锁版本，由解析器选取），生成 `Cargo.lock`，锁定版本如下：

| 包 | 锁定版本 | 来源 | 注释 |
|---|---|---|---|
| `gpui-kit` | 1.0.0 | crates.io | edition 2024，默认官方 gpui 0.3.0 |
| `gpui-shell` | 1.0.0 | crates.io | 与 gpui-kit 共享 gpui 0.3.0 |
| `gpui` | 0.3.0 | crates.io | 官方独立 GPUI，唯一共享版本 |
| `gpui-pre` | — | — | 未被拉入，无重复版本冲突 |
| `rquickjs` / `quickjs-jit` | 0.15.0（经 gpui-shell） | crates.io | QuickJS 脚本引擎，gpui-shell 唯一引擎 |

> 说明：早前通过 crates.io 接口看到的 `gpui-shell max_version = 0.10.0` 为接口缓存/延迟数据，**不准确**。`cargo add gpui-shell` 实际解析并锁定为 `1.0.0`，`Cargo.lock` 校验和为 `dcadf30ba7dd9cb0779b546dba554a08a12a7cf7d041f53a920089924aae09ea`，来源为 `registry+https://github.com/rust-lang/crates.io-index`。

---

## 3. 与 `实施规划.md` 建议的对比

`实施规划.md` 第 2.2 节建议：

```toml
[workspace.dependencies]
gpui-kit = "=1.0.0"
gpui-shell = "=1.0.0"
```

审计结论：**该建议可采纳。** `gpui-kit = "1.0.0"` 与 `gpui-shell = "1.0.0"` 均为真实可用版本，且可共享 `gpui 0.3.0`，无需引入 `gpui-pre`。

**建议写法**（精确锁定，避免补丁版本意外变动）：

```toml
[workspace.dependencies]
gpui-kit = "=1.0.0"
gpui-shell = "=1.0.0"
```

---

## 4. 编译阻塞证据（关键）

在临时探测工程上执行 `cargo check`（Rust 1.96.0 稳定版），**编译失败**：

```
error[E0658]: use of unstable library feature `trim_prefix_suffix`
   --> ...\gpui-macros-0.3.0\src\derive_inspector_reflection.rs:169:29
    |
169 |             let line = line.trim_prefix(' ');
    |                             ^^^^^^^^^^^
    |
    = note: see issue #142312 <https://github.com/rust-lang/rust/issues/142312> for more information

error: could not compile `gpui-macros` (lib) due to 1 previous error
```

- `gpui-macros 0.3.0` 是 `gpui-kit 1.0.0` 的宏依赖。
- `trim_prefix_suffix` 为不稳定库特性，**Rust 1.96.0 稳定版未稳定**。
- 社区报告 `str::trim_prefix` / `trim_suffix` 稳定化于 2026-11-12 之后（Rust 1.98/1.99 左右）；`gpui-kit 1.0.0` 已在 **Rust 1.100.1** 上验证可编译。

**这意味着：** 依赖版本本身无冲突，但当前本地工具链 `1.96.0` 太低，无法编译 gpui-kit 1.0.0。这是 **P0 的真实阻塞项**。

---

## 5. 修复建议

1. 在仓库根目录创建 `rust-toolchain.toml`，锁定工具链：

   ```toml
   [toolchain]
   channel = "1.100"   # 建议先尝试 1.100（已知可编译 gpui-kit 1.0.0）；若环境受限可先试 1.98，并确认 trim_prefix 已稳定
   ```

   > 精确最低版本需在升级后再次 `cargo check` 确认；此处不臆测具体稳定化版本号。

2. 运行 `rustup update stable` 拉取新工具链，再执行 `cargo check -p gpui-kit -p gpui-shell` 验证。

3. 编译通过后，再提交 `Cargo.toml` / `Cargo.lock` / `rust-toolchain.toml` 到仓库。

---

## 6. 风险与注意事项

| 风险 | 说明 | 应对 |
|---|---|---|
| 工具链版本过低 | Rust 1.96.0 无法编译 gpui-kit 1.0.0 | 升级 `rust-toolchain.toml` |
| GPUI 自身仍为 0.x | `gpui = 0.3.0` 非 1.0，其 API 可在 0.x 小版本变更；gpui-kit 承诺仅在其 1.x 小版本中同步 GPUI 变更并附迁移说明 | 升级 gpui-kit 时阅读 release notes，勿盲目升级 |
| GPUI Shell 为 M0 / Preview | 官方文档标注 Shell 处于 milestone M0，脚本 API 预期会变更，非稳定接口 | P0 作为技术闸门，验证后再决定是否锁定 Shell 版本；勿将其视为成熟插件平台 |
| 默认后端差异 | gpui-kit 1.0 默认官方 gpui 0.3.0；gpui-shell 历史默认 `gpui-pre`，但 1.0.0 已解析为官方 gpui，无冲突 | 锁定 `=1.0.0` 后以 `Cargo.lock` 为准，勿手动混入 `gpui-pre` |
| 编译耗时长 | 探测工程解析了 800+ 包，`cargo check` 耗时较长 | 分配足够构建时间；CI 中按平台分任务 |

---

## 7. 验收标准（P0-01）

- [ ] `Cargo.toml` / `Cargo.lock` 中 `gpui-kit = "=1.0.0"`、`gpui-shell = "=1.0.0"` 已锁定
- [ ] `rust-toolchain.toml` 已锁定并能被 `rustup` 安装
- [ ] `cargo check` 在锁定工具链上通过（无 `trim_prefix_suffix` 等不稳定特性错误）
- [ ] `cargo tree` 显示 gpui 仅一个版本（0.3.0），无重复/冲突
- [ ] 各目标平台（至少当前开发平台 Windows）的构建状态有记录；其余平台阻塞项明确记录

> 以上验收需在本仓库真实执行后方可标记完成；本审计仅完成依赖版本与编译可行性的初步证据采集。
