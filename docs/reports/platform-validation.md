# Astra Desktop 跨平台验收记录（P7-05）

**日期：** 2026-12-21  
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

## 3. macOS（未实测）

所有条目 `not-validated`：启动、窗口、权限、文件访问、剪贴板、子进程、签名和公证评估、打包。
std::net 在 macOS 行为一致，但未在本平台运行过测试。

---

## 4. Linux（未实测）

所有条目 `not-validated`：Wayland、X11、文件选择器、剪贴板、子进程、系统依赖、打包。
未区分 Wayland/X11 做独立验证。

---

## 5. 已知限制

- Windows D3D11 / Shell M0：点击状态变更的即时重绘延迟（最小化/恢复后可见），记录为上游限制。
- `shell_capability_for()` 返回 `None`（不假设未验证的 GPUI Shell Capability 字段）。

---

## 6. 下一步

在 macOS/Linux CI runner 上运行 `cargo test --workspace` 与 GUI 冒烟测试后，再更新本报告。
当前不声称三平台均通过。
