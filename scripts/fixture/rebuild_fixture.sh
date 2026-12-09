#!/bin/bash
# Rebuild fixture repository for xbps-pkgdb analysis
# Run this script in WSL Ubuntu to regenerate the fixture

set -e

REPO_DIR="/home/fixture/repo"
BUILD_DIR="/home/fixture/build"
TARGET_DIR="/mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current"

# Package versions for versioned dependencies
declare -A PKG_VERSIONS=(
    ["base-files"]="3.0.14_1"
    ["base-system"]="1.0_1"
    ["linux"]="6.6.8_1"
    ["linux-firmware"]="20240115_1"
    ["glibc"]="2.38_1"
    ["musl"]="1.2.4_1"
    ["busybox"]="1.36.1_1"
    ["runit"]="2.1.2_1"
    ["runit-void"]="1.0_1"
    ["xbps"]="0.60.7_1"
    ["grub"]="2.12_1"
    ["efibootmgr"]="18_1"
    ["dhcpcd"]="10.0.1_1"
    ["udevd"]="255_1"
    ["kmod"]="31_1"
    ["openssl"]="3.2.0_1"
    ["initramfs"]="1.0_1"
    ["libarchive"]="3.7.2_1"
)

# Convert unversioned deps to versioned (>=)
versioned_deps() {
    local deps="$1"
    local result=""
    IFS=',' read -ra DEPS <<< "$deps"
    for dep in "${DEPS[@]}"; do
        if [ -n "$dep" ]; then
            if [[ "$dep" == *">="* ]] || [[ "$dep" == *"<"* ]] || [[ "$dep" == *"="* ]]; then
                result="$result $dep"
            else
                local ver="${PKG_VERSIONS[$dep]}"
                if [ -n "$ver" ]; then
                    result="$result ${dep}>=${ver}"
                else
                    result="$result $dep"
                fi
            fi
        fi
    done
    echo "$result" | sed 's/^ *//'
}

create_package() {
    local name=$1
    local version=$2
    local revision=$3
    local arch="x86_64"
    local desc=$4
    local depends=$5
    local maintainer="Fixture Builder at rustos.local"
    local license="custom"
    local homepage="https://github.com/rustos/rustos"
    
    local pkgver="${name}-${version}_${revision}"
    local pkgdir="$BUILD_DIR/$name-$version"
    rm -rf "$pkgdir"
    mkdir -p "$pkgdir"/{etc,usr/bin,usr/lib,var/db/xbps/keys,usr/share/doc/$name}
    
    echo "# $name fixture package" > "$pkgdir/usr/share/doc/$name/README"
    
    local vdeps=$(versioned_deps "$depends")
    
    cat > "$pkgdir/props.plist" << PROPEOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>pkgname</key>
    <string>${pkgver}</string>
    <key>version</key>
    <string>${version}_${revision}</string>
    <key>revision</key>
    <string>${revision}</string>
    <key>architecture</key>
    <string>${arch}</string>
    <key>short_desc</key>
    <string>${desc}</string>
    <key>maintainer</key>
    <string>${maintainer}</string>
    <key>license</key>
    <string>${license}</string>
    <key>homepage</key>
    <string>${homepage}</string>
    <key>build_date</key>
    <string>$(date -u +%s)</string>
    <key>build_options</key>
    <array/>
    <key>run_depends</key>
    <array>
PROPEOF

    IFS=',' read -ra DEPS <<< "$depends"
    for dep in "${DEPS[@]}"; do
        if [ -n "$dep" ]; then
            echo "        <string>$dep</string>" >> "$pkgdir/props.plist"
        fi
    done
    
    cat >> "$pkgdir/props.plist" << PROPEOF
    </array>
    <key>provides</key>
    <array>
        <string>${name}-${version}_${revision}</string>
    </array>
    <key>conflicts</key>
    <array/>
    <key>replaces</key>
    <array/>
    <key>preserve</key>
    <array/>
    <key>install_if</key>
    <array/>
    <key>shlib_provides</key>
    <array/>
    <key>shlib_requires</key>
    <array/>
    <key>static_depends</key>
    <array/>
</dict>
</plist>
PROPEOF

    local provides="${name}-${version}_${revision}"
    (cd "$REPO_DIR" && xbps-create -A "$arch" -n "$pkgver" -s "$desc" -D "$vdeps" -P "$provides" -m "$maintainer" -l "$license" -H "$homepage" "$pkgdir")
    echo "Created package: $pkgver (deps: $vdeps)"
}

echo "=== Rebuilding fixture repository ==="

# Clean and create directories
rm -rf "$REPO_DIR"/* "$BUILD_DIR"/*
mkdir -p "$REPO_DIR" "$BUILD_DIR" "$TARGET_DIR"

echo "Creating base packages..."

# 1. base-files - fundamental filesystem hierarchy
create_package "base-files" "3.0.14" "1" "Base filesystem hierarchy and essential files" ""

# 2. base-system - meta-package for base system
create_package "base-system" "1.0" "1" "Base system meta-package" "base-files,glibc,busybox,runit,runit-void,xbps"

# 3. linux - Linux kernel
create_package "linux" "6.6.8" "1" "Linux kernel" "linux-firmware,kmod"

# 4. linux-firmware - Linux firmware files
create_package "linux-firmware" "20240115" "1" "Linux firmware files" ""

# 5. glibc - GNU C Library
create_package "glibc" "2.38" "1" "GNU C Library" "base-files"

# 6. musl - musl C library
create_package "musl" "1.2.4" "1" "musl C library" "base-files"

# 7. busybox - Swiss Army Knife of Embedded Linux
create_package "busybox" "1.36.1" "1" "Swiss Army Knife of Embedded Linux" "glibc"

# 8. runit - UNIX process supervision
create_package "runit" "2.1.2" "1" "UNIX process supervision" "glibc"

# 9. runit-void - Void Linux runit integration
create_package "runit-void" "1.0" "1" "Void Linux runit integration" "runit,base-files"

# 10. xbps - X Binary Package System
create_package "xbps" "0.60.7" "1" "X Binary Package System" "glibc,openssl,libarchive"

# 11. libarchive - Multi-format archive and compression library
create_package "libarchive" "3.7.2" "1" "Multi-format archive and compression library" ""

# 12. grub - GRand Unified Bootloader
create_package "grub" "2.12" "1" "GRand Unified Bootloader" "glibc,efibootmgr"

# 13. efibootmgr - EFI boot manager
create_package "efibootmgr" "18" "1" "EFI boot manager" "glibc"

# 14. dhcpcd - DHCP client daemon
create_package "dhcpcd" "10.0.1" "1" "DHCP client daemon" "glibc"

# 15. udevd - device manager
create_package "udevd" "255" "1" "Device manager" "glibc,kmod"

# 16. kmod - kernel module tools
create_package "kmod" "31" "1" "Kernel module tools" "glibc,openssl"

# 17. openssl - OpenSSL toolkit
create_package "openssl" "3.2.0" "1" "OpenSSL toolkit" "glibc"

# 18. initramfs - initramfs tools
create_package "initramfs" "1.0" "1" "Initramfs tools" "busybox,kmod,linux"

echo ""
echo "All packages created. Running xbps-rindex on uncompressed packages..."
xbps-rindex -a "$REPO_DIR"/*.xbps

echo "Compressing with zstd..."
for f in "$REPO_DIR"/*.xbps; do
    zstd -f "$f"
done

echo ""
echo "Copying to target directory: $TARGET_DIR"
mkdir -p "$TARGET_DIR"
cp "$REPO_DIR"/*.xbps "$REPO_DIR"/*.xbps.zst "$REPO_DIR"/x86_64-repodata "$TARGET_DIR"/

echo ""
echo "=== Fixture repository rebuilt successfully ==="
echo "Location: $TARGET_DIR"
ls -la "$TARGET_DIR"

echo ""
echo "=== Verifying installation ==="
TEST_ROOT="/home/fixture/testroot_verify"
rm -rf "$TEST_ROOT"
mkdir -p "$TEST_ROOT/var/db/xbps/keys"

xbps-install -i -r "$TEST_ROOT" --repository="$TARGET_DIR" -y \
    base-files glibc busybox runit runit-void xbps \
    linux linux-firmware kmod openssl efibootmgr grub \
    dhcpcd udevd musl initramfs base-system libarchive

echo ""
echo "=== Verification successful ==="
xbps-query -r "$TEST_ROOT" -l