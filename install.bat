@echo off
setlocal DisableDelayedExpansion

if not defined NO_PAUSE (
    echo This will install the controller freeze driver for SteamVR.
    set /p "CONFIRM=Press Enter to install, or close the window to cancel: "
)

set "PAYLOAD=%~dp0openvr-freeze-controllers-disconnect"
if not exist "%PAYLOAD%\driver.vrdrivermanifest" goto missing_payload
if not exist "%PAYLOAD%\bin\win64\driver_openvr-freeze-controllers-disconnect.dll" goto missing_payload
if not exist "%PAYLOAD%\allowed.example.txt" goto missing_payload
if not exist "%PAYLOAD%\ignored.example.txt" goto missing_payload

set "STEAMVR=%~1"
if defined STEAMVR goto check_path
set "STEAMVR=%ProgramFiles(x86)%\Steam\steamapps\common\SteamVR"
if exist "%STEAMVR%\drivers\" goto install
set "STEAMVR="
set /p "STEAMVR=Enter the full path to your SteamVR folder (Enter to cancel): "
set "STEAMVR=%STEAMVR:"=%"
if not defined STEAMVR set "RC=1" & goto end

:check_path
if not exist "%STEAMVR%\drivers\" (
    echo SteamVR drivers folder could not be found. Pass the SteamVR folder as the first argument.
    set "RC=1" & goto end
)

:install
set "DEST=%STEAMVR%\drivers\openvr-freeze-controllers-disconnect"
if not exist "%DEST%\bin\win64\" mkdir "%DEST%\bin\win64" || goto copy_failed
copy /y "%PAYLOAD%\bin\win64\driver_openvr-freeze-controllers-disconnect.dll" "%DEST%\bin\win64\driver_openvr-freeze-controllers-disconnect.dll" >nul || goto copy_failed
copy /y "%PAYLOAD%\driver.vrdrivermanifest" "%DEST%\driver.vrdrivermanifest" >nul || goto copy_failed
copy /y "%PAYLOAD%\allowed.example.txt" "%DEST%\allowed.example.txt" >nul || goto copy_failed
copy /y "%PAYLOAD%\ignored.example.txt" "%DEST%\ignored.example.txt" >nul || goto copy_failed
echo Installed to "%DEST%". Start SteamVR to load the driver.
set "RC=0" & goto end

:missing_payload
echo Release files are missing. Please read the instructions at https://github.com/chipnertkj/openvr-freeze-controllers-disconnect#install-on-windows
set "RC=1" & goto end

:copy_failed
echo Could not copy the driver files. Close SteamVR and check write access to its drivers folder.
set "RC=1" & goto end

:end
if not defined NO_PAUSE pause
exit /b %RC%
