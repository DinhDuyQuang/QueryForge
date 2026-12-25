$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$cargoToml = Get-Content (Join-Path $root "Cargo.toml") -Raw
if ($cargoToml -match 'version\s*=\s*"([^"]+)"') {
    $version = $Matches[1]
} else {
    throw "Could not parse version from Cargo.toml"
}

$exePath = Join-Path $root "target\release\queryforge.exe"
if (-not (Test-Path $exePath)) {
    throw "Release binary not found at $exePath. Run 'cargo build --release -p queryforge' first."
}

$stageDir = Join-Path $root "target\portable\QueryForge-$version-windows-x64-portable"
if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
New-Item -ItemType Directory -Path $stageDir -Force | Out-Null

Copy-Item $exePath (Join-Path $stageDir "QueryForge.exe")
"portable" | Set-Content (Join-Path $stageDir "portable.flag") -Encoding Ascii
"QueryForge Portable $version`r`nRequires Microsoft Edge WebView2 Runtime.`r`nAll settings, queryforge.db, and logs are stored in .\data\ next to QueryForge.exe." |
    Set-Content (Join-Path $stageDir "README-PORTABLE.txt") -Encoding UTF8

$zipPath = Join-Path $root "target\portable\QueryForge-$version-windows-x64-portable.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path "$stageDir\*" -DestinationPath $zipPath

Write-Host "Created portable package: $zipPath"
