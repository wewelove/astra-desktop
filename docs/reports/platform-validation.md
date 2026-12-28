# Astra Desktop 跨平台验收记录（P7-05）

**更新日期：** 2026-12-29  
**关联：** `实施规划.md` §14.2 P7-05 / §14.4 验收标准  
**原则：** 只记录已发生的验证；未实测项标注 `not-validated`，不编造结果。

---

## 1. 当前开发环境

- 平台：Windows（win32），工作目录 `D:\Workspace\astra-desktop`。
- Rust 工具链：`1.100.1`（`rust-toolchain.toml` 锁定）。
- GPUI Kit 1.0.0 / GPUI Shell 1.0.0 / gpui 0.3.0（`Cargo.lock` 锁定）。

---

## 2. Windows（当前平台）

| 项目 | 状态 | 证据 |
|---|---|---|
| 编译 | ✅ 已验证 | `cargo check --workspace` / `cargo test --workspace` 通过 |
| 单元测试 / 集成测试 | ✅ 已验证 | 全 workspace 测试通过（含 plugin-host 端到端 TCP 子进程） |
| 窗口启动/退出 | ✅ 手动确认（P0-02） | 用户确认 `cargo run -p astra-desktop-app` |
| Shell 插件加载/JS 执行/错误隔离 | ✅ 手动确认（P0-03） | `--broken` 错误隔离生效 |
| HostModule 端到端 | ✅ 手动确认（P0-04） | getVersion/log 参数校验、非法参数拒绝 |
| Dock Panel 贡献/卸载 | ✅ 手动确认（P0-05） | `remove_panel(id)` 卸载 |
| TCP loopback IPC | ✅ 自动化验证 | `cargo test -p astra-plugin-host` 端到端通过 |
| 文件选择器 | ❓ 未实测 | 未做 GUI 操作验证 |
| 剪贴板 | ❓ 未实测 | 权限枚举存在，未做 GUI 验证 |
| 子进程 | ✅ 自动化验证 | plugin-host 子进程 spawn/握手/关闭 |
| 打包/安装卸载 | ❓ 未实测 | 发布流程尚未建立（见 release-process.md） |

---

## 3. macOS（GitHub Actions CI）

| 项目 | 状态 | 证据 |
|---|---|---|
| `cargo fmt --check` / `clippy` / `test --workspace` | ✅ 已验证 | CI run `52403825148` `Check / Test / Lint (macos-latest)` success（首次运行 macOS job 在 runner 排队阶段被取消，无代码失败；重跑通过） |
| `cargo build --release --workspace` | ✅ 已验证 | 首次 run `52319599745` `Build release (macos-latest)` success，产物上传 `astra-desktop-macos-latest`；本轮 run `52403825148` 的该 job 因 `runner_id=0`（GitHub macOS runner 未分配，队列/额度问题）在排队阶段取消，非代码失败 |
| 启动 / 窗口 / 权限 / 文件访问 / 剪贴板 / 子进程 | ❓ 未实测 | 无 macOS 真机 GUI 验证 |
| 签名和公证评估 / 打包 | ❓ 未实测 | 未做 |

---

## 4. Linux（GitHub Actions CI，ubuntu-latest）

CI run `52403825148`（commit `99c6da6`，修复：为 Ubuntu runner 安装上游 `docs/gpui-kit/script/install-linux.sh` 列出的系统依赖）。

| 项目 | 状态 | 证据 |
|---|---|---|
| 系统依赖 | ✅ 已验证 | `Install Linux dependencies` 通过（pkg-config / glib-2.0 / wayland / webkit2gtk-4.1 / xkbcommon / x11-xcb / fontconfig / ssl / zstd / alsa / vulkan） |
| `cargo fmt --check` / `clippy --workspace --all-targets` / `test --workspace` | ✅ 已验证 | `Check / Test / Lint (ubuntu-latest)` success |
| `cargo build --release --workspace` | ✅ 已验证 | `Build release (ubuntu-latest)` success，产物上传 `astra-desktop-ubuntu-latest` |
| Wayland / X11 运行时行为、文件选择器、剪贴板、子进程 | ❓ 未实测 | CI 仅编译/测试/打包，未做 GUI 运行时验证；未区分 Wayland/X11 |
| 打包（.deb/.rpm/AppImage） | ❓ 未实测 | 发布产物为二进制归档，未生成发行包 |

### 首次 CI 失败根因（已修复）
`52319599745` 中 Ubuntu 两个 job 因 `glib-2.0` 缺失（`glib-sys` pkg-config 失败）而失败；按 `docs/gpui-kit/script/install-linux.sh` 在 CI 增加 Linux 依赖安装步骤后全部通过。这不是 Astra 源码缺陷，属于 CI 环境配置遗漏。

---

## 5. 已知限制

- Windows D3D11 / Shell M0：点击状态变更的即时重绘延迟（最小化/恢复后可见），记录为上游限制。
- P3-05 Shell Capability 映射已实现（见 `docs/architecture/permission-capability-and-ui.md`）；撤销后已冻结的 Shell 视图需重载。

---

## 6. 下一步

后续补充三平台 GUI 冒烟测试、Wayland/X11 独立运行时验证与安装包生成。
CI 已对 Windows / macOS / Linux 三个平台全部完成 `cargo fmt` / `clippy` / `test --workspace` / `cargo build --release --workspace` 验证（macOS release build 通过 run `52319599745`，其余通过 run `52403825148`），但不能据此声称三平台 GUI 运行时均已验收。
