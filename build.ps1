$ErrorActionPreference = 'Stop'

$driverName = 'openvr-freeze-controllers-disconnect'
$target = 'x86_64-pc-windows-msvc'
$targetDir = Join-Path $PSScriptRoot 'target'
$dist = Join-Path $PSScriptRoot 'dist'
$payload = Join-Path $dist $driverName
$bin = Join-Path $payload 'bin/win64'

Push-Location -LiteralPath $PSScriptRoot
try {
    cargo build --locked --release --target $target --target-dir $targetDir -p $driverName
    if ($LASTEXITCODE -ne 0) {
        throw "Cargo build failed with exit code $LASTEXITCODE."
    }

    New-Item -ItemType Directory -Force -Path $bin | Out-Null
    $dll = Join-Path $targetDir "$target/release/openvr_freeze_controllers_disconnect.dll"
    Copy-Item -LiteralPath $dll -Destination (Join-Path $bin "driver_$driverName.dll") -Force
    Copy-Item -LiteralPath "crates/$driverName/driver.vrdrivermanifest" -Destination $payload -Force
    Copy-Item -LiteralPath "crates/$driverName/allowed.example.txt", "crates/$driverName/ignored.example.txt" -Destination $payload -Force
    Copy-Item -LiteralPath uninstall.bat, install.bat, README.md, LICENSE-MIT, LICENSE-APACHE, LICENSE-OpenVR -Destination $dist -Force

    Write-Host "Release files staged in $dist."
} finally {
    Pop-Location
}
