#!/bin/bash
# Build script for rustos-mkiso

set -e

echo "Building rustos-mkiso..."

# Check if we're in the right directory
if [ ! -f "Cargo.toml" ]; then
    echo "Error: Cargo.toml not found. Run from rustos-mkiso directory."
    exit 1
fi

# Build release
cargo build --release

echo ""
echo "Build successful!"
echo "Binary: ./target/release/rustos-mkiso"
echo ""
echo "Usage examples:"
echo "  ./target/release/rustos-mkiso --profile base"
echo "  ./target/release/rustos-mkiso --profile desktop"
echo "  ./target/release/rustos-mkiso --profile dev"
echo "  ./target/release/rustos-mkiso --output-dir /path/to/output"
echo "  ./target/release/rustos-mkiso --verbose"
echo "  ./target/release/rustos-mkiso --dry-run"
echo "  ./target/release/rustos-mkiso list-profiles"
echo "  ./target/release/rustos-mkiso validate"
echo "  ./target/release/rustos-mkiso generate-config --output rustos-mkiso.toml"