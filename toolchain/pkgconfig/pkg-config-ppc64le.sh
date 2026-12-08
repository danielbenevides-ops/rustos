#!/bin/bash
# pkg-config cross-compilation wrapper for ppc64le
# Usage: pkg-config-ppc64le [options] <package>...
#
# This wrapper sets up the correct environment for cross-compilation pkg-config usage.
# It ensures pkg-config only looks in the target sysroot, not the host system.

# Get the toolchain root directory
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TOOLCHAIN_ROOT="$(dirname "$SCRIPT_DIR")"

# Target configuration
TARGET="ppc64le"
SYSROOT="${TOOLCHAIN_ROOT}/install/sysroot/${TARGET}"

# Verify sysroot exists
if [[ ! -d "${SYSROOT}" ]]; then
    echo "Error: Sysroot not found at ${SYSROOT}" >&2
    echo "Run ./scripts/build-toolchain.sh ${TARGET} sysroot first" >&2
    exit 1
fi

# Set pkg-config environment variables
export PKG_CONFIG_LIBDIR="${SYSROOT}/usr/lib/pkgconfig:${SYSROOT}/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="${SYSROOT}"
export PKG_CONFIG_PATH=""

# Find the real pkg-config binary
REAL_PKG_CONFIG="${PKG_CONFIG_REAL:-pkg-config}"
if ! command -v "${REAL_PKG_CONFIG}" &> /dev/null; then
    echo "Error: pkg-config not found in PATH" >&2
    exit 1
fi

# Execute pkg-config with the configured environment
exec "${REAL_PKG_CONFIG}" "$@"