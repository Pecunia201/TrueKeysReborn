# Builds radio-mouse, runs its tests and puts the three files to install in out\radio-mouse.
# DARNER_NATIVE = the path of a darner_native.dll: also checks the add-on's places in it.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $PSScriptRoot
try {
    if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target' }
    cargo build --release
    if ($LASTEXITCODE) { throw 'the build failed' }
    $dll = Join-Path $env:CARGO_TARGET_DIR 'x86_64-pc-windows-msvc\release\radio_mouse.dll'
    $env:RADIO_MOUSE_DLL = $dll
    cargo test --release '--' --test-threads=1
    if ($LASTEXITCODE) { throw 'a test failed' }
    if (-not $env:DARNER_NATIVE) { Write-Host 'Not checked against a darner_native.dll (DARNER_NATIVE is not set).' }
    $out = Join-Path $root 'out\radio-mouse'
    New-Item -ItemType Directory -Force $out | Out-Null
    Copy-Item $dll (Join-Path $out 'radio-mouse.dll')
    Copy-Item 'config\radio-mouse.ini', 'config\truekeys.ini' $out
    Write-Host "Done: $out"
} finally {
    Pop-Location
}
