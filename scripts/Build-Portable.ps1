
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Root = Split-Path $PSScriptRoot -Parent
Push-Location $Root

try {
    $csprojPath = Join-Path $Root 'Orbital.csproj'
    [xml]$csproj = Get-Content $csprojPath
    $Version = $csproj.Project.PropertyGroup.Version | Select-Object -First 1
    if (-not $Version) { $Version = '1.0.0' }
    Write-Host "Building portable package for Orbital v$Version" -ForegroundColor Cyan

    $publishDir = Join-Path $Root 'publish\portable'
    Write-Host "Publishing (self-contained single-file)..." -ForegroundColor Gray
    & 'C:\Program Files\dotnet\dotnet.exe' publish Orbital.csproj `
        /p:PublishProfile=portable `
        --configuration Release `
        --output $publishDir
    if ($LASTEXITCODE -ne 0) { throw "dotnet publish failed (exit $LASTEXITCODE)" }

    $folderName  = "Orbital-$Version"
    $stagingDir  = Join-Path $Root "publish\staging\$folderName"
    New-Item -ItemType Directory -Force -Path $stagingDir | Out-Null

    Copy-Item "$publishDir\*" $stagingDir -Recurse

    New-Item -ItemType Directory -Force -Path (Join-Path $Root 'dist') | Out-Null
    $zipPath = Join-Path $Root "dist\Orbital-$Version-Portable.zip"
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }

    Compress-Archive -Path (Join-Path $Root "publish\staging\$folderName") -DestinationPath $zipPath

    Write-Host ""
    Write-Host "Portable package built successfully:" -ForegroundColor Green
    Write-Host "  $zipPath" -ForegroundColor Green

    Remove-Item (Join-Path $Root 'publish\staging') -Recurse -Force -ErrorAction SilentlyContinue
}
finally {
    Pop-Location
}
