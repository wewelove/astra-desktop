# Astra Desktop 打包指南

## 概述

本文档说明如何使用 `cargo-packager` 生成 Astra Desktop 的安装包。

## 前置要求

- Rust 工具链 1.100.1（由 `rust-toolchain.toml` 锁定）
- `cargo-packager` 已安装：`cargo install cargo-packager --locked`
- Windows/macOS/Linux 对应平台的构建环境

## 支持的格式

### Windows
- **NSIS (.exe)** - 默认的 Windows 安装包格式
- **MSI (.msi)** - 需要 WiX Toolset（当前未启用）

### macOS
- **App (.app)** - macOS 应用包
- **DMG (.dmg)** - macOS 磁盘映像

### Linux
- **DEB (.deb)** - Debian/Ubuntu 包
- **AppImage (.AppImage)** - 通用 Linux 格式
- **RPM** - Red Hat/Fedora（当前未启用）

## 配置文件

打包配置位于根目录 `Cargo.toml` 的 `[package.metadata.packager]` 部分：

```toml
[package.metadata.packager]
product_name = "Astra Desktop"
identifier = "com.astra.desktop"
version = "0.1.0"
category = "DeveloperTool"
vendor = "Astra Team"
description = "Astra Desktop - Rust desktop application built with GPUI Kit 1.0"
long_description = """
Astra Desktop is a modular monolith desktop application built with:
- Rust backend (GPUI-free Application/Core layers)
- GPUI Kit 1.0 + GPUI Shell for UI rendering
- TCP loopback IPC for process plugins
- Permission-based plugin system with audit trail
"""
homepage = "https://github.com/astra-desktop/astra-desktop"
authors = ["Astra Team"]
license = "MIT"

# 要打包的二进制文件（名称，不含路径）
binaries = ["astra-desktop", "astra-plugin-host", "astra-plugin-tools"]

# 二进制文件所在目录
binaries_dir = "target/release"

# Windows 安装程序配置
[package.metadata.packager.windows]
nsis = true
wix = false

# macOS 应用包配置
[package.metadata.packager.macos]
minimum_system_version = "10.15"
frameworks = []

# Linux 包配置
[package.metadata.packager.linux]
deb = true
rpm = false
appimage = true
```

## 构建步骤

### 1. 清理环境（可选）

```bash
cargo clean
rm -rf target/release
```

### 2. 构建 Release 二进制

```bash
cargo build --release --workspace
```

这会生成以下二进制文件到 `target/release/`：
- `astra-desktop.exe` - 主桌面应用
- `astra-plugin-host.exe` - 插件宿主进程
- `astra-plugin-tools.exe` - 开发者工具 CLI

### 3. 生成安装包

#### 生成所有格式（当前平台）

```bash
cargo packager --release --formats all
```

#### 生成特定格式

**Windows NSIS 安装包：**
```bash
cargo packager --release --formats nsis
```

**macOS DMG：**
```bash
cargo packager --release --formats dmg
```

**Linux DEB + AppImage：**
```bash
cargo packager --release --formats deb,appimage
```

#### 自定义输出目录

```bash
cargo packager --release --out-dir ./dist
```

### 4. 查看生成的文件

**更新日期：** 2026-12-29

安装包由 `cargo-packager 0.11.8` 生成，实际输出到 `target/release/bundle/` **根目录**（不是旧版按格式分目录）：

```
target/release/bundle/
└── astra-desktop_0.1.0_x64-setup.exe    # Windows NSIS（实测 8,246,691 bytes）
```

`verify-package.bat` / `verify-package.sh` 已兼容根目录与旧版子目录，并输出大小与 SHA-256。本次 Windows 实测 SHA-256：`29b79df79c5824ce6ad8fbb273862705d8c12e7b681162a00f6a494d802a44b8`。

> 注：首次打包可能需要联网下载 NSIS 工具链资产；网络超时会报 `Connection Failed`，重试即可（已实测）。

## 平台注意事项

### Windows

- 默认使用 NSIS 生成 `.exe` 安装包
- 如需 MSI 格式，需安装 [WiX Toolset](https://wixtoolset.org/) 并修改配置启用 `wix = true`
- 安装包会自动包含所有三个二进制文件
- 安装路径默认为 `C:\Program Files\Astra Desktop\`

### macOS

- 生成 `.app` 应用包和 `.dmg` 磁盘映像
- 最低系统版本要求：macOS 10.15 (Catalina)
- 如需代码签名，配置签名密钥（见下文）
- 首次运行可能需要在"系统偏好设置 > 安全性与隐私"中允许

### Linux

- 支持 DEB、AppImage、RPM 格式
- DEB 包适用于 Debian/Ubuntu 及衍生版
- AppImage 是通用格式，无需安装即可运行
- RPM 包适用于 Fedora/RHEL/CentOS

## 代码签名（可选）

### 生成签名密钥

```bash
cargo packager signer generate --key-keys output/signing_key.pem
```

### 使用签名密钥打包

```bash
cargo packager --release --formats all --private-key output/signing_key.pem
```

### macOS 公证

对于 macOS 分发，需要：
1. Apple Developer ID 证书
2. 公证凭据（App Store Connect API Key）
3. 配置 `notarization` 部分（需要额外设置）

## 故障排除

### 问题：找不到二进制文件

**原因：** `binaries_dir` 配置错误或二进制文件未构建

**解决：**
1. 确认 `cargo build --release --workspace` 成功完成
2. 检查 `target/release/` 目录中是否有对应的 `.exe` 文件
3. 验证配置中的 `binaries_dir = "target/release"`

### 问题：Windows NSIS 构建失败

**原因：** 缺少 NSIS 工具

**解决：**
```bash
# 使用 chocolatey 安装（Windows）
choco install nsis
```

### 问题：macOS 打包失败

**原因：** 缺少 macOS 开发工具

**解决：**
```bash
xcode-select --install
```

### 问题：Linux DEB 打包失败

**原因：** 缺少 `dpkg-deb` 工具

**解决：**
```bash
# Ubuntu/Debian
sudo apt-get install dpkg-dev

# Fedora/RHEL
sudo dnf install rpm-build
```

## 持续集成 (CI)

在 CI 环境中打包时，确保：

1. **安装 cargo-packager：**
   ```yaml
   - name: Install cargo-packager
     run: cargo install cargo-packager --locked
   ```

2. **构建 Release：**
   ```yaml
   - name: Build release
     run: cargo build --release --workspace
   ```

3. **生成安装包：**
   ```yaml
   - name: Package
     run: cargo packager --release --formats all
   ```

4. **上传产物：**
   ```yaml
   - name: Upload artifacts
     uses: actions/upload-artifact@v4
     with:
       name: astra-desktop-${{ matrix.os }}
       path: target/release/bundle/**/*
   ```

## 验证安装包

### Windows

1. 运行生成的 `.exe` 安装包
2. 按向导完成安装
3. 检查开始菜单和桌面快捷方式
4. 运行 `astra-desktop.exe` 验证功能

### macOS

1. 打开 `.dmg` 文件
2. 将应用拖到 Applications 文件夹
3. 从 Launchpad 或 Applications 启动
4. 验证三个二进制文件都在应用包内

### Linux

**DEB 包：**
```bash
sudo dpkg -i astra-desktop_0.1.0_amd64.deb
astra-desktop --version
```

**AppImage：**
```bash
chmod +x Astra_Desktop-0.1.0.x86_64.AppImage
./Astra_Desktop-0.1.0.x86_64.AppImage
```

## 相关文档

- [cargo-packager 官方文档](https://docs.rs/cargo-packager/)
- [实施规划.md](../实施规划.md) - 项目架构基线
- [docs/release-process.md](./release-process.md) - 发布流程
- [docs/reports/platform-validation.md](./reports/platform-validation.md) - 平台验证状态

## 更新日志

- **2026-12-22:** 初始打包配置，支持 NSIS/DEB/AppImage/DMG 格式
- 包含三个二进制文件：astra-desktop、astra-plugin-host、astra-plugin-tools
