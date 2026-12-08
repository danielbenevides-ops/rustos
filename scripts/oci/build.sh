#!/bin/bash
# OCI Image Builder - Build Script
# Builds the Rust project and installs the binary

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$SCRIPT_DIR"
BUILD_DIR="$PROJECT_DIR/target/release"
BINARY_NAME="oci-builder"

echo "Building OCI Image Builder..."
echo "Project directory: $PROJECT_DIR"

# Check if Rust is installed
if ! command -v cargo &> /dev/null; then
    echo "Error: Rust/Cargo not found. Please install Rust first."
    echo "Visit: https://rustup.rs/"
    exit 1
fi

# Build the project
cd "$PROJECT_DIR"
echo "Running cargo build --release..."
cargo build --release

if [ $? -ne 0 ]; then
    echo "Build failed!"
    exit 1
fi

# Check if binary was created
if [ ! -f "$BUILD_DIR/$BINARY_NAME" ]; then
    echo "Error: Binary not found at $BUILD_DIR/$BINARY_NAME"
    exit 1
fi

echo "Build successful!"
echo "Binary location: $BUILD_DIR/$BINARY_NAME"

# Optionally install to /usr/local/bin
if [ "${1:-}" = "--install" ]; then
    echo "Installing to /usr/local/bin..."
    sudo cp "$BUILD_DIR/$BINARY_NAME" /usr/local/bin/
    echo "Installation complete!"
    echo "You can now run: oci-builder --help"
fi

# Print usage
echo ""
echo "Usage examples:"
echo "  $BUILD_DIR/$BINARY_NAME build --template package.yaml --arch x86_64"
echo "  $BUILD_DIR/$BINARY_NAME generate-dockerfile --template package.yaml --output Dockerfile"
echo "  $BUILD_DIR/$BINARY_NAME scan --image myapp:latest --scanner trivy"
echo "  $BUILD_DIR/$BINARY_NAME sign --image myapp:latest --keyless"
echo "  $BUILD_DIR/$BINARY_NAME k8s-deploy --image myapp:latest --output ./k8s"
echo "  $BUILD_DIR/$BINARY_NAME push-ghcr --image myapp:latest --owner myorg --repo myapp --tags v1.0.0,latest"