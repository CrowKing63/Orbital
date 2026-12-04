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
    Write-Host "Building installer for ToastBar v$Version" -ForegroundColor Cyan

    $publishDir = Join-Path $Root 'publish\installer'
    New-Item -ItemType Directory -Force -Path $publishDir | Out-Null
    & cargo build --release --manifest-path (Join-Path $Root 'Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }

    Copy-Item (Join-Path $Root 'target\release\ToastBar.exe') $publishDir -Force

    $iscc = $null
    $candidates = @(
        'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
        'C:\Program Files\Inno Setup 6\ISCC.exe'
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) { $iscc = $c; break }
    }
    if (-not $iscc) {
        throw "Inno Setup 6 (ISCC.exe) not found. Install from https://jrsoftware.org/isdl.php"
    }

    New-Item -ItemType Directory -Force -Path (Join-Path $Root 'dist') | Out-Null
    & $iscc (Join-Path $Root 'installer\ToastBar.iss') /DMyAppVersion=$Version
    if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed (exit $LASTEXITCODE)" }

    Write-Host ""
    Write-Host "Installer built successfully:" -ForegroundColor Green
    Write-Host "  $(Join-Path $Root "dist\ToastBar-$Version-Setup.exe")" -ForegroundColor Green
}
finally {
    Pop-Location
}
