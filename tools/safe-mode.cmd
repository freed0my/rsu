@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "ERRORLEVEL="
if not exist "%~dp0rsu.exe" (
    echo Put safe-mode.cmd next to rsu.exe. 1>&2
    exit /b 2
)
if not defined TEMP exit /b 3
set "session=%TEMP%\rsu-safe-%RANDOM%-%RANDOM%"
mkdir "%session%" || exit /b 3
set "XDG_CONFIG_HOME=%session%\config"
set "XDG_CACHE_HOME=%session%\cache"
for %%K in (REFLEX PRESENT_WAIT EARLY_WAIT WASAPI MMCSS HIRES ADAPTIVE_PACING RAW_INPUT RAW_MOUSE REQUIRE_HIRES REQUIRE_MMCSS) do set "RSU_%%K="
set "RSU_DIAGNOSTICS=%session%\diagnostics.txt"
set "RSU_LATENCY_REPORT=1"
echo Safe mode log: "%session%\startup.log"
"%~dp0rsu.exe" --windowed --no-audio --no-evdev --present fifo --fps-cap 60 >"%session%\startup.log" 2>&1
set "rc=%errorlevel%"
>>"%session%\startup.log" echo Exit code: %rc%
if not "%rc%"=="0" >"%session%\failure.json" echo {"kind":"nonzero_exit","exit_code":%rc%,"safe_mode":true}
exit /b %rc%
