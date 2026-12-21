param(
    [ValidateSet('openvr-driver-sys', 'openvr-freeze-controllers-disconnect')]
    [string] $Publish
)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$target = (New-Item -ItemType Directory -Force -Path (Join-Path $root 'target')).FullName
$stage = Join-Path $target ('package-source-' + [guid]::NewGuid().ToString('N'))
$licenses = 'LICENSE-MIT', 'LICENSE-APACHE', 'LICENSE-OpenVR'
$crates = 'openvr-driver-sys', 'openvr-freeze-controllers-disconnect'

New-Item -ItemType Directory -Path (Join-Path $stage 'crates') | Out-Null
try {
    foreach ($file in 'Cargo.toml', 'Cargo.lock') {
        Copy-Item -LiteralPath (Join-Path $root $file) -Destination $stage
    }
    foreach ($crate in $crates) {
        $source = Join-Path $root "crates/$crate"
        $destination = Join-Path $stage "crates/$crate"
        New-Item -ItemType Directory -Path $destination | Out-Null

        $files = @('Cargo.toml', 'README.md', 'src')
        if ($crate -eq 'openvr-driver-sys') {
            $files += 'build.rs', 'post_process.rs'
        } else {
            $files += 'driver.vrdrivermanifest'
        }
        foreach ($file in $files) {
            Copy-Item -LiteralPath (Join-Path $source $file) -Destination $destination -Recurse
        }
        foreach ($license in $licenses) {
            Copy-Item -LiteralPath (Join-Path $root $license) -Destination $destination
        }

        $readme = Join-Path $destination 'README.md'
        $contents = Get-Content -LiteralPath $readme -Raw
        $contents.Replace('(../../LICENSE-', '(LICENSE-') |
            Set-Content -LiteralPath $readme -NoNewline
    }

    $manifest = Join-Path $stage 'Cargo.toml'
    if ($Publish) {
        cargo publish --manifest-path $manifest --package $Publish
    } else {
        # Verify the sys crate with Cargo. The driver needs the sys crate on crates.io
        # for normal publish verification.
        cargo package --manifest-path $manifest --package openvr-driver-sys --target-dir $target
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        cargo package --manifest-path $manifest --workspace --no-verify --target-dir $target
    }
    exit $LASTEXITCODE
} finally {
    $resolved = (Resolve-Path -LiteralPath $stage).Path
    if ((Split-Path -Parent $resolved) -eq $target) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
