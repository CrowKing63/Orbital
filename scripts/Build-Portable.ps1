Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
Push-Location $Root

try {
    $manifest = Get-Content (Join-Path $Root 'Cargo.toml') -Raw
    if ($manifest -match '(?m)^version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        $Version = '1.0.0'
    }
    Write-Host "Building portable package for ToastBar v$Version" -ForegroundColor Cyan

    $targetDir = Join-Path $Root 'target-portable'
    & cargo build --release --manifest-path (Join-Path $Root 'Cargo.toml') --features portable --target-dir $targetDir
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }

    $folderName = "ToastBar-$Version"
    $stagingDir = Join-Path $Root "publish\staging\$folderName"
    New-Item -ItemType Directory -Force -Path $stagingDir | Out-Null
    Copy-Item (Join-Path $targetDir 'release\ToastBar.exe') $stagingDir -Force

    New-Item -ItemType Directory -Force -Path (Join-Path $Root 'dist') | Out-Null
    $zipPath = Join-Path $Root "dist\ToastBar-$Version-Portable.zip"
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }

    Compress-Archive -Path $stagingDir -DestinationPath $zipPath

    Write-Host ""
    Write-Host "Portable package built successfully:" -ForegroundColor Green
    Write-Host "  $zipPath" -ForegroundColor Green

    Remove-Item (Join-Path $Root 'publish\staging') -Recurse -Force -ErrorAction SilentlyContinue
}
finally {
    Pop-Location
}
