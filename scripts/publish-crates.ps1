# Low-level crates.io publish loop. Prefer:
#   .\scripts\publish.ps1          # dry-run (default)
#   .\scripts\publish.ps1 -Publish
# Prereqs: cargo login <token>, and crate names must be available on your account.
param(
    [switch]$DryRun,
    [switch]$SkipAssetSync
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

if (-not $SkipAssetSync) {
    & "$PSScriptRoot\sync-publish-assets.ps1"
}

$crates = @(
    "jzero-aot-ast",
    "jzero-aot-arena",
    "jzero-aot-lexer",
    "jzero-aot-parser",
    "jzero-aot-types",
    "jzero-aot-ir",
    "jzero-aot-optimizer",
    "jzero-aot-runtime",
    "jzero-aot-scheduler",
    "jzero-aot-codegen",
    "jzero-aot-verify",
    "jzero-aot-enterprise",
    "jzero-aot-jsp-migrator",
    "jzero-aot-lsp",
    "jzero-aot-cli"
)

Push-Location $root
try {
    foreach ($crate in $crates) {
        Write-Host "=== $crate ===" -ForegroundColor Cyan
        $args = @("-p", $crate, "--allow-dirty")
        if ($DryRun) { $args += "--dry-run" }
        cargo publish @args
        if ($LASTEXITCODE -ne 0) {
            throw "publish failed for $crate (exit $LASTEXITCODE)"
        }
        if (-not $DryRun) {
            Start-Sleep -Seconds 15
        }
    }
    Write-Host "All crates published." -ForegroundColor Green
} finally {
    Pop-Location
}