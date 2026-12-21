@echo off
setlocal DisableDelayedExpansion

if not defined NO_PAUSE (
    echo This will remove the controller freeze driver from SteamVR, including your allowed.txt and ignored.txt.
    echo Please ensure that SteamVR is closed before continuing.
    set /p "CONFIRM=Press Enter to uninstall, or close the window to cancel: "
)

set "LEGACY_NAME=openvr_uwu_freeze"
set "CURRENT_NAME=openvr-freeze-controllers-disconnect"

:: Use argument path if provided, otherwise try the default SteamVR path
set "STEAMVR=%~1"
if defined STEAMVR goto check_drivers_dir

set "STEAMVR=%ProgramFiles(x86)%\Steam\steamapps\common\SteamVR"
if exist "%STEAMVR%\drivers\" goto check_driver

:: Only prompt if the default SteamVR drivers folder does not exist
set "STEAMVR="
set /p "STEAMVR=Enter the full path to your SteamVR folder (Enter to cancel): "
set "STEAMVR=%STEAMVR:"=%"
if not defined STEAMVR set "RC=1" & goto end

:check_drivers_dir
if not exist "%STEAMVR%\drivers\" (
    echo SteamVR drivers folder could not be found. Pass the SteamVR folder as the first argument.
    set "RC=1" & goto end
)

:check_driver
:: Check legacy install path first, then current install path
if exist "%STEAMVR%\drivers\%LEGACY_NAME%\" (
    set "NAME=%LEGACY_NAME%"
    goto uninstall
)
if exist "%STEAMVR%\drivers\%CURRENT_NAME%\" (
    set "NAME=%CURRENT_NAME%"
    goto uninstall
)

echo The driver is not installed in "%STEAMVR%\drivers".
set "RC=1" & goto end

:uninstall
set "DEST=%STEAMVR%\drivers\%NAME%"
rmdir /s /q "%DEST%"
if exist "%DEST%\" goto remove_failed
echo Removed "%DEST%".
set "RC=0" & goto end

:remove_failed
echo Could not remove all driver files. Close SteamVR and check write access to its drivers folder.
set "RC=1" & goto end

:end
if not defined NO_PAUSE pause
exit /b %RC%
