# Copy root README and license files into each publishable crate (crates.io requires them in the package root).
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$files = @("README.md", "LICENSE-MIT", "LICENSE-APACHE")

Get-ChildItem "$root\crates\*\Cargo.toml" | ForEach-Object {
    $crateDir = $_.Directory.FullName
    foreach ($file in $files) {
        Copy-Item -Path (Join-Path $root $file) -Destination (Join-Path $crateDir $file) -Force
    }
    Write-Host "Synced publish assets -> $crateDir"
}