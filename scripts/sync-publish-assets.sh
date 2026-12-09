#!/usr/bin/env bash
# Copy root README and license files into each publishable crate (crates.io package layout).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FILES=(README.md LICENSE-MIT LICENSE-APACHE)

shopt -s nullglob
for toml in "$ROOT"/crates/*/Cargo.toml; do
  crate_dir="$(dirname "$toml")"
  for file in "${FILES[@]}"; do
    src="$ROOT/$file"
    if [[ ! -f "$src" ]]; then
      echo "missing $src" >&2
      exit 1
    fi
    cp -f "$src" "$crate_dir/$file"
  done
  echo "Synced publish assets -> $crate_dir"
done