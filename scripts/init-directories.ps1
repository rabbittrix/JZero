# JZero workspace — section 1 directory tree (Windows)
# Run from repository root: .\scripts\init-directories.ps1

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$dirs = @(
    "crates/jzero-lexer/src",
    "crates/jzero-parser/src",
    "crates/jzero-ast/src",
    "crates/jzero-types/src",
    "crates/jzero-ir/src",
    "crates/jzero-optimizer/src",
    "crates/jzero-codegen/src",
    "crates/jzero-runtime/src",
    "crates/jzero-arena/src",
    "crates/jzero-scheduler/src",
    "crates/jzero-lsp/src",
    "crates/jzero-jsp-migrator/src",
    "crates/jzero-cli/src",
    "tests/unit",
    "tests/integration",
    "tests/benchmarks/benches",
    "examples/hello-world",
    "examples/kafka-consumer",
    "examples/jsp-migration-demo",
    "docs/specification",
    "docs/migration-guide",
    "docs/performance-tuning"
)

foreach ($d in $dirs) {
    New-Item -ItemType Directory -Force -Path $d | Out-Null
}

Write-Host "JZero directory structure ready under $root"