#!/bin/bash
#
# RustOS Kernel Build Script
# Builds kernel with Rust support using rust-for-linux toolchain
#

set -euo pipefail

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Configuration
KERNEL_VERSION="6.12.11"
KERNEL_DIR="${KERNEL_DIR:-/h/rustos/linux}"
RUST_TOOLCHAIN="${RUST_TOOLCHAIN:-nightly-2024-01-15}"
CONFIG_FILE="${CONFIG_FILE:-/h/rustos/kernel/config.x86_64}"
OUTPUT_DIR="${OUTPUT_DIR:-/h/rustos/kernel/output}"
JOBS="${JOBS:-$(nproc)}"
BUILD_RUST_MODULES="${BUILD_RUST_MODULES:-1}"

# Rust for Linux configuration
RUST_FOR_LINUX_REPO="https://github.com/Rust-for-Linux/linux.git"
RUST_FOR_LINUX_BRANCH="rust-next"

log_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

log_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $1"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

check_dependencies() {
    log_info "Checking dependencies..."

    local missing=()

    command -v gcc >/dev/null 2>&1 || missing+=("gcc")
    command -v make >/dev/null 2>&1 || missing+=("make")
    command -v bc >/dev/null 2>&1 || missing+=("bc")
    command -v flex >/dev/null 2>&1 || missing+=("flex")
    command -v bison >/dev/null 2>&1 || missing+=("bison")
    command -v openssl >/dev/null 2>&1 || missing+=("openssl")
    command -v dwarves >/dev/null 2>&1 || missing+=("dwarves (pahole)")
    command -v cpio >/dev/null 2>&1 || missing+=("cpio")
    command -v rsync >/dev/null 2>&1 || missing+=("rsync")
    command -v python3 >/dev/null 2>&1 || missing+=("python3")

    if [ ${#missing[@]} -ne 0 ]; then
        log_error "Missing dependencies: ${missing[*]}"
        log_info "Install with: apt-get install -y ${missing[*]} (Debian/Ubuntu)"
        log_info "Or: dnf install -y ${missing[*]} (Fedora)"
        log_info "Or: pacman -S ${missing[*]} (Arch)"
        exit 1
    fi

    # Check Rust
    if ! command -v rustup >/dev/null 2>&1; then
        log_warn "rustup not found. Installing..."
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
        source "$HOME/.cargo/env"
    fi

    log_success "All dependencies satisfied"
}

setup_rust_toolchain() {
    log_info "Setting up Rust toolchain: $RUST_TOOLCHAIN"

    rustup install "$RUST_TOOLCHAIN"
    rustup component add rust-src --toolchain "$RUST_TOOLCHAIN"
    rustup component add rustfmt --toolchain "$RUST_TOOLCHAIN"
    rustup component add clippy --toolchain "$RUST_TOOLCHAIN"

    # Install bindgen
    cargo +"$RUST_TOOLCHAIN" install bindgen-cli --locked

    # Set default
    rustup default "$RUST_TOOLCHAIN"

    log_success "Rust toolchain ready"
}

fetch_kernel_source() {
    if [ -d "$KERNEL_DIR/.git" ]; then
        log_info "Kernel source already exists at $KERNEL_DIR"
        return
    fi

    log_info "Fetching Rust-for-Linux kernel source..."

    git clone --depth 1 --branch "$RUST_FOR_LINUX_BRANCH" \
        "$RUST_FOR_LINUX_REPO" "$KERNEL_DIR"

    log_success "Kernel source fetched"
}

apply_config() {
    log_info "Applying kernel configuration..."

    if [ ! -f "$CONFIG_FILE" ]; then
        log_error "Config file not found: $CONFIG_FILE"
        exit 1
    fi

    cp "$CONFIG_FILE" "$KERNEL_DIR/.config"

    # Apply RustOS config fragment if present (with dedup to avoid repeats)
    RUSTOS_FRAGMENT="/h/rustos/kernel/arch/x86_64/config.rustos"
    if [ -f "$RUSTOS_FRAGMENT" ]; then
        log_info "Applying RustOS config fragment..."
        # Avoid duplicating fragment entries if build.sh is re-run
        # by checking if fragment marker is already in .config
        if grep -q "^# RustOS fragment applied$" "$KERNEL_DIR/.config" 2>/dev/null; then
            log_info "Fragment already applied, skipping..."
        else
            cat "$RUSTOS_FRAGMENT" >> "$KERNEL_DIR/.config"
            echo "# RustOS fragment applied" >> "$KERNEL_DIR/.config"
        fi
    fi

    # Update config with current kernel version
    cd "$KERNEL_DIR"
    make olddefconfig

    # Enable Rust if not already enabled
    ./scripts/config --enable RUST
    ./scripts/config --enable RUST_PROC_MACRO
    ./scripts/config --enable SAMPLES_RUST
    ./scripts/config --enable RUST_MODULES

    log_success "Configuration applied"
}

build_kernel() {
    log_info "Building kernel (jobs: $JOBS)..."

    cd "$KERNEL_DIR"

    # Build kernel
    make -j"$JOBS" \
        KCFLAGS="-Wno-error" \
        LLVM=1 \
        2>&1 | tee "$OUTPUT_DIR/build.log"

    log_success "Kernel built successfully"
}

build_rust_modules() {
    if [ "$BUILD_RUST_MODULES" != "1" ]; then
        log_info "Skipping Rust module build (BUILD_RUST_MODULES=0)"
        return
    fi

    log_info "Building Rust kernel modules..."

    cd "$KERNEL_DIR"

    # Build Rust samples and modules
    make -j"$JOBS" \
        LLVM=1 \
        rustavailable \
        2>&1 | tee -a "$OUTPUT_DIR/build.log"

    # Copy our custom modules and Kbuild to kernel samples/rust directory
    log_info "Copying custom Rust modules to kernel tree..."
    mkdir -p "$KERNEL_DIR/samples/rust/rustos"
    cp /h/rustos/kernel/rust/*.rs "$KERNEL_DIR/samples/rust/rustos/"
    cp /h/rustos/kernel/rust/Kbuild "$KERNEL_DIR/samples/rust/rustos/Makefile"

    make -j"$JOBS" \
        LLVM=1 \
        M=samples/rust \
        2>&1 | tee -a "$OUTPUT_DIR/build.log"

    # Build our custom modules
    make -j"$JOBS" \
        LLVM=1 \
        M=samples/rust/rustos \
        2>&1 | tee -a "$OUTPUT_DIR/build.log"

    log_success "Rust modules built"
}

install_kernel() {
    log_info "Installing kernel to $OUTPUT_DIR..."

    cd "$KERNEL_DIR"

    mkdir -p "$OUTPUT_DIR/boot"
    mkdir -p "$OUTPUT_DIR/lib/modules"

    # Install kernel image
    cp arch/x86/boot/bzImage "$OUTPUT_DIR/boot/vmlinuz-$KERNEL_VERSION-rustos"

    # Install modules
    make INSTALL_MOD_PATH="$OUTPUT_DIR" modules_install

    # Install headers
    make INSTALL_HDR_PATH="$OUTPUT_DIR/usr" headers_install

    # Copy config
    cp .config "$OUTPUT_DIR/boot/config-$KERNEL_VERSION-rustos"

    # Copy System.map
    cp System.map "$OUTPUT_DIR/boot/System.map-$KERNEL_VERSION-rustos"

    log_success "Kernel installed to $OUTPUT_DIR"
}

create_initramfs() {
    log_info "Creating initramfs..."

    local initramfs_dir="$OUTPUT_DIR/initramfs"
    mkdir -p "$initramfs_dir"/{bin,sbin,etc,lib,lib64,dev,proc,sys,run,var,tmp,root}

    # Copy busybox or minimal init tools
    # This is a placeholder - real implementation would copy actual binaries

    cat > "$initramfs_dir/init" << 'EOF'
#!/bin/sh
# RustOS initramfs init script

mount -t devtmpfs devtmpfs /dev
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t tmpfs tmpfs /run

# Load kernel modules
for mod in /lib/modules/*/kernel/**/*.ko; do
    [ -f "$mod" ] && modprobe "$(basename "$mod" .ko)" 2>/dev/null || true
done

# Start udevd
/sbin/udevd --daemon
udevadm trigger --action=add
udevadm settle

# Start dhcpcd for network
/sbin/dhcpcd -b

# Switch to real root
exec switch_root /newroot /sbin/init
EOF

    chmod +x "$initramfs_dir/init"

    # Create initramfs
    cd "$initramfs_dir"
    find . -print0 | cpio --null -ov --format=newc | gzip -9 > "$OUTPUT_DIR/boot/initramfs-$KERNEL_VERSION-rustos.img"

    log_success "Initramfs created"
}

create_boot_config() {
    log_info "Creating boot configuration..."

    cat > "$OUTPUT_DIR/boot/grub.cfg" << EOF
# RustOS GRUB Configuration
set default=0
set timeout=5

menuentry "RustOS $KERNEL_VERSION (Rust-enabled)" {
    linux /boot/vmlinuz-$KERNEL_VERSION-rustos root=/dev/sda1 rw quiet
    initrd /boot/initramfs-$KERNEL_VERSION-rustos.img
}

menuentry "RustOS $KERNEL_VERSION (Debug)" {
    linux /boot/vmlinuz-$KERNEL_VERSION-rustos root=/dev/sda1 rw debug loglevel=7
    initrd /boot/initramfs-$KERNEL_VERSION-rustos.img
}

menuentry "RustOS $KERNEL_VERSION (Recovery)" {
    linux /boot/vmlinuz-$KERNEL_VERSION-rustos root=/dev/sda1 rw single
    initrd /boot/initramfs-$KERNEL_VERSION-rustos.img
}
EOF

    log_success "Boot configuration created"
}

main() {
    log_info "=== RustOS Kernel Build ==="
    log_info "Kernel version: $KERNEL_VERSION"
    log_info "Kernel dir: $KERNEL_DIR"
    log_info "Output dir: $OUTPUT_DIR"
    log_info "Config: $CONFIG_FILE"
    log_info "Rust toolchain: $RUST_TOOLCHAIN"
    log_info "Jobs: $JOBS"

    mkdir -p "$OUTPUT_DIR"

    check_dependencies
    setup_rust_toolchain
    fetch_kernel_source
    apply_config
    build_kernel
    build_rust_modules
    install_kernel
    create_initramfs
    create_boot_config

    log_success "=== Build Complete ==="
    log_info "Kernel: $OUTPUT_DIR/boot/vmlinuz-$KERNEL_VERSION-rustos"
    log_info "Initramfs: $OUTPUT_DIR/boot/initramfs-$KERNEL_VERSION-rustos.img"
    log_info "Config: $OUTPUT_DIR/boot/config-$KERNEL_VERSION-rustos"
    log_info "GRUB config: $OUTPUT_DIR/boot/grub.cfg"
    log_info "Modules: $OUTPUT_DIR/lib/modules/$KERNEL_VERSION-rustos"
}

# Run main if not sourced
if [ "${BASH_SOURCE[0]}" == "${0}" ]; then
    main "$@"
fi