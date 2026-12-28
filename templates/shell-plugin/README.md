# GPUI Shell 插件模板（P7-01）

## 使用

1. 复制本目录到 `plugins/<your-plugin-id>/`。
2. 修改 `astra-plugin.json`：ID、显示名、权限、API 兼容范围。
3. 修改 `main.js`：默认导出一个继承 `View` 的类。
4. 用开发者工具校验：`astra-plugin-tools validate plugins/<id>/astra-plugin.json`。
5. 本地调试：由 Astra 主进程加载该目录（P0-03/05 已验证 Shell Runtime 加载方式）。

## 类型生成

`gpui-kit.d.ts` **不要手工维护**：由锁定版本的 `gpui-shell` 运行时通过
`gpui-shell types` 生成。生成的文件反映当前实际 API，避免与实际 API 脱节。
每次升级锁定版本后重新生成。

## 已验证 API 参考

- `plugins/examples/hello-panel/`：基础 View + Button + event_cx。
- `plugins/examples/dock-panel/`：DockArea 面板贡献 + remove_panel 卸载。
- `plugins/examples/p5-*`：P4 Host API 调用示例。
