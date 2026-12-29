@echo off
REM Astra Desktop installer verification (Windows).
REM Checks installer artifacts produced by cargo-packager 0.11 (root or nsis/wix subdirs)
REM and prints size and SHA-256 for reproducible release verification.

setlocal enabledelayedexpansion

set BUNDLE_DIR=target\release\bundle
if not exist "%BUNDLE_DIR%" (
    echo ERROR: bundle directory not found: %BUNDLE_DIR%
    echo Run: cargo packager --release --formats nsis
    exit /b 1
)

echo Verifying installer artifacts in %BUNDLE_DIR%
echo.

set FOUND=0
for %%f in ("%BUNDLE_DIR%\*.exe" "%BUNDLE_DIR%\*.msi" "%BUNDLE_DIR%\nsis\*.exe" "%BUNDLE_DIR%\wix\*.msi") do (
    if exist "%%~f" (
        echo FOUND: %%~f
        echo   Size: %%~zf bytes
        certutil -hashfile "%%~f" SHA256 | findstr /i /v "SHA256" | findstr /i /v "CertUtil"
        set FOUND=1
    )
)

if %FOUND%==0 (
    echo ERROR: no installer artifacts found
    exit /b 1
)

echo.
echo Verification passed.
echo Next steps:
echo   1. Run the installer and verify astra-desktop.exe / astra-plugin-host.exe / astra-plugin-tools.exe
echo   2. Launch astra-desktop.exe

endlocal
