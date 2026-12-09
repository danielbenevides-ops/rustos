#!/bin/bash
set -e

REPO_DIR="/home/fixture/repo"
BUILD_DIR="/home/fixture/build"
mkdir -p "$REPO_DIR"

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

echo "Creating base packages..."

create_package "base-files" "3.0.14" "1" "Base filesystem hierarchy and essential files" ""
create_package "base-system" "1.0" "1" "Base system meta-package" "base-files,glibc,busybox,runit,runit-void,xbps"
create_package "linux" "6.6.8" "1" "Linux kernel" "linux-firmware,kmod"
create_package "linux-firmware" "20240115" "1" "Linux firmware files" ""
create_package "glibc" "2.38" "1" "GNU C Library" "base-files"
create_package "musl" "1.2.4" "1" "musl C library" "base-files"
create_package "busybox" "1.36.1" "1" "Swiss Army Knife of Embedded Linux" "glibc"
create_package "runit" "2.1.2" "1" "UNIX process supervision" "glibc"
create_package "runit-void" "1.0" "1" "Void Linux runit integration" "runit,base-files"
create_package "xbps" "0.60.7" "1" "X Binary Package System" "glibc,openssl,libarchive"
create_package "libarchive" "3.7.2" "1" "Multi-format archive and compression library" ""
create_package "grub" "2.12" "1" "GRand Unified Bootloader" "glibc,efibootmgr"
create_package "efibootmgr" "18" "1" "EFI boot manager" "glibc"
create_package "dhcpcd" "10.0.1" "1" "DHCP client daemon" "glibc"
create_package "udevd" "255" "1" "Device manager" "glibc,kmod"
create_package "kmod" "31" "1" "Kernel module tools" "glibc,openssl"
create_package "openssl" "3.2.0" "1" "OpenSSL toolkit" "glibc"
create_package "initramfs" "1.0" "1" "Initramfs tools" "busybox,kmod,linux"

echo "All packages created. Running xbps-rindex on uncompressed packages..."
xbps-rindex -a "$REPO_DIR"/*.xbps

echo "Compressing with zstd..."
for f in "$REPO_DIR"/*.xbps; do
    zstd -f "$f"
done

echo "Fixture repository created at $REPO_DIR"
ls -la "$REPO_DIR"