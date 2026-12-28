# Astra Desktop 插件开发指南（P7-01/P7-02）

## 1. 两种插件运行时

| 类型 | `plugin_type` | 运行方式 | 模板 |
|---|---|---|---|
| GPUI Shell（同进程） | `gpui-shell` | JS/TS 脚本，通过 `gpui-kit` / `gpui-base` 贡献 View/Dock 面板 | `templates/shell-plugin/` |
| 独立进程 | `out-of-process` | 独立二进制，通过 TCP loopback IPC 与主进程通信 | `templates/process-plugin/` |

Rust 内建插件（`rust-builtin`）由宿主代码注册，不使用上述模板。

## 2. 创建插件

1. 复制对应模板到 `plugins/<your-plugin-id>/`。
2. 编辑 `astra-plugin.json`：ID 必须是小写点分命名空间（如 `com.astra.foo`）；
   `astra_api` 必须与当前 Host API 兼容（当前 `0.1`，即 `major=0, minor=1`）。
3. 编辑 `main.js`（Shell 插件）：默认导出继承 `View` 的类；事件处理器使用
   `event_cx` 而非 `render(cx)` 捕获的 `cx`（后者在处理器中已失效，P0-03 已验证）。
4. 校验：

```text
astra-plugin-tools validate plugins/<id>/astra-plugin.json
astra-plugin-tools check-api 0.1
astra-plugin-tools check-permission plugins/<id>/astra-plugin.json plugin.info
astra-plugin-tools checksum plugins/<id>
```

## 3. 类型生成（P7-01）

`gpui-kit.d.ts` 由**锁定版本的 gpui-shell 运行时**生成，入口为
`gpui-shell types`。不要手工维护一份与实际 API 脱节的类型定义；
每次升级锁定版本后重新生成。模板中不包含手工维护的 `.d.ts`。

## 4. Host API（P4）

Shell 插件从 `astra` HostModule 导入受控 API：

```js
import { getVersion, pluginGetInfo, commandExecute, storageGet, storageSet } from "astra";
```

- 所有非公开 API 在执行前由主进程 `PermissionManager` 检查权限（含审计）。
- 返回值为纯 JSON，不暴露 Rust 内部对象或 GPUI 类型。
- 权限不足返回结构化错误，不会导致宿主崩溃。

示例：`plugins/examples/p5-workspace-inspector/`、`p5-command-demo/`、`p5-storage-demo/`。

## 5. 本地调试

- Shell 插件：由 Astra 主进程加载插件目录（P0-03/P0-05 已验证加载与 Dock 面板方式）。
- 进程插件：`plugins/examples/process-echo/` + `cargo test -p astra-plugin-host`。
- 日志：使用 `astra.log(message)`（P0-04 已验证）输出诊断。

## 6. 安装/升级（P7-03）

```rust
use astra_plugin_install::PluginInstaller;
let installer = PluginInstaller::new("astra-data/plugins-installed");
installer.install(&manifest, std::path::Path::new("plugins/com.astra.foo"))?;
installer.verify("com.astra.foo")?;
installer.upgrade(&new_manifest, std::path::Path::new("build/com.astra.foo"))?;
installer.rollback("com.astra.foo")?;
```

- 升级会备份旧版本、标记 `needs_permission_review = true`（提醒上层重新审查权限）。
- 完整性校验使用 FNV-1a 校验和（非加密签名）；在线市场/签名/供应链安全需另行设计。

## 7. 已验证能力边界

- Windows 开发平台：编译、单测、TCP loopback 端到端已通过。
- macOS/Linux：未做平台验收（见 docs/architecture/platform-validation.md）。
- 性能：无基准设备与预算，未设定/未编造性能目标（见 docs/architecture/performance-baseline.md）。
