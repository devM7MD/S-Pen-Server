$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$server = Join-Path $root "server\target\x86_64-pc-windows-msvc\release\rustypen-server.exe"

if (-not (Test-Path $server)) {
    $server = Join-Path $root "server\target\release\rustypen-server.exe"
}
if (-not (Test-Path $server)) {
    Write-Error "Server executable not found. Build it first: cd server; cargo build --release"
    exit 1
}

& (Join-Path $PSScriptRoot "setup-adb.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "Starting RustyPen server..."
Start-Process -FilePath $server
Write-Host "Now open the RustyPen app on your tablet."
