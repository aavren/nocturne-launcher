#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local/bin}"
DRY_RUN=0
INSTALL_DEPS=1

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
      --no-deps      Skip system dependency installation

Nocturne is a standalone GTK3 application launcher. It is window-manager
agnostic: bind your WM's launcher key to `nocturne-launcher` (e.g. Super+Space).

The script detects your distribution and installs the build dependencies
(rust/cargo, GTK3 development files, pkg-config) automatically. Flatpak apps
are discovered from /var/lib/flatpak/app and ~/.local/share/flatpak/app.

EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    -h|--help) usage; exit 0 ;;
    -n|--dry-run) DRY_RUN=1; shift ;;
    --prefix)
      [[ $# -ge 2 ]] || fail "--prefix needs a directory"
      PREFIX="$2"; shift 2 ;;
    --no-deps) INSTALL_DEPS=0; shift ;;
    *) fail "unknown option: $1" ;;
  esac
done

distro_id() {
  if [[ -f /etc/os-release ]]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    printf '%s' "${ID:-}"
  else
    printf 'unknown'
  fi
}

run_as_root() {
  if [[ $EUID -eq 0 ]]; then
    "$@"
  else
    sudo "$@"
  fi
}

ensure_command() {
  command -v "$1" >/dev/null 2>&1
}

ensure_rust() {
  if ensure_command cargo && ensure_command rustc; then
    return 0
  fi
  info "rust not found; installing via rustup"
  if (( DRY_RUN )); then return 0; fi
  if ! ensure_command curl && ! ensure_command wget; then
    fail "curl or wget is required to install rustup"
  fi
  if ensure_command curl; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  else
    wget -qO- https://sh.rustup.rs | sh -s -- -y
  fi
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env" 2>/dev/null || true
  export PATH="$HOME/.cargo/bin:$PATH"
  ensure_command cargo || fail "rust installation failed"
  ok "rust installed"
}

ensure_gtk() {
  pkg-config --exists gtk+-3.0 || fail "gtk+-3.0 development files are required"
}

install_arch() {
  run_as_root pacman -Syu --needed --noconfirm cargo gtk3 pkgconf flatpak
}
install_debian() {
  run_as_root apt-get update
  run_as_root apt-get install -y cargo libgtk-3-dev pkg-config flatpak
}
install_ubuntu() { install_debian; }
install_fedora() {
  run_as_root dnf install -y cargo gtk3-devel pkgconf-pkg-config flatpak
}
install_alpine() {
  run_as_root apk add cargo gtk+3.0-dev pkgconf flatpak
}
install_gentoo() {
  run_as_root emerge --ask dev-lang/rust x11-libs/gtk+ dev-util/pkgconfig app-flatpak/flatpak
}

install_dependencies() {
  local distro
  distro="$(distro_id)"
  info "detected distribution: $distro"
  case "$distro" in
    arch|instantos) install_arch ;;
    debian|ubuntu) install_debian ;;
    fedora) install_fedora ;;
    alpine) install_alpine ;;
    gentoo) install_gentoo ;;
    *)
      info "unknown distribution '$distro'; skipping automatic dependency install"
      info "please install: rust/cargo, GTK3 development files, pkg-config manually"
      ;;
  esac
}

if (( INSTALL_DEPS )); then
  install_dependencies
fi

ensure_rust
ensure_gtk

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
info "bind your window manager's launcher key to: $PREFIX/nocturne-launcher"
