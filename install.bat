@echo off
setlocal DisableDelayedExpansion

set "PAYLOAD=%~dp0openvr-freeze-controllers-disconnect"
if not exist "%PAYLOAD%\driver.vrdrivermanifest" goto missing_payload
if not exist "%PAYLOAD%\bin\win64\driver_openvr-freeze-controllers-disconnect.dll" goto missing_payload

set "STEAMVR=%~1"
if defined STEAMVR goto check_path
set "STEAMVR=%ProgramFiles(x86)%\Steam\steamapps\common\SteamVR"
if exist "%STEAMVR%\drivers\" goto install
set "STEAMVR="
set /p "STEAMVR=Enter the full path to your SteamVR folder (Enter to cancel): "
set "STEAMVR=%STEAMVR:"=%"
if not defined STEAMVR exit /b 1

:check_path
if not exist "%STEAMVR%\drivers\" (
    echo SteamVR drivers folder could not be found. Pass the SteamVR folder as the first argument.
    exit /b 1
)

:install
set "DEST=%STEAMVR%\drivers\openvr-freeze-controllers-disconnect"
if not exist "%DEST%\bin\win64\" mkdir "%DEST%\bin\win64" || exit /b 1
copy /y "%PAYLOAD%\bin\win64\driver_openvr-freeze-controllers-disconnect.dll" "%DEST%\bin\win64\driver_openvr-freeze-controllers-disconnect.dll" >nul || goto copy_failed
copy /y "%PAYLOAD%\driver.vrdrivermanifest" "%DEST%\driver.vrdrivermanifest" >nul || goto copy_failed
echo Installed to "%DEST%". Start SteamVR to load the driver.
exit /b 0

:missing_payload
echo Release files are missing. Extract the entire release ZIP or run deploy.ps1 from the source checkout.
exit /b 1

:copy_failed
echo Could not copy the driver files. Close SteamVR and check write access to its drivers folder.
exit /b 1
