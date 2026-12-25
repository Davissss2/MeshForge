# MeshForge Local Build & Binary Sync Script (Windows PowerShell 5.1 & 7+)
# Builds release binary (-D warnings), stops stale meshforge.exe processes,
# syncs to repo root + Antigravity plugin bin (+ %LOCALAPPDATA%\MeshForge\bin if installed),
# and verifies identical SHA-256 hashes across all paths.
#
# Usage:
#   .\deploy.ps1              # cargo build --release + sync + SHA-256 verify
#   .\deploy.ps1 -Test        # also run full cargo test suite before sync
#   .\deploy.ps1 -SkipBuild   # sync existing target\release\meshforge.exe without rebuilding

param(
    [switch]$Test,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = $PSScriptRoot
$ReleaseBin = Join-Path $RepoRoot "target\release\meshforge.exe"

Push-Location $RepoRoot
try {
    $env:RUSTFLAGS = "-D warnings"

    if (-not $SkipBuild) {
        Write-Host "[1/3] Building release binary (RUSTFLAGS='-D warnings')..." -ForegroundColor Cyan
        & cargo build --release
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release failed (exit $LASTEXITCODE)"
        }
    } else {
        Write-Host "[1/3] Skipping cargo build (-SkipBuild)." -ForegroundColor Yellow
    }

    if (-not (Test-Path $ReleaseBin)) {
        throw "Release binary not found: $ReleaseBin"
    }

    if ($Test) {
        Write-Host "[2/3] Running test suite..." -ForegroundColor Cyan
        & cargo test --workspace -- --quiet
        if ($LASTEXITCODE -ne 0) {
            throw "cargo test failed (exit $LASTEXITCODE)"
        }
    } else {
        Write-Host "[2/3] Skipping cargo test (pass -Test to run full suite)." -ForegroundColor Gray
    }

    Write-Host "[3/3] Stopping running meshforge.exe and syncing binary + plugin assets..." -ForegroundColor Cyan
    Stop-Process -Name meshforge -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400

    $Targets = [System.Collections.Generic.List[string]]::new()
    $Targets.Add((Join-Path $RepoRoot "meshforge.exe"))

    $PluginRoot = Join-Path $env:USERPROFILE ".gemini\config\plugins\meshforge"
    $PluginBinDir = Join-Path $PluginRoot "bin"
    if (Test-Path $PluginRoot) {
        New-Item -ItemType Directory -Force -Path $PluginBinDir | Out-Null
        $Targets.Add((Join-Path $PluginBinDir "meshforge.exe"))
        $PluginAppDir = Join-Path $PluginRoot "app"
        New-Item -ItemType Directory -Force -Path $PluginAppDir | Out-Null
        Copy-Item -Force (Join-Path $RepoRoot "plugins\meshforge\app\*.html") $PluginAppDir
        Copy-Item -Force (Join-Path $RepoRoot "plugins\meshforge\README.md") (Join-Path $PluginRoot "README.md")
    }

    if ($env:LOCALAPPDATA) {
        $LocalBinDir = Join-Path $env:LOCALAPPDATA "MeshForge\bin"
        if (Test-Path $LocalBinDir) {
            $Targets.Add((Join-Path $LocalBinDir "meshforge.exe"))
        }
    }

    foreach ($dst in $Targets) {
        try {
            Copy-Item -Force $ReleaseBin $dst -ErrorAction Stop
        } catch {
            $old = "$dst.old"
            if (Test-Path $old) { Remove-Item -Force $old -ErrorAction SilentlyContinue }
            if (Test-Path $dst) { Move-Item -Force $dst $old }
            Copy-Item -Force $ReleaseBin $dst -ErrorAction Stop
        }
    }

    $AllPaths = @($ReleaseBin) + $Targets.ToArray()
    $Hashes = Get-FileHash -Path $AllPaths -Algorithm SHA256
    $Expected = $Hashes[0].Hash
    $Mismatch = $Hashes | Where-Object { $_.Hash -ne $Expected }

    $Hashes | Format-Table -AutoSize
    if ($Mismatch) {
        throw "SHA-256 mismatch detected after sync!"
    }

    $SizeMB = [Math]::Round((Get-Item $ReleaseBin).Length / 1MB, 2)
    Write-Host "OK: Synced $($Targets.Count) target(s) | $SizeMB MB | SHA256 $Expected" -ForegroundColor Green
} finally {
    Pop-Location
}
