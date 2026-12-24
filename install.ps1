# MeshForge Windows 1-Command Installer (PowerShell 5.1 & 7+)
# Usage:
#   irm https://raw.githubusercontent.com/Davissss2/MeshForge/main/install.ps1 | iex
# Optional env vars:
#   $env:MESHFORGE_VERSION  = "latest" (or tag like "v0.5.0")
#   $env:MESHFORGE_PROFILE  = "all"    (all|core|ui|sfx|roblox)
#   $env:MESHFORGE_NO_SETUP = "1"      (skip automatic MCP setup)

$ErrorActionPreference = "Stop"

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}

$Repo      = "Davissss2/MeshForge"
$AssetName = "meshforge-windows-x64.exe"
$Version   = if ($env:MESHFORGE_VERSION) { $env:MESHFORGE_VERSION.Trim() } else { "latest" }
$Profile   = if ($env:MESHFORGE_PROFILE) { $env:MESHFORGE_PROFILE.Trim() } else { "all" }
$NoSetup   = ($env:MESHFORGE_NO_SETUP -eq "1")

if ($Version -eq "latest") {
    $BaseUrl = "https://github.com/$Repo/releases/latest/download"
} else {
    $BaseUrl = "https://github.com/$Repo/releases/download/$Version"
}

$BinUrl  = "$BaseUrl/$AssetName"
$SumsUrl = "$BaseUrl/SHA256SUMS.txt"

$InstallDir = Join-Path $env:LOCALAPPDATA "MeshForge\bin"
$BinPath    = Join-Path $InstallDir "meshforge.exe"
$TmpDir     = Join-Path ([System.IO.Path]::GetTempPath()) ("meshforge-install-" + [Guid]::NewGuid().ToString("N"))

Write-Host ""
Write-Host "============================================================" -ForegroundColor Cyan
Write-Host "  MeshForge Installer (Windows x64)" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan
Write-Host "  Source : https://github.com/$Repo"
Write-Host "  Target : $BinPath"
Write-Host ""

New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$TmpBin  = Join-Path $TmpDir $AssetName
$TmpSums = Join-Path $TmpDir "SHA256SUMS.txt"

try {
    Write-Host "[1/4] Downloading $AssetName ($Version)..." -ForegroundColor Yellow
    Invoke-WebRequest -Uri $BinUrl -OutFile $TmpBin -UseBasicParsing

    Write-Host "[2/4] Verifying SHA-256 checksum against SHA256SUMS.txt..." -ForegroundColor Yellow
    $Verified = $false
    try {
        Invoke-WebRequest -Uri $SumsUrl -OutFile $TmpSums -UseBasicParsing
        $ExpectedLine = Get-Content $TmpSums | Where-Object { $_ -match ([regex]::Escape($AssetName) + '$') } | Select-Object -First 1
        if (-not $ExpectedLine) {
            throw "Entry for $AssetName not found in SHA256SUMS.txt"
        }
        $ExpectedHash = ($ExpectedLine.Trim() -split '\s+')[0].ToLowerInvariant()
        $ActualHash   = (Get-FileHash -Path $TmpBin -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($ActualHash -ne $ExpectedHash) {
            throw "SHA-256 mismatch! Expected $ExpectedHash, got $ActualHash"
        }
        Write-Host "      SHA-256 verified: $ActualHash" -ForegroundColor Green
        $Verified = $true
    } catch {
        throw "Checksum verification failed: $($_.Exception.Message)"
    }

    if (-not $Verified) {
        throw "Refusing to install unverified binary."
    }

    Write-Host "[3/4] Installing to $InstallDir and updating User PATH..." -ForegroundColor Yellow
    if (Test-Path $BinPath) {
        try {
            Remove-Item -Force $BinPath -ErrorAction Stop
        } catch {
            $OldPath = "$BinPath.old"
            if (Test-Path $OldPath) { Remove-Item -Force $OldPath -ErrorAction SilentlyContinue }
            Rename-Item -Path $BinPath -NewName "meshforge.exe.old" -Force
        }
    }
    Move-Item -Path $TmpBin -Destination $BinPath -Force

    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $Parts = @()
    if ($UserPath) {
        $Parts = $UserPath -split ';' | Where-Object { $_ -and $_.Trim() -ne '' }
    }
    $HasDir = $Parts | Where-Object { $_.TrimEnd('\') -ieq $InstallDir.TrimEnd('\') }
    if (-not $HasDir) {
        $NewUserPath = ($Parts + $InstallDir) -join ';'
        [Environment]::SetEnvironmentVariable("Path", $NewUserPath, "User")
        Write-Host "      Added $InstallDir to User PATH." -ForegroundColor Green
    }
    if (($env:Path -split ';' | Where-Object { $_.TrimEnd('\') -ieq $InstallDir.TrimEnd('\') }).Count -eq 0) {
        $env:Path = "$InstallDir;$env:Path"
    }

    if (-not $NoSetup) {
        Write-Host "[4/4] Auto-configuring MCP for detected AI editors (profile=$Profile)..." -ForegroundColor Yellow
        & $BinPath setup --auto --no-copy --no-path --profile $Profile
    } else {
        Write-Host "[4/4] Skipping MCP auto-setup (MESHFORGE_NO_SETUP=1)." -ForegroundColor Gray
    }

    Write-Host ""
    Write-Host "MeshForge installed successfully!" -ForegroundColor Green
    Write-Host "  Verify anytime : meshforge doctor"
    Write-Host "  Update anytime : meshforge update (auto-updates silently in background every 12h)"
    Write-Host "  Reconfigure MCP: meshforge setup"
    Write-Host "  Build from src : cargo install --git https://github.com/$Repo"
    Write-Host ""
} catch {
    Write-Host ""
    Write-Host "Installation failed: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host "Alternative (compile locally from open-source Rust, zero SmartScreen/AV warnings):" -ForegroundColor Yellow
    Write-Host "  cargo install --git https://github.com/$Repo" -ForegroundColor White
    Write-Host "  meshforge setup" -ForegroundColor White
    Write-Host ""
    exit 1
} finally {
    if (Test-Path $TmpDir) {
        Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
    }
}
