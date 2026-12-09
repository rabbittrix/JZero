# Publish jzero-aot-* crates to crates.io. Default: dry-run only.
# Use: .\scripts\publish.ps1 -Publish   (after GitHub Release CI is green)
param(
    [switch]$Publish,
    [switch]$SkipAssetSync
)

$dryRun = -not $Publish
if ($dryRun) {
    Write-Host "Dry-run mode (pass -Publish to upload to crates.io)." -ForegroundColor Yellow
}

& "$PSScriptRoot\publish-crates.ps1" -DryRun:$dryRun -SkipAssetSync:$SkipAssetSync