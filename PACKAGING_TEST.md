# Astra Desktop 打包测试

## 快速测试步骤

### 1. 验证配置文件

检查根目录 `Cargo.toml` 中的打包配置：

```bash
# 查看打包配置
grep -A 30 "\[package.metadata.packager\]" Cargo.toml
```

预期输出应包含：
- `product_name = "Astra Desktop"`
- `binaries = ["astra-desktop", "astra-plugin-host", "astra-plugin-tools"]`
- `binaries_dir = "target/release"`

### 2. 验证二进制文件

确保 Release 构建已完成：

```bash
# Windows
dir target\release\astra-desktop.exe
dir target\release\astra-plugin-host.exe
dir target\release\astra-plugin-tools.exe

# Linux/macOS
ls -lh target/release/astra-desktop
ls -lh target/release/astra-plugin-host
ls -lh target/release/astra-plugin-tools
```

### 3. 测试打包命令

#### Windows NSIS 测试

```batch
REM 使用脚本
package.bat nsis

REM 或手动运行
cargo packager --release --formats nsis
```

#### Linux DEB 测试

```bash
# 使用脚本
./package.sh deb

# 或手动运行
cargo packager --release --formats deb
```

### 4. 验证生成的文件

```bash
# 查看生成的安装包
ls -lh target/release/bundle/

# Windows
dir /s target\release\bundle\*.exe

# Linux
find target/release/bundle -name "*.deb" -o -name "*.AppImage"
```

### 5. 安装测试

#### Windows

1. 双击生成的 `.exe` 安装包
2. 按照向导完成安装
3. 检查安装目录（默认 `C:\Program Files\Astra Desktop\`）
4. 验证三个文件都存在：
   - `astra-desktop.exe`
   - `astra-plugin-host.exe`
   - `astra-plugin-tools.exe`
5. 运行 `astra-desktop.exe` 验证功能

#### Linux (DEB)

```bash
# 安装
sudo dpkg -i target/release/bundle/deb/astra-desktop_0.1.0_amd64.deb

# 验证文件
which astra-desktop
which astra-plugin-host
which astra-plugin-tools

# 运行
astra-desktop --version
```

#### Linux (AppImage)

```bash
# 设置执行权限
chmod +x target/release/bundle/appimage/Astra_Desktop-0.1.0.x86_64.AppImage

# 运行
./target/release/bundle/appimage/Astra_Desktop-0.1.0.x86_64.AppImage
```

## 故障排除

### 问题：找不到二进制文件

```bash
# 重新构建
cargo clean
cargo build --release --workspace

# 验证文件存在
ls -lh target/release/
```

### 问题：打包命令失败

```bash
# 检查 cargo-packager 版本
cargo packager --version

# 重新安装
cargo install cargo-packager --locked

# 查看详细错误
cargo packager --release --formats all -v
```

### 问题：安装包无法安装

1. 检查系统要求（macOS 10.15+, Linux glibc 版本）
2. 验证文件完整性（重新构建）
3. 查看安装日志

## 性能测试

### 安装包大小

```bash
# 查看安装包大小
du -sh target/release/bundle/*/*

# 预期大小（未压缩）：
# - Windows NSIS: ~50-100 MB
# - Linux DEB: ~50-100 MB
# - macOS DMG: ~50-100 MB
```

### 启动时间

```bash
# 测量启动时间（Linux/macOS）
time astra-desktop --version

# 预期：首次启动 < 2秒，后续启动 < 1秒
```

## 清理

```bash
# 清理构建产物
cargo clean

# 清理打包产物
rm -rf target/release/bundle

# 完整清理
rm -rf target/
```

## 下一步

完成本地测试后：

1. 更新 `docs/reports/platform-validation.md` 记录打包验证结果
2. 在 CI 中集成打包步骤
3. 配置代码签名（可选）
4. 准备发布产物
