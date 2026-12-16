$adb = Get-Command adb -ErrorAction SilentlyContinue
if (-not $adb) {
    Write-Error "adb was not found on PATH. Install Android SDK Platform-Tools and add it to PATH."
    exit 1
}

Write-Host "Checking connected devices..."
& adb devices

$devices = @(& adb devices | Select-Object -Skip 1 | Where-Object { $_ -match "\tdevice$" })
if ($devices.Count -eq 0) {
    Write-Error "No authorized Android devices found. Enable USB debugging and approve the PC."
    exit 1
}

$device = ($devices[0] -split "`t")[0]
Write-Host "Setting reverse tunnel on $device..."
& adb -s $device reverse tcp:47474 tcp:47474
if ($LASTEXITCODE -ne 0) {
    Write-Error "Failed to configure adb reverse."
    exit $LASTEXITCODE
}

Write-Host "Ready! Start RustyPen Server and connect the Android app."
