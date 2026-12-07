# Bundles and installs ARZ-Excalibur strictly inside Adobe Premiere's CEP extensions folder.
# Persistent user settings live in %APPDATA%\ARZ-Excalibur so updates never wipe custom shortcuts or macros.
# Does NOT run any 24/7 Windows background process — Adobe Premiere auto-starts & auto-stops it!
$ErrorActionPreference = "Stop"

# Stop any standalone instance if running so binary updates cleanly
Get-Process -Name "ARZ-Excalibur", "arz-excalibur" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 200

$src = Join-Path $PSScriptRoot "premiere-bridge\com.arz.excalibur.bridge"
if (-not (Test-Path $src)) {
    $src = Join-Path $PSScriptRoot "com.arz.excalibur.bridge"
}
$dstParent = Join-Path $env:APPDATA "Adobe\CEP\extensions"
$dst = Join-Path $dstParent "com.arz.excalibur.bridge"
$dstBin = Join-Path $dst "bin"
$dstAssets = Join-Path $dstBin "assets"
$userCfgDir = Join-Path $env:APPDATA "ARZ-Excalibur"

New-Item -ItemType Directory -Path $dstParent, $userCfgDir -Force | Out-Null
if (Test-Path $dst) {
    Remove-Item -Path $dst -Recurse -Force
}
Copy-Item -Path $src -Destination $dst -Recurse -Force
New-Item -ItemType Directory -Path $dstBin, $dstAssets -Force | Out-Null

$exeSrc = Join-Path $PSScriptRoot "target\release\arz-excalibur.exe"
if (-not (Test-Path $exeSrc)) {
    $exeSrc = Join-Path $PSScriptRoot "ARZ-Excalibur.exe"
}
if (Test-Path $exeSrc) {
    Copy-Item -Path $exeSrc -Destination (Join-Path $dstBin "ARZ-Excalibur.exe") -Force
} elseif (-not (Test-Path (Join-Path $dstBin "ARZ-Excalibur.exe"))) {
    throw "ARZ-Excalibur.exe not found in release bundle."
}

foreach ($cfg in @("settings.json", "macros.json")) {
    $cfgPath = Join-Path $PSScriptRoot $cfg
    if (-not (Test-Path $cfgPath)) {
        $cfgPath = Join-Path $dstBin $cfg
    }
    if (Test-Path $cfgPath) {
        $dstCfg = Join-Path $dstBin $cfg
        if ($cfgPath -ne $dstCfg) {
            Copy-Item -Path $cfgPath -Destination $dstCfg -Force
        }
        $persistentTarget = Join-Path $userCfgDir $cfg
        if (-not (Test-Path $persistentTarget)) {
            Copy-Item -Path $cfgPath -Destination $persistentTarget -Force
        }
    }
}
$wmPath = Join-Path $PSScriptRoot "assets\watermark.png"
if (Test-Path $wmPath) {
    Copy-Item -Path $wmPath -Destination (Join-Path $dstAssets "watermark.png") -Force
}

# Enable CEP extension loading across CSXS versions
9..30 | ForEach-Object {
    $regPath = "HKCU:\Software\Adobe\CSXS.$_"
    if (-not (Test-Path $regPath)) { New-Item -Path $regPath -Force | Out-Null }
    Set-ItemProperty -Path $regPath -Name "PlayerDebugMode" -Value "1" -Type String
}

Write-Host "Installed! Open Adobe Premiere and go to Window > Extensions > ARZ Excalibur (or press Alt+Space)." -ForegroundColor Green
