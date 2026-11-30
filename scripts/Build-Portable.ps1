Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
Push-Location $Root

try {
    $manifest = Get-Content (Join-Path $Root 'orbital\Cargo.toml') -Raw
    if ($manifest -match '(?m)^version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        $Version = '1.0.0'
    }
    Write-Host "Building portable package for Orbital v$Version" -ForegroundColor Cyan

    $targetDir = Join-Path $Root 'orbital\target-portable'
    & cargo build --release --manifest-path (Join-Path $Root 'orbital\Cargo.toml') --features portable --target-dir $targetDir
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }

    $folderName = "Orbital-$Version"
    $stagingDir = Join-Path $Root "publish\staging\$folderName"
    New-Item -ItemType Directory -Force -Path $stagingDir | Out-Null
    Copy-Item (Join-Path $targetDir 'release\Orbital.exe') $stagingDir -Force

    New-Item -ItemType Directory -Force -Path (Join-Path $Root 'dist') | Out-Null
    $zipPath = Join-Path $Root "dist\Orbital-$Version-Portable.zip"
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
