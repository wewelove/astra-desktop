# Astra Desktop 发布流程（P7-07）

## 1. 版本管理

- 工作区版本在根 `Cargo.toml` 的 `[workspace.package] version` 中统一管理。
- 工具链锁定在 `rust-toolchain.toml`（当前 1.100.1），依赖版本锁定在 `Cargo.lock`。
- 版本语义：MVP 阶段使用 `0.x`；API 兼容规则见 `docs/architecture/host-api.md` §3/§11。

## 2. 发布前检查（CI 自动执行）

`.github/workflows/ci.yml` 在 Windows/macOS/Linux 上执行：

- `cargo fmt --check`
- `cargo clippy --workspace --all-targets`
- `cargo test --workspace`
- `cargo build --release --workspace`（产物上传为 artifact）

## 3. Release Notes

每次发布需包含：版本号、变更摘要、已知问题（如 Windows D3D11 重绘延迟、Shell M0 限制）、
平台支持状态（见 `docs/reports/platform-validation.md`）。不得声称未实测平台已通过。

## 4. 安装包生成

### 4.1 工具与配置

使用 `cargo-packager` 生成本地安装包，配置文件位于根目录 `Cargo.toml` 的 `[package.metadata.packager]` 部分。

**支持的格式：**
- **Windows:** NSIS (.exe)，MSI (.msi) 需要 WiX Toolset
- **macOS:** App (.app)，DMG (.dmg)
- **Linux:** DEB (.deb)，AppImage (.AppImage)，RPM (需配置)

**包含的二进制文件：**
- `astra-desktop` - 主桌面应用
- `astra-plugin-host` - 插件宿主进程
- `astra-plugin-tools` - 开发者工具 CLI

### 4.2 生成步骤

1. **安装工具（首次）：**
   ```bash
   cargo install cargo-packager --locked
   ```

2. **构建 Release：**
   ```bash
   cargo build --release --workspace
   ```

3. **生成安装包：**
   ```bash
   # 当前平台所有格式
   cargo packager --release --formats all
   
   # 或指定格式
   cargo packager --release --formats nsis    # Windows
   cargo packager --release --formats dmg     # macOS
   cargo packager --release --formats deb,appimage  # Linux
   ```

4. **产物位置：**
   ```
   target/release/bundle/
   ├── nsis/Astra Desktop_0.1.0_x64-setup.exe
   ├── deb/astra-desktop_0.1.0_amd64.deb
   └── appimage/Astra_Desktop-0.1.0.x86_64.AppImage
   ```

### 4.3 快速脚本

项目根目录提供了便捷脚本：

**Windows:**
```batch
package.bat nsis
```

**Linux/macOS:**
```bash
./package.sh deb
```

### 4.4 详细文档

完整的打包指南（包括平台注意事项、代码签名、故障排除）见：
`docs/packaging-guide.md`

## 5. 复现与校验

- 依赖锁定：`Cargo.lock` + `rust-toolchain.toml` 保证构建输入确定。
- 复现命令：`cargo build --release --workspace`（在锁定工具链下）。
- 产物哈希记录与签名：待实现（见下文"待完成"）。

## 6. 待完成

- ~~安装包生成与安装/卸载验证~~ ✅ 已实现（使用 cargo-packager）
- 发布产物签名与哈希清单（代码签名已支持，哈希清单待实现）
- macOS 公证评估
- 跨平台 GUI 冒烟测试纳入 CI
- 在线插件市场与供应链安全设计
