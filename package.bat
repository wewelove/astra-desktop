@echo off
REM Astra Desktop 打包脚本 (Windows)
REM 用法: package.bat [format]
REM 示例: package.bat nsis
REM       package.bat all

setlocal enabledelayedexpansion

echo ====================================
echo Astra Desktop 打包脚本
echo ====================================
echo.

REM 检查 cargo-packager 是否已安装
cargo packager --version >nul 2>&1
if errorlevel 1 (
    echo 错误: cargo-packager 未安装
    echo 请运行: cargo install cargo-packager --locked
    exit /b 1
)

REM 检查 Release 构建是否存在
if not exist "target\release\astra-desktop.exe" (
    echo 警告: 未找到 Release 构建
    echo 正在构建 Release 版本...
    cargo build --release --workspace
    if errorlevel 1 (
        echo 错误: Release 构建失败
        exit /b 1
    )
)

REM 确定打包格式
set FORMAT=%1
if "%FORMAT%"=="" set FORMAT=nsis

echo.
echo 打包格式: %FORMAT%
echo.

REM 运行打包
cargo packager --release --formats %FORMAT%

if errorlevel 1 (
    echo.
    echo 错误: 打包失败
    exit /b 1
)

echo.
echo ====================================
echo 打包完成!
echo ====================================
echo.
echo 安装包位置: target\release\bundle\
dir /b target\release\bundle\*.exe 2>nul
dir /b target\release\bundle\*.msi 2>nul

endlocal
