#!/bin/bash
# Astra Desktop 安装包验证脚本 (Unix/Linux/macOS)

set -e

echo "===================================="
echo "Astra Desktop 安装包验证"
echo "===================================="
echo

# 检查安装包是否存在
BUNDLE_DIR="target/release/bundle"
if [ ! -d "$BUNDLE_DIR" ]; then
    echo "错误: 未找到 bundle 目录"
    echo "请先运行: cargo packager --release"
    exit 1
fi

echo "安装包目录: $BUNDLE_DIR"
echo

# 查找所有安装包文件
FOUND=0

echo "检查 DEB 包 (.deb)..."
for f in "$BUNDLE_DIR"/deb/*.deb; do
    if [ -f "$f" ]; then
        echo "  ✓ $f"
        FOUND=1
    fi
done

echo "检查 RPM 包 (.rpm)..."
for f in "$BUNDLE_DIR"/rpm/*.rpm; do
    if [ -f "$f" ]; then
        echo "  ✓ $f"
        FOUND=1
    fi
done

echo "检查 AppImage (.AppImage)..."
for f in "$BUNDLE_DIR"/appimage/*.AppImage; do
    if [ -f "$f" ]; then
        echo "  ✓ $f"
        FOUND=1
    fi
done

if [ $FOUND -eq 0 ]; then
    echo
    echo "警告: 未找到任何安装包文件"
    exit 1
fi

echo
echo "===================================="
echo "验证通过!"
echo "===================================="
echo
echo "下一步:"
echo "1. 运行安装包进行测试"
echo "2. 验证三个二进制文件是否都正确安装:"
echo "   - astra-desktop"
echo "   - astra-plugin-host"
echo "   - astra-plugin-tools"
echo "3. 运行 astra-desktop 验证功能"
