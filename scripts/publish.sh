#!/usr/bin/env bash
# Publish jzero-aot-* crates to crates.io in dependency order.
# Default: --dry-run (no upload). Pass --publish to upload for real.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DRY_RUN=1
SKIP_SYNC=0
FROM_CRATE=""
SLEEP_SECS="${JZERO_PUBLISH_SLEEP:-15}"

usage() {
  cat <<'EOF'
Usage: scripts/publish.sh [OPTIONS]

Options:
  --dry-run            Verify packaging only (default)
  --publish            Upload to crates.io
  --skip-asset-sync    Do not copy README/LICENSE into crate folders
  --from <crate>       Resume from this package (e.g. jzero-aot-verify)
  -h, --help           Show this help

Environment:
  JZERO_PUBLISH_SLEEP  Seconds between uploads (default: 15)

Examples:
  ./scripts/publish.sh
  ./scripts/publish.sh --publish
  ./scripts/publish.sh --publish --from jzero-aot-enterprise
EOF
}

CRATES=(
  jzero-aot-ast
  jzero-aot-arena
  jzero-aot-lexer
  jzero-aot-parser
  jzero-aot-types
  jzero-aot-ir
  jzero-aot-optimizer
  jzero-aot-runtime
  jzero-aot-scheduler
  jzero-aot-codegen
  jzero-aot-verify
  jzero-aot-enterprise
  jzero-aot-jsp-migrator
  jzero-aot-lsp
  jzero-aot-cli
)

while [[ $# -gt 0 ]]; do
  case "$1" in
    --publish)
      DRY_RUN=0
      shift
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    --skip-asset-sync)
      SKIP_SYNC=1
      shift
      ;;
    --from)
      if [[ $# -lt 2 ]]; then
        echo "error: --from requires a crate name" >&2
        exit 1
      fi
      FROM_CRATE="$2"
      shift 2
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ ! -f "$ROOT/Cargo.toml" ]]; then
  echo "error: $ROOT/Cargo.toml not found" >&2
  exit 1
fi

sync_assets() {
  if [[ -x "$ROOT/scripts/sync-publish-assets.sh" ]]; then
    bash "$ROOT/scripts/sync-publish-assets.sh"
    return
  fi
  if [[ -f "$ROOT/scripts/sync-publish-assets.sh" ]]; then
    bash "$ROOT/scripts/sync-publish-assets.sh"
    return
  fi
  if command -v pwsh >/dev/null 2>&1; then
    pwsh -NoProfile -File "$ROOT/scripts/sync-publish-assets.ps1"
    return
  fi
  if command -v powershell >/dev/null 2>&1; then
    powershell -NoProfile -File "$ROOT/scripts/sync-publish-assets.ps1"
    return
  fi
  echo "error: no sync-publish-assets.sh and PowerShell not found" >&2
  exit 1
}

publish_one() {
  local crate=$1
  local -a args=(-p "$crate" --allow-dirty)
  if [[ "$DRY_RUN" -eq 1 ]]; then
    args+=(--dry-run)
  fi
  cargo publish "${args[@]}"
}

cd "$ROOT"

if [[ "$SKIP_SYNC" -eq 0 ]]; then
  sync_assets
fi

if [[ -n "$FROM_CRATE" ]]; then
  found=0
  for crate in "${CRATES[@]}"; do
    if [[ "$crate" == "$FROM_CRATE" ]]; then
      found=1
    fi
    if [[ "$found" -eq 0 ]]; then
      continue
    fi
    echo "=== $crate ==="
    if ! publish_one "$crate"; then
      echo "error: publish failed for $crate (exit $?)" >&2
      echo "Resume with: $0 --publish --from $crate" >&2
      exit 1
    fi
    if [[ "$DRY_RUN" -eq 0 ]]; then
      sleep "$SLEEP_SECS"
    fi
  done
  if [[ "$found" -eq 0 ]]; then
    echo "error: unknown crate for --from: $FROM_CRATE" >&2
    exit 1
  fi
else
  for crate in "${CRATES[@]}"; do
    echo "=== $crate ==="
    if ! publish_one "$crate"; then
      echo "error: publish failed for $crate (exit $?)" >&2
      echo "Resume with: $0 --publish --from $crate" >&2
      exit 1
    fi
    if [[ "$DRY_RUN" -eq 0 ]]; then
      sleep "$SLEEP_SECS"
    fi
  done
fi

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "Dry-run complete. Use --publish to upload."
else
  echo "All crates published."
fi