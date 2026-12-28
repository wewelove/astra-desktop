#!/bin/bash
# Astra Desktop 打包脚本 (Unix/Linux/macOS)
# 用法: ./package.sh [format]
# 示例: ./package.sh deb
#       ./package.sh all

set -e

echo "===================================="
echo "Astra Desktop 打包脚本"
echo "===================================="
echo

# 检查 cargo-packager 是否已安装
if ! command -v cargo-packager &> /dev/null; then
    echo "错误: cargo-packager 未安装"
    echo "请运行: cargo install cargo-packager --locked"
    exit 1
fi

# 检查 Release 构建是否存在
if [ ! -f "target/release/astra-desktop" ]; then
    echo "警告: 未找到 Release 构建"
    echo "正在构建 Release 版本..."
    cargo build --release --workspace
    if [ $? -ne 0 ]; then
        echo "错误: Release 构建失败"
        exit 1
    fi
fi

# 确定打包格式
FORMAT="${1:-all}"

echo
echo "打包格式: $FORMAT"
echo

# 运行打包
cargo packager --release --formats "$FORMAT"

if [ $? -ne 0 ]; then
    echo
    echo "错误: 打包失败"
    exit 1
fi

echo
echo "===================================="
echo "打包完成!"
echo "===================================="
echo
echo "安装包位置: target/release/bundle/"
ls -1 target/release/bundle/ 2>/dev/null || echo "(目录为空)"
