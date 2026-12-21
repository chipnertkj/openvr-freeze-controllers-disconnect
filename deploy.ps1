param(
    [string] $SteamVRPath
)

$ErrorActionPreference = 'Stop'

& (Join-Path $PSScriptRoot 'build.ps1')
$env:NO_PAUSE = '1'
$installer = Join-Path $PSScriptRoot 'dist/install.bat'
if ($SteamVRPath) {
    & $installer $SteamVRPath
} else {
    & $installer
}
exit $LASTEXITCODE
