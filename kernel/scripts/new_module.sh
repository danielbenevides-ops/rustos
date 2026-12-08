#!/bin/bash
# Create New Rust Kernel Module from Template
# Usage: ./new_module.sh <name> <type> [destination]

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
TEMPLATES_DIR="$PROJECT_ROOT/templates"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }

usage() {
    cat <<EOF
Usage: $0 <module_name> <type> [destination]

Create a new Rust kernel module from a template.

Types:
    driver       Character/block device driver
    filesystem   Filesystem (VFS)
    net          Network driver
    char         Character device

Arguments:
    module_name  Name of the new module (snake_case)
    type         Template type (driver|filesystem|net|char)
    destination  Output directory (default: ./modules/<module_name>)

Examples:
    $0 my_driver driver
    $0 my_fs filesystem ./my_project
    $0 my_net net
EOF
}

MODULE_NAME="${1:-}"
MODULE_TYPE="${2:-}"
DESTINATION="${3:-}"

if [[ -z "$MODULE_NAME" || -z "$MODULE_TYPE" ]]; then
    log_error "Module name and type are required"
    usage
    exit 1
fi

# Validate module name (snake_case)
if [[ ! "$MODULE_NAME" =~ ^[a-z][a-z0-9_]*$ ]]; then
    log_error "Module name must be snake_case (lowercase letters, numbers, underscores)"
    exit 1
fi

# Validate type
case "$MODULE_TYPE" in
    driver|filesystem|net|char)
        ;;
    *)
        log_error "Invalid type: $MODULE_TYPE"
        usage
        exit 1
        ;;
esac

TEMPLATE_DIR="$TEMPLATES_DIR/$MODULE_TYPE"
if [[ ! -d "$TEMPLATE_DIR" ]]; then
    log_error "Template not found: $TEMPLATE_DIR"
    exit 1
fi

# Default destination
if [[ -z "$DESTINATION" ]]; then
    DESTINATION="$PROJECT_ROOT/modules/$MODULE_NAME"
fi

DESTINATION="$(realpath "$DESTINATION")"

if [[ -d "$DESTINATION" ]]; then
    log_error "Destination already exists: $DESTINATION"
    exit 1
fi

log_info "Creating module: $MODULE_NAME (type: $MODULE_TYPE)"
log_info "Destination: $DESTINATION"

# Copy template
mkdir -p "$DESTINATION"
cp -r "$TEMPLATE_DIR"/* "$DESTINATION/"

# Replace template placeholders
find "$DESTINATION" -type f -name "*.toml" -o -name "*.rs" -o -name "*.md" -o -name "Makefile" | while read file; do
    sed -i "s/rust_driver_template/$MODULE_NAME/g" "$file"
    sed -i "s/rust_fs_template/$MODULE_NAME/g" "$file"
    sed -i "s/rust_net_template/$MODULE_NAME/g" "$file"
    sed -i "s/rust_char_template/$MODULE_NAME/g" "$file"
    sed -i "s/RustDriverTemplate/$(echo "$MODULE_NAME" | sed 's/_//g' | sed 's/\b\w/\U&/g')/g" "$file"
    sed -i "s/RustFsTemplate/$(echo "$MODULE_NAME" | sed 's/_//g' | sed 's/\b\w/\U&/g')/g" "$file"
    sed -i "s/RustNetTemplate/$(echo "$MODULE_NAME" | sed 's/_//g' | sed 's/\b\w/\U&/g')/g" "$file"
    sed -i "s/RustCharTemplate/$(echo "$MODULE_NAME" | sed 's/_//g' | sed 's/\b\w/\U&/g')/g" "$file"
    sed -i "s/RUST_DRIVER_TEMPLATE/$(echo "$MODULE_NAME" | tr '[:lower:]' '[:upper:]')/g" "$file"
    sed -i "s/RUST_FS_TEMPLATE/$(echo "$MODULE_NAME" | tr '[:lower:]' '[:upper:]')/g" "$file"
    sed -i "s/RUST_NET_TEMPLATE/$(echo "$MODULE_NAME" | tr '[:lower:]' '[:upper:]')/g" "$file"
    sed -i "s/RUST_CHAR_TEMPLATE/$(echo "$MODULE_NAME" | tr '[:lower:]' '[:upper:]')/g" "$file"
done

# Update Cargo.toml with proper metadata
CARGO_TOML="$DESTINATION/Cargo.toml"
if [[ -f "$CARGO_TOML" ]]; then
    sed -i "s/name = \"rust_.*_template\"/name = \"$MODULE_NAME\"/" "$CARGO_TOML"
    sed -i "s/description = \".*\"/description = \"Rust kernel module: $MODULE_NAME\"/" "$CARGO_TOML"
fi

# Update module metadata in lib.rs
LIB_RS="$DESTINATION/src/lib.rs"
if [[ -f "$LIB_RS" ]]; then
    MODULE_UPPER=$(echo "$MODULE_NAME" | tr '[:lower:]' '[:upper:]')
    sed -i "s/name: b\"rust_.*_template\"/name: b\"$MODULE_NAME\"/" "$LIB_RS"
    sed -i "s/description: b\".*\"/description: b\"Rust kernel module: $MODULE_NAME\"/" "$LIB_RS"
fi

# Update Makefile
MAKEFILE="$DESTINATION/Makefile"
if [[ -f "$MAKEFILE" ]]; then
    sed -i "s/obj-\$(CONFIG_RUST_DRIVER_TEMPLATE)/obj-\$(CONFIG_${MODULE_UPPER})/" "$MAKEFILE"
    sed -i "s/rust_driver_template-y/$MODULE_NAME-y/" "$MAKEFILE"
    sed -i "s/rust_driver_template-objs/$MODULE_NAME-objs/" "$MAKEFILE"
fi

log_success "Module created at: $DESTINATION"
echo
echo "Next steps:"
echo "  1. cd $DESTINATION"
echo "  2. Edit src/lib.rs to implement your module"
echo "  3. Generate bindings: python3 ../../bindgen/generate_bindings.py --kernel-src /lib/modules/\$(uname -r)/build --arch x86_64 --output src/bindings.rs"
echo "  4. Build: make -C /lib/modules/\$(uname -r)/build M=\$(pwd) modules"
echo "  5. Test: cargo test --target x86_64-unknown-linux-gnu -Z build-std=core,alloc -Z build-std-features=panic_immediate_abort"