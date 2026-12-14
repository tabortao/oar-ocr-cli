@echo off
setlocal

REM ============================================================
REM  suizhi-oar-ocr one-click OCR script
REM  USAGE: only edit the INPUT line below with your file path.
REM  The path may contain spaces - keep the double quotes.
REM ============================================================
set "INPUT=D:\Code\Rust\oar-ocr-cli\docs\test\test04.png"

REM Profile: fast (default, PP-OCRv6 Small) or accurate (Medium + larger models)
set "PROFILE=accurate"

REM ------------------------------------------------------------
REM No need to edit below
REM ------------------------------------------------------------
set "EXE=%~dp0suizhi-oar-ocr.exe"
if not exist "%EXE%" set "EXE=%~dp0target\release\suizhi-oar-ocr.exe"

if not exist "%EXE%" (
    echo [ERROR] Program not found: %EXE%
    echo Run "cargo build --release" first, or put this script next to suizhi-oar-ocr.exe.
    pause
    exit /b 1
)
if not exist "%INPUT%" (
    echo [ERROR] Input file not found: %INPUT%
    echo Edit the INPUT line at the top of this script.
    pause
    exit /b 1
)

for %%F in ("%INPUT%") do set "OUTDIR=%%~dpFoutput"

echo Input : %INPUT%
echo Output: %OUTDIR%
echo.

REM ---- Step 1: make sure models are ready (resumable download) ----
echo [1/2] Checking models for profile: %PROFILE%
if /i "%PROFILE%"=="accurate" (
    "%EXE%" download --profile accurate
) else (
    "%EXE%" download --profile fast
)
if errorlevel 1 (
    echo.
    echo [ERROR] Model download failed.
    echo Just run this script again - finished parts are kept and will resume.
    pause
    exit /b 1
)

echo.
echo [2/2] Running OCR ...
if /i "%PROFILE%"=="accurate" (
    "%EXE%" parse "%INPUT%" --accurate --format all -o "%OUTDIR%"
) else (
    "%EXE%" parse "%INPUT%" --format all -o "%OUTDIR%"
)
if errorlevel 1 (
    echo.
    echo [ERROR] OCR failed. See messages above.
    pause
    exit /b 1
)

echo.
echo ===== Done. Output files in: %OUTDIR% =====
echo  - *.md                 Markdown (LaTeX, images, underlines)
echo  - *.json               unified page JSON
echo  - *.content_list.json  MinerU content_list
echo  - imgs\                cropped images from the page
echo.
pause