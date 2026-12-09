#!/bin/sh
# build-all.sh - Build all WireGuard VPN packages

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
SRCPKGS_DIR="$SCRIPT_DIR/srcpkgs"
XBPS_SRC_DIR="${XBPS_SRC_DIR:-/void-packages}"

usage() {
  cat <<EOF
Usage: $0 [OPTIONS] [PACKAGES...]

Build WireGuard VPN packages using xbps-src.

Options:
  -d, --dir DIR       xbps-src directory (default: /void-packages)
  -c, --clean         Clean build directory first
  -i, --install       Install packages after build
  -h, --help          Show this help

Packages (default: all):
  wireguard-tools
  wireguard-dkms
  wireguard-go
  wg-dashboard
  wg-gen-web
  wg-easy

Examples:
  $0
  $0 --clean --install
  $0 wireguard-tools wireguard-dkms
  $0 -d /custom/void-packages wg-dashboard
EOF
}

PACKAGES="wireguard-tools wireguard-dkms wireguard-go wg-dashboard wg-gen-web wg-easy"
CLEAN=false
INSTALL=false

# Parse options
while [ $# -gt 0 ]; do
  case "$1" in
    -d|--dir) XBPS_SRC_DIR="$2"; shift 2 ;;
    -c|--clean) CLEAN=true; shift ;;
    -i|--install) INSTALL=true; shift ;;
    -h|--help) usage; exit 0 ;;
    *) PACKAGES="$*"; break ;;
  esac
done

[ -d "$XBPS_SRC_DIR" ] || die "xbps-src directory not found: $XBPS_SRC_DIR"

# Symlink srcpkgs to xbps-src
for pkg in $PACKAGES; do
  if [ -d "$SRCPKGS_DIR/$pkg" ]; then
    ln -sf "$SRCPKGS_DIR/$pkg" "$XBPS_SRC_DIR/srcpkgs/$pkg"
    echo "Linked $pkg"
  else
    echo "Warning: Package not found: $pkg"
  fi
done

cd "$XBPS_SRC_DIR"

if [ "$CLEAN" = true ]; then
  echo "Cleaning..."
  ./xbps-src clean $PACKAGES
fi

echo "Building packages: $PACKAGES"
./xbps-src pkg $PACKAGES

if [ "$INSTALL" = true ]; then
  echo "Installing packages..."
  xi $PACKAGES
fi

echo "Build complete!"
echo "Packages in: $XBPS_SRC_DIR/hostdir/binpkgs/"