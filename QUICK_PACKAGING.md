# Astra Desktop 打包 - 快速参考

## 🚀 一键打包

### Windows
```batch
package.bat nsis
```

### Linux/macOS
```bash
./package.sh all
```

### 手动命令
```bash
cargo packager --release --formats nsis
```

## 📁 文件位置

- **二进制文件：** `target/release/*.exe`
- **安装包：** `target/release/bundle/nsis/*.exe`
- **配置文件：** `Cargo.toml` → `[package.metadata.packager]`

## ✅ 验证

```batch
verify-package.bat
```

## 📦 生成的文件

打包成功后会生成：
- `Astra Desktop_0.1.0_x64-setup.exe` (~25-30 MB)

包含三个二进制文件：
- `astra-desktop.exe` (23.2 MB) - 主应用
- `astra-plugin-host.exe` (389 KB) - 插件宿主
- `astra-plugin-tools.exe` (317 KB) - 开发工具

## 🔧 故障排除

### 网络问题
首次运行需要下载 NSIS 插件（~10-20 MB），确保网络稳定。

### 找不到二进制
```bash
cargo build --release --workspace
```

### 配置错误
检查 `Cargo.toml` 中的 `[package.metadata.packager]` 部分。

## 📚 详细文档

- `docs/packaging-guide.md` - 完整指南
- `PACKAGING_SUMMARY.md` - 完成总结
- `PACKAGING_TEST.md` - 测试指南

## 🎯 下一步

1. 运行打包命令
2. 验证安装包
3. 测试安装和功能
4. 更新平台验证文档
