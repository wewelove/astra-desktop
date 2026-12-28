@echo off
REM Astra Desktop 安装包验证脚本 (Windows)

setlocal enabledelayedexpansion

echo ====================================
echo Astra Desktop 安装包验证
echo ====================================
echo.

REM 检查安装包是否存在
set BUNDLE_DIR=target\release\bundle
if not exist "%BUNDLE_DIR%" (
    echo 错误: 未找到 bundle 目录
    echo 请先运行: cargo packager --release
    exit /b 1
)

echo 安装包目录: %BUNDLE_DIR%
echo.

REM 查找所有安装包文件
set FOUND=0

echo 检查 NSIS 安装包 (.exe)...
for %%f in ("%BUNDLE_DIR%\nsis\*.exe") do (
    echo   ✓ %%f
    set FOUND=1
)

echo 检查 MSI 安装包 (.msi)...
for %%f in ("%BUNDLE_DIR%\wix\*.msi") do (
    echo   ✓ %%f
    set FOUND=1
)

if %FOUND%==0 (
    echo.
    echo 警告: 未找到任何安装包文件
    exit /b 1
)

echo.
echo ====================================
echo 验证通过!
echo ====================================
echo.
echo 下一步:
echo 1. 运行安装包进行安装测试
echo 2. 验证三个二进制文件是否都正确安装:
echo    - astra-desktop.exe
echo    - astra-plugin-host.exe
echo    - astra-plugin-tools.exe
echo 3. 运行 astra-desktop.exe 验证功能

endlocal
