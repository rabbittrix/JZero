# One-time: set crates.io package names to jzero-aot-* while keeping Rust crate names (jzero_ast, ...).
$ErrorActionPreference = "Stop"
$map = @{
    "jzero-ast"           = @{ publish = "jzero-aot-ast"; lib = "jzero_ast" }
    "jzero-arena"         = @{ publish = "jzero-aot-arena"; lib = "jzero_arena" }
    "jzero-lexer"         = @{ publish = "jzero-aot-lexer"; lib = "jzero_lexer" }
    "jzero-parser"        = @{ publish = "jzero-aot-parser"; lib = "jzero_parser" }
    "jzero-types"         = @{ publish = "jzero-aot-types"; lib = "jzero_types" }
    "jzero-ir"            = @{ publish = "jzero-aot-ir"; lib = "jzero_ir" }
    "jzero-optimizer"     = @{ publish = "jzero-aot-optimizer"; lib = "jzero_optimizer" }
    "jzero-codegen"       = @{ publish = "jzero-aot-codegen"; lib = "jzero_codegen" }
    "jzero-runtime"       = @{ publish = "jzero-aot-runtime"; lib = "jzero_runtime" }
    "jzero-scheduler"     = @{ publish = "jzero-aot-scheduler"; lib = "jzero_scheduler" }
    "jzero-lsp"           = @{ publish = "jzero-aot-lsp"; lib = "jzero_lsp" }
    "jzero-jsp-migrator"  = @{ publish = "jzero-aot-jsp-migrator"; lib = "jzero_jsp_migrator" }
    "jzero-cli"           = @{ publish = "jzero-aot-cli"; lib = $null }
}

$root = Split-Path -Parent $PSScriptRoot
foreach ($entry in $map.GetEnumerator()) {
    $folder = $entry.Key
    $meta = $entry.Value
    $path = Join-Path $root "crates\$folder\Cargo.toml"
  if (-not (Test-Path $path)) { throw "missing $path" }
    $text = Get-Content $path -Raw
    $text = $text -replace "(?m)^name = `"$([regex]::Escape($folder))`"$", "name = `"$($meta.publish)`""
    if ($meta.lib -and ($text -notmatch '^\[lib\]')) {
        $text = $text -replace "(?m)(^\[package\][\s\S]*?homepage\.workspace = true\r?\n)", "`$1`n[lib]`nname = `"$($meta.lib)`"`n"
    }
    Set-Content -Path $path -Value $text -NoNewline
}

# Root workspace: package = for crates.io resolution
$rootToml = Join-Path $root "Cargo.toml"
$toml = Get-Content $rootToml -Raw
foreach ($entry in $map.GetEnumerator()) {
    $folder = $entry.Key
    $publish = $entry.Value.publish
    $pattern = "($([regex]::Escape($folder)) = \{ path = `"crates/$([regex]::Escape($folder))`", version = `"0\.1\.0`" \})"
    $replacement = "$folder = { path = `"crates/$folder`", version = `"0.1.0`", package = `"$publish`" }"
    $toml = $toml -replace $pattern, $replacement
}
Set-Content -Path $rootToml -Value $toml -NoNewline
Write-Host "Renamed crates.io package names to jzero-aot-*"