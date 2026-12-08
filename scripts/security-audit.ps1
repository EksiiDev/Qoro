param(
    [switch]$FailOnWarnings
)

$ErrorActionPreference = "Continue"

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $RepoRoot

$mingw = "C:\Users\Kerem\AppData\Local\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin"
$scannerDir = Join-Path $RepoRoot "tools\scanners"
$venvScripts = Join-Path $scannerDir "venv\Scripts"

foreach ($p in @("$env:USERPROFILE\.cargo\bin", $mingw, $scannerDir, $venvScripts)) {
    if (Test-Path $p) {
        $env:PATH = "$p;$env:PATH"
    }
}

$results = @()
$failed = $false

function Record-Step {
    param([string]$Name, [int]$ExitCode, [string]$Note)
    $script:results += [PSCustomObject]@{
        Scanner = $Name
        Status  = if ($ExitCode -eq 0) { "PASS" } else { "FAIL ($ExitCode)" }
        Note    = $Note
    }
    if ($ExitCode -ne 0) {
        $script:failed = $true
    }
}

Write-Host "`n=== 1/5 Trivy (CVE + Misconfig + Secrets) ===" -ForegroundColor Cyan
if (Get-Command trivy -ErrorAction SilentlyContinue) {
    trivy fs --scanners vuln,misconfig,secret --skip-dirs tools --skip-dirs target --skip-dirs .git --severity LOW,MEDIUM,HIGH,CRITICAL --exit-code 1 .
    Record-Step "Trivy" $LASTEXITCODE "Cargo.lock, Dockerfile, IaC, secrets"
} else {
    Write-Warning "trivy not found in PATH or tools/scanners"
    Record-Step "Trivy" 1 "Binary missing"
}

Write-Host "`n=== 2/5 Gitleaks (Source & Repo Secrets) ===" -ForegroundColor Cyan
if (Get-Command gitleaks -ErrorAction SilentlyContinue) {
    gitleaks dir . --config .gitleaks.toml
    Record-Step "Gitleaks" $LASTEXITCODE "Secret & token leak check"
} else {
    Write-Warning "gitleaks not found in PATH or tools/scanners"
    Record-Step "Gitleaks" 1 "Binary missing"
}

Write-Host "`n=== 3/5 RustSec cargo-audit (Cargo Advisories) ===" -ForegroundColor Cyan
if (Get-Command cargo-audit -ErrorAction SilentlyContinue) {
    $auditArgs = @("audit")
    if ($FailOnWarnings) { $auditArgs += "--deny"; $auditArgs += "warnings" }
    cargo @auditArgs
    Record-Step "cargo-audit" $LASTEXITCODE "RustSec vulnerability DB"
} else {
    Write-Warning "cargo-audit not found"
    Record-Step "cargo-audit" 1 "Binary missing"
}

Write-Host "`n=== 4/5 mobsfscan (Android & iOS Mobile SAST) ===" -ForegroundColor Cyan
if (Get-Command mobsfscan -ErrorAction SilentlyContinue) {
    mobsfscan android ios
    $mobExit = $LASTEXITCODE
    Record-Step "mobsfscan" $mobExit "Android + iOS OWASP MASVS static rules"
} else {
    Write-Warning "mobsfscan not found in tools/scanners/venv"
    Record-Step "mobsfscan" 1 "Binary missing"
}

Write-Host "`n=== 5/5 Semgrep SAST (Rust, Kotlin, Swift, Dockerfile) ===" -ForegroundColor Cyan
if (Get-Command semgrep -ErrorAction SilentlyContinue) {
    $env:PYTHONIOENCODING = "utf-8"
    semgrep scan --no-git-ignore --config p/default --config p/dockerfile --error --severity ERROR crates android ios deploy
    $semExit = $LASTEXITCODE
    Record-Step "Semgrep" $semExit "OSS SAST (Rust, Kotlin, Swift, Dockerfile)"
} else {
    Write-Warning "semgrep not found in tools/scanners/venv"
    Record-Step "Semgrep" 1 "Binary missing"
}

Write-Host "`n=== MobSF Binary APK/IPA Scan Note ===" -ForegroundColor DarkGray
Write-Host "When APK/IPA artifacts are downloaded from GitHub Actions, run MobSF Docker:"
Write-Host "  docker run -it --rm -p 8000:8000 opensecurity/mobile-security-framework-mobsf:latest"

Write-Host "`n=== Summary ===" -ForegroundColor Cyan
$results | Format-Table -AutoSize

Pop-Location
if ($failed) { exit 1 } else { exit 0 }
