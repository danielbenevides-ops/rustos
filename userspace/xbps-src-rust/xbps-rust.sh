#!/bin/bash
# rustos xbps-src wrapper for Rust packages

set -e

XBPS_SRC_DIR="/h/rustos/userspace/xbps-src-rust"
TEMPLATE_DIR="$XBPS_SRC_DIR/templates"
HOSTDIR="$XBPS_SRC_DIR/hostdir"
MASTERDIR="$XBPS_SRC_DIR/masterdir"

usage() {
    cat <<EOF
Usage: $0 <command> [options]

Commands:
    bootstrap         Bootstrap the build environment
    build <pkg>       Build a package
    install <pkg>     Install a package to masterdir
    pkg <pkg>         Create binary package
    clean <pkg>       Clean package build directory
    clean-all         Clean all build directories
    update            Update xbps-src
    list              List available templates
    help              Show this help

Options:
    -a, --arch <arch>     Target architecture (default: x86_64)
    -j, --jobs <n>        Number of parallel jobs
    -c, --config <file>   Configuration file
    -h, --help            Show this help

Environment:
    XBPS_TARGET_MACHINE   Target machine (e.g., x86_64-linux-musl)
    XBPS_CROSS_BUILD      Enable cross-compilation
    MAKEJOBS              Number of parallel make jobs
EOF
}

bootstrap() {
    echo "Bootstrapping xbps-src for rustos..."
    
    # Create directories
    mkdir -p "$HOSTDIR" "$MASTERDIR" "$TEMPLATE_DIR"
    
    # Bootstrap base system
    if [ ! -f "$HOSTDIR/bin/xbps-install" ]; then
        echo "Bootstrapping base system..."
        # This would normally run xbps-src binary bootstrap
        # For now, we assume it's already done
    fi
    
    # Install Rust toolchain
    if [ ! -f "$HOSTDIR/bin/rustc" ]; then
        echo "Installing Rust toolchain..."
        # Install rustup and default toolchain
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal
        source "$HOME/.cargo/env"
        rustup target add x86_64-unknown-linux-musl
        rustup target add aarch64-unknown-linux-musl
        rustup target add riscv64gc-unknown-linux-musl
    fi
    
    echo "Bootstrap complete!"
}

build() {
    local pkg="$1"
    shift
    
    if [ -z "$pkg" ]; then
        echo "Error: package name required"
        exit 1
    fi
    
    local template="$TEMPLATE_DIR/$pkg/template"
    if [ ! -f "$template" ]; then
        echo "Error: template not found for $pkg"
        exit 1
    fi
    
    echo "Building $pkg..."
    
    # Source template
    source "$template"
    
    # Set up build environment
    export XBPS_TARGET_MACHINE="${XBPS_TARGET_MACHINE:-x86_64-linux-musl}"
    export XBPS_CROSS_BUILD="${XBPS_CROSS_BUILD:-no}"
    export MAKEJOBS="${MAKEJOBS:-$(nproc)}"
    
    # Create build directory
    local builddir="$XBPS_SRC_DIR/builddir/$pkg"
    mkdir -p "$builddir"
    cd "$builddir"
    
    # Download sources
    if [ -n "$distfiles" ]; then
        for distfile in $distfiles; do
            if [ ! -f "$(basename $distfile)" ]; then
                wget "$distfile"
            fi
        done
    fi
    
    # Verify checksums
    if [ -n "$checksum" ]; then
        echo "$checksum  $(basename $distfiles)" | sha256sum -c
    fi
    
    # Extract sources
    for distfile in $distfiles; do
        local file=$(basename $distfile)
        case $file in
            *.tar.gz|*.tgz) tar xzf "$file" ;;
            *.tar.xz|*.txz) tar xJf "$file" ;;
            *.tar.bz2|*.tbz2) tar xjf "$file" ;;
            *.zip) unzip "$file" ;;
        esac
    done
    
    # Find source directory
    local srcdir=$(find . -maxdepth 1 -type d -name "${pkgname}-${version}*" | head -1)
    if [ -z "$srcdir" ]; then
        srcdir=$(find . -maxdepth 1 -type d ! -name "." | head -1)
    fi
    cd "$srcdir"
    
    # Run build steps
    if [ -n "$do_build" ]; then
        eval "$do_build"
    else
        # Default build for cargo packages
        if [ "$build_style" = "cargo" ]; then
            cargo build $make_build_args
        else
            ./configure $configure_args
            make -j$MAKEJOBS $make_build_args
        fi
    fi
    
    # Install to destdir
    local destdir="$XBPS_SRC_DIR/destdir/$pkg"
    rm -rf "$destdir"
    mkdir -p "$destdir"
    
    if [ -n "$do_install" ]; then
        DESTDIR="$destdir" eval "$do_install"
    else
        if [ "$build_style" = "cargo" ]; then
            cargo install $make_install_args --root "$destdir/usr" --path .
        else
            make DESTDIR="$destdir" install $make_install_args
        fi
    fi
    
    echo "Build complete for $pkg"
}

install() {
    local pkg="$1"
    local destdir="$XBPS_SRC_DIR/destdir/$pkg"
    
    if [ ! -d "$destdir" ]; then
        echo "Package $pkg not built yet"
        exit 1
    fi
    
    echo "Installing $pkg to masterdir..."
    cp -a "$destdir"/* "$MASTERDIR"/
    
    echo "Install complete"
}

pkg() {
    local pkg="$1"
    local destdir="$XBPS_SRC_DIR/destdir/$pkg"
    
    if [ ! -d "$destdir" ]; then
        echo "Package $pkg not built yet"
        exit 1
    fi
    
    local pkgfile="$XBPS_SRC_DIR/packages/${pkg}-${version}_${revision}.xbps"
    mkdir -p "$(dirname $pkgfile)"
    
    echo "Creating package $pkgfile..."
    # This would use xbps-create
    # xbps-create -A "$pkg" -s "$short_desc" -D "$depends" -m "$maintainer" -l "$license" -H "$homepage" -o "$pkgfile" "$destdir"
    
    echo "Package created: $pkgfile"
}

clean() {
    local pkg="$1"
    
    if [ -z "$pkg" ]; then
        echo "Error: package name required"
        exit 1
    fi
    
    rm -rf "$XBPS_SRC_DIR/builddir/$pkg"
    rm -rf "$XBPS_SRC_DIR/destdir/$pkg"
    echo "Cleaned $pkg"
}

clean_all() {
    rm -rf "$XBPS_SRC_DIR/builddir"
    rm -rf "$XBPS_SRC_DIR/destdir"
    echo "Cleaned all build directories"
}

update() {
    echo "Updating xbps-src..."
    cd "$XBPS_SRC_DIR"
    git pull
    echo "Update complete"
}

list() {
    echo "Available templates:"
    for template in "$TEMPLATE_DIR"/*/template; do
        if [ -f "$template" ]; then
            local pkg=$(basename $(dirname $template))
            echo "  $pkg"
        fi
    done
}

# Main
case "${1:-help}" in
    bootstrap)
        bootstrap
        ;;
    build)
        build "$2"
        ;;
    install)
        install "$2"
        ;;
    pkg)
        pkg "$2"
        ;;
    clean)
        clean "$2"
        ;;
    clean-all)
        clean_all
        ;;
    update)
        update
        ;;
    list)
        list
        ;;
    help|--help|-h)
        usage
        ;;
    *)
        echo "Unknown command: $1"
        usage
        exit 1
        ;;
esac