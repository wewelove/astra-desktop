# Astra Desktop 本地打包快速指南

## 概述

已为 Astra Desktop 配置了使用 `cargo-packager` 的本地安装包生成系统。

## 已完成配置

### 1. 工具安装
- ✅ `cargo-packager v0.11.8` 已安装

### 2. 配置文件
- ✅ 在 `Cargo.toml` 中添加了 `[package.metadata.packager]` 配置
- ✅ 配置包含三个二进制文件：
  - `astra-desktop` (主应用，23 MB)
  - `astra-plugin-host` (插件宿主，389 KB)
  - `astra-plugin-tools` (开发工具，317 KB)

### 3. Release 构建
- ✅ 所有二进制文件已成功构建到 `target/release/`

## 使用方法

### 基本命令

```bash
# 生成 Windows NSIS 安装包
cargo packager --release --formats nsis

# 生成所有格式（当前平台）
cargo packager --release --formats all

# 指定输出目录
cargo packager --release --formats nsis --out-dir ./dist
```

### 使用脚本

项目提供了便捷的打包脚本：

**Windows:**
```batch
package.bat nsis
```

**Linux/macOS:**
```bash
./package.sh all
```

## 当前状态

### ✅ 已完成
- cargo-packager 安装
- Cargo.toml 打包配置
- Release 二进制构建
- 辅助脚本创建
- 文档编写

### ⚠️ 待解决
- NSIS 插件下载需要网络访问（首次运行时自动下载）
- 如果需要离线使用，需手动下载 NSIS 插件

## 配置详情

### 二进制文件配置

```toml
binaries = [
    { path = "astra-desktop", main = true },
    { path = "astra-plugin-host", main = false },
    { path = "astra-plugin-tools", main = false }
]
binaries_dir = "target/release"
```

### 支持的平台格式

- **Windows:** NSIS (.exe)
- **macOS:** App (.app), DMG (.dmg)
- **Linux:** AppImage, DEB

## 故障排除

### 问题：NSIS 插件下载失败

**原因：** 首次运行需要下载 NSIS 工具，需要网络访问

**解决方案：**
1. 确保有稳定的网络连接
2. 如果有代理，配置环境变量：
   ```bash
   export HTTPS_PROXY=http://proxy:port
   ```
3. 或手动下载 NSIS 插件到缓存目录

### 问题：找不到二进制文件

**解决方案：**
```bash
# 重新构建
cargo build --release --workspace

# 验证文件存在
dir target\release\astra-desktop.exe
```

## 生成的文件结构

打包成功后，安装包将位于：

```
target/release/bundle/
├── nsis/
│   └── Astra Desktop_0.1.0_x64-setup.exe
├── deb/
│   └── astra-desktop_0.1.0_amd64.deb (Linux)
└── appimage/
    └── Astra_Desktop-0.1.0.x86_64.AppImage (Linux)
```

## 验证安装包

打包完成后，运行验证脚本：

```batch
REM Windows
verify-package.bat

REM Linux/macOS
./verify-package.sh
```

## 安装测试

### Windows

1. 运行生成的 `.exe` 安装包
2. 按照向导完成安装
3. 验证三个文件都安装到 `C:\Program Files\Astra Desktop\`
4. 运行 `astra-desktop.exe` 测试

### Linux

```bash
# AppImage
chmod +x Astra_Desktop-0.1.0.x86_64.AppImage
./Astra_Desktop-0.1.0.x86_64.AppImage

# DEB
sudo dpkg -i astra-desktop_0.1.0_amd64.deb
astra-desktop --version
```

## 相关文档

- [`docs/packaging-guide.md`](./docs/packaging-guide.md) - 完整打包指南
- [`docs/release-process.md`](./docs/release-process.md) - 发布流程
- [`PACKAGING_TEST.md`](./PACKAGING_TEST.md) - 测试指南

## 下一步

1. **完成打包：** 运行 `cargo packager --release --formats nsis`（需要网络）
2. **测试安装包：** 运行生成的安装包并验证功能
3. **更新文档：** 在 `docs/reports/platform-validation.md` 中记录验证结果
4. **CI 集成：** 在 `.github/workflows/ci.yml` 中添加打包步骤（可选）

## 注意事项

- 首次运行 `cargo packager` 需要下载 NSIS 插件（约 10-20 MB）
- 打包过程可能需要几分钟时间
- 生成的安装包大小约为 20-30 MB（包含所有三个二进制文件）
- 安装包未经代码签名（可选配置）
