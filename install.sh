#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local/bin}"
DRY_RUN=0

info() { printf '\033[1;34m::\033[0m %s\n' "$*"; }
ok()   { printf '\033[1;32m>\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31mx\033[0m %s\n' "$*" >&2; exit 1; }

usage() {
  cat <<'EOF'
nocturne-launcher installer

Usage: ./install.sh [options]

Options:
  -h, --help         Show this help
  -n, --dry-run      Preview without building or installing
      --prefix DIR   Install directory (default: ~/.local/bin)

Requires cargo, rustc, and GTK3 development files.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    -h|--help) usage; exit 0 ;;
    -n|--dry-run) DRY_RUN=1; shift ;;
    --prefix)
      [[ $# -ge 2 ]] || fail "--prefix needs a directory"
      PREFIX="$2"; shift 2 ;;
    *) fail "unknown option: $1" ;;
  esac
done

command -v cargo >/dev/null 2>&1 || fail "cargo is required"
command -v rustc >/dev/null 2>&1 || fail "rustc is required"
command -v pkg-config >/dev/null 2>&1 || fail "pkg-config is required"
pkg-config --exists gtk+-3.0 || fail "gtk+-3.0 development files are required"

if (( DRY_RUN )); then
  info "would build $REPO_DIR with cargo --release"
  info "would install nocturne-launcher into $PREFIX"
  exit 0
fi

info "building nocturne-launcher"
cargo build --release --manifest-path "$REPO_DIR/Cargo.toml"
mkdir -p "$PREFIX"
install -m 755 "$REPO_DIR/target/release/nocturne-launcher" "$PREFIX/nocturne-launcher"
ok "installed $PREFIX/nocturne-launcher"
