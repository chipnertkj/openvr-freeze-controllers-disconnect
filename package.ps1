param(
    [ValidateSet('openvr-driver-sys')]
    [string] $Publish
)

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$target = (New-Item -ItemType Directory -Force -Path (Join-Path $root 'target')).FullName
$stage = Join-Path $target ('package-source-' + [guid]::NewGuid().ToString('N'))
$licenses = 'LICENSE-MIT', 'LICENSE-APACHE', 'LICENSE-OpenVR'
$crate = 'openvr-driver-sys'

New-Item -ItemType Directory -Path (Join-Path $stage 'crates') | Out-Null
try {
    foreach ($file in 'Cargo.toml', 'Cargo.lock') {
        Copy-Item -LiteralPath (Join-Path $root $file) -Destination $stage
    }
    $source = Join-Path $root "crates/$crate"
    $destination = Join-Path $stage "crates/$crate"
    New-Item -ItemType Directory -Path $destination | Out-Null

    foreach ($file in 'Cargo.toml', 'README.md', 'src', 'build.rs', 'post_process.rs') {
        Copy-Item -LiteralPath (Join-Path $source $file) -Destination $destination -Recurse
    }
    foreach ($license in $licenses) {
        Copy-Item -LiteralPath (Join-Path $root $license) -Destination $destination
    }

    $readme = Join-Path $destination 'README.md'
    $contents = Get-Content -LiteralPath $readme -Raw
    $contents.Replace('(../../LICENSE-', '(LICENSE-') |
        Set-Content -LiteralPath $readme -NoNewline
    $manifest = Join-Path $stage 'Cargo.toml'
    if ($Publish) {
        cargo publish --manifest-path $manifest --package $Publish
    } else {
        cargo package --manifest-path $manifest --package $crate --target-dir $target
    }
    exit $LASTEXITCODE
} finally {
    $resolved = (Resolve-Path -LiteralPath $stage).Path
    if ((Split-Path -Parent $resolved) -eq $target) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
