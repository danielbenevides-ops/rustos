#!/bin/bash
# Network Boot Setup Tool - PXE, iPXE, netboot.xyz
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() { echo -e "${GREEN}[NETBOOT-SETUP]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Network Boot Setup Tool v$VERSION
Configures PXE, iPXE, and netboot.xyz for network booting

Usage: netboot-setup [COMMAND] [OPTIONS]

Commands:
  pxe-install             Install and configure PXE server (dnsmasq + tftp)
  ipxe-build              Build custom iPXE binaries with embedded script
  netboot-xyz             Download and setup netboot.xyz
  create-menu             Create custom PXE boot menu
  serve ISO               Serve ISO over HTTP for netboot
  client-config MAC IP    Generate client-specific PXE config

Options:
  -i, --interface IFACE   Network interface (default: auto-detect)
  -d, --dir DIR           TFTP/HTTP root directory (default: /srv/netboot)
  -g, --gateway IP        Gateway IP address
  -n, --nameserver IP     DNS server IP
  -p, --port PORT         HTTP server port (default: 8000)
  -h, --help              Show this help
  --version               Show version

Examples:
  netboot-setup pxe-install                    # Full PXE server setup
  netboot-setup ipxe-build                     # Build custom iPXE
  netboot-setup netboot-xyz                    # Install netboot.xyz
  netboot-setup serve /path/to/rustos-recovery.iso
  netboot-setup client-config aa:bb:cc:dd:ee:ff 192.168.1.100

Requirements:
  - dnsmasq (for DHCP/TFTP)
  - tftp-hpa (TFTP server)
  - syslinux (PXELINUX)
  - nginx or python3 (HTTP server)
  - git, build-essential (for iPXE build)

Network Boot Flow:
  1. Client boots -> DHCP request
  2. dnsmasq responds with IP + boot filename (pxelinux.0)
  3. Client downloads pxelinux.0 via TFTP
  4. PXELINUX loads menu from pxelinux.cfg/default
  5. User selects option -> kernel/initrd loaded via TFTP/HTTP
  6. For HTTP boot: kernel cmdline includes root=live:http://server/iso

EOF
}

check_root() {
    if [[ $EUID -ne 0 ]]; then
        error "This tool must be run as root"
        exit 1
    fi
}

INTERFACE=""
NETBOOT_DIR="/srv/netboot"
GATEWAY=""
NAMESERVER=""
HTTP_PORT="8000"

parse_global_opts() {
    while [[ $# -gt 0 ]]; do
        case $1 in
            -i|--interface) INTERFACE="$2"; shift 2 ;;
            -d|--dir) NETBOOT_DIR="$2"; shift 2 ;;
            -g|--gateway) GATEWAY="$2"; shift 2 ;;
            -n|--nameserver) NAMESERVER="$2"; shift 2 ;;
            -p|--port) HTTP_PORT="$2"; shift 2 ;;
            *) break ;;
        esac
    done
}

auto_detect_interface() {
    if [[ -z "$INTERFACE" ]]; then
        INTERFACE=$(ip route | grep default | awk '{print $5}' | head -1)
        [[ -z "$INTERFACE" ]] && INTERFACE=$(ip link show | grep -E '^[0-9]+: (en|eth)' | head -1 | awk -F': ' '{print $2}' | awk '{print $1}')
    fi
    info "Using interface: $INTERFACE"
}

auto_detect_gateway() {
    if [[ -z "$GATEWAY" ]]; then
        GATEWAY=$(ip route | grep default | awk '{print $3}' | head -1)
    fi
    info "Gateway: $GATEWAY"
}

auto_detect_nameserver() {
    if [[ -z "$NAMESERVER" ]]; then
        NAMESERVER=$(grep nameserver /etc/resolv.conf | head -1 | awk '{print $2}')
    fi
    info "Nameserver: $NAMESERVER"
}

setup_directories() {
    log "Setting up directory structure..."
    mkdir -p "$NETBOOT_DIR"/{tftp,http,pxelinux.cfg,ipxe,memtest86+,netboot.xyz}
}

install_packages() {
    log "Checking required packages..."

    local pkgs=("dnsmasq" "tftp-hpa" "syslinux" "curl" "wget")
    local missing=()

    for pkg in "${pkgs[@]}"; do
        if ! dpkg -l | grep -q "^ii  $pkg " 2>/dev/null && ! rpm -q "$pkg" >/dev/null 2>&1; then
            missing+=("$pkg")
        fi
    done

    if [[ ${#missing[@]} -gt 0 ]]; then
        warn "Missing packages: ${missing[*]}"
        warn "Install them with your package manager"
        return 1
    fi

    log "All required packages installed"
}

cmd_pxe_install() {
    check_root
    parse_global_opts "$@"
    auto_detect_interface
    auto_detect_gateway
    auto_detect_nameserver

    setup_directories
    install_packages || true

    log "Configuring PXE server..."

    # Copy PXELINUX files
    log "Copying PXELINUX files..."
    cp /usr/lib/syslinux/pxelinux.0 "$NETBOOT_DIR/tftp/" 2>/dev/null || \
    cp /usr/share/syslinux/pxelinux.0 "$NETBOOT_DIR/tftp/" 2>/dev/null || \
    warn "pxelinux.0 not found"

    cp /usr/lib/syslinux/menu.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || \
    cp /usr/share/syslinux/menu.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || true

    cp /usr/lib/syslinux/libutil.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || \
    cp /usr/share/syslinux/libutil.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || true

    cp /usr/lib/syslinux/libcom32.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || \
    cp /usr/share/syslinux/libcom32.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || true

    cp /usr/lib/syslinux/vesamenu.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || \
    cp /usr/share/syslinux/vesamenu.c32 "$NETBOOT_DIR/tftp/" 2>/dev/null || true

    # Copy UEFI bootloaders
    log "Copying UEFI bootloaders..."
    cp /usr/lib/grub/x86_64-efi-signed/grubnetx64.efi.signed "$NETBOOT_DIR/tftp/bootx64.efi" 2>/dev/null || \
    cp /usr/lib/grub/x86_64-efi/grubx64.efi "$NETBOOT_DIR/tftp/bootx64.efi" 2>/dev/null || \
    cp /usr/lib/shim/shimx64.efi "$NETBOOT_DIR/tftp/bootx64.efi" 2>/dev/null || \
    warn "UEFI bootloader not found"

    # Configure dnsmasq
    log "Configuring dnsmasq..."
    cat > /etc/dnsmasq.d/pxe.conf <<EOF
# PXE Boot Configuration
interface=$INTERFACE
port=0
dhcp-range=192.168.1.100,192.168.1.200,12h
dhcp-boot=pxelinux.0
enable-tftp
tftp-root=$NETBOOT_DIR/tftp
pxe-service=x86PC,"Boot from network",pxelinux
pxe-service=BC_EFI,"Boot from network (UEFI)",bootx64.efi
pxe-service=XSCALE_EFI,"Boot from network (UEFI)",bootx64.efi
dhcp-option=3,$GATEWAY
dhcp-option=6,$NAMESERVER
EOF

    # Create default PXE menu
    cmd_create_menu

    # Restart dnsmasq
    systemctl restart dnsmasq
    systemctl enable dnsmasq

    log "PXE server configured successfully"
    info "TFTP root: $NETBOOT_DIR/tftp"
    info "HTTP root: $NETBOOT_DIR/http"
    info "Interface: $INTERFACE"
    info "DHCP range: 192.168.1.100-200"
}

cmd_create_menu() {
    log "Creating PXE boot menu..."

    cat > "$NETBOOT_DIR/tftp/pxelinux.cfg/default" <<EOF
DEFAULT menu.c32
PROMPT 0
TIMEOUT 300
ONTIMEOUT local

MENU TITLE RustOS Network Boot Menu
MENU BACKGROUND splash.png

LABEL local
    MENU LABEL Boot from local disk
    MENU DEFAULT
    LOCALBOOT 0

LABEL rustos-recovery
    MENU LABEL RustOS Recovery Live ISO
    KERNEL rustos-recovery/vmlinuz
    INITRD rustos-recovery/initramfs.img
    APPEND root=live:http://\${next-server}:$HTTP_PORT/rustos-recovery.iso rd.live.image quiet

LABEL rustos-recovery-toram
    MENU LABEL RustOS Recovery Live (Toram)
    KERNEL rustos-recovery/vmlinuz
    INITRD rustos-recovery/initramfs.img
    APPEND root=live:http://\${next-server}:$HTTP_PORT/rustos-recovery.iso rd.live.image toram quiet

LABEL rustos-recovery-debug
    MENU LABEL RustOS Recovery Live (Debug)
    KERNEL rustos-recovery/vmlinuz
    INITRD rustos-recovery/initramfs.img
    APPEND root=live:http://\${next-server}:$HTTP_PORT/rustos-recovery.iso rd.live.image debug loglevel=7

MENU SEPARATOR

LABEL memtest
    MENU LABEL Memtest86+
    KERNEL memtest86+/memtest.bin

LABEL hdt
    MENU LABEL Hardware Detection Tool (HDT)
    KERNEL hdt.c32

MENU SEPARATOR

LABEL netboot-xyz
    MENU LABEL netboot.xyz (Network Installer)
    KERNEL netboot.xyz.kpxe

MENU SEPARATOR

LABEL ipxe-shell
    MENU LABEL iPXE Shell
    KERNEL ipxe/shell.kpxe

LABEL ipxe-menu
    MENU LABEL iPXE Menu
    KERNEL ipxe/menu.kpxe
EOF

    # Create splash.png if not exists
    if [[ ! -f "$NETBOOT_DIR/tftp/splash.png" ]]; then
        # Create a simple splash using ImageMagick or just skip
        convert -size 640x480 xc:black -fill white -gravity center -pointsize 24 \
            -annotate +0+0 "RustOS Network Boot" "$NETBOOT_DIR/tftp/splash.png" 2>/dev/null || true
    fi

    log "PXE menu created"
}

cmd_ipxe_build() {
    check_root

    log "Building custom iPXE binaries..."

    local build_dir="/tmp/ipxe-build-$(date +%s)"
    mkdir -p "$build_dir"
    cd "$build_dir"

    # Clone iPXE if needed
    if [[ ! -d "ipxe" ]]; then
        git clone https://github.com/ipxe/ipxe.git
    fi

    cd ipxe/src

    # Create embed script
    cat > embed.ipxe <<'IPXE_EOF'
#!ipxe

set base-url http://${next-server}:8000
set iso rustos-recovery.iso

:start
menu RustOS iPXE Boot Menu
item --gap -- ------------------------- Operating Systems -------------------------
item rustos        RustOS Recovery Live
item rustos-toram  RustOS Recovery Live (Toram)
item --gap -- ------------------------- Tools -------------------------
item memtest       Memtest86+
item hdt           Hardware Detection Tool
item shell         iPXE Shell
item --gap -- ------------------------- Advanced -------------------------
item netbootxyz    netboot.xyz
item local         Boot from local disk
choose --default local --timeout 30000 target && goto \${target}

:rustos
kernel \${base-url}/rustos-recovery/vmlinuz root=live:\${base-url}/\${iso} rd.live.image quiet loglevel=3 || goto failed
initrd \${base-url}/rustos-recovery/initramfs.img || goto failed
boot || goto failed

:rustos-toram
kernel \${base-url}/rustos-recovery/vmlinuz root=live:\${base-url}/\${iso} rd.live.image toram quiet loglevel=3 || goto failed
initrd \${base-url}/rustos-recovery/initramfs.img || goto failed
boot || goto failed

:memtest
kernel \${base-url}/memtest86+/memtest.bin || goto failed
boot || goto failed

:hdt
kernel \${base-url}/hdt.c32 || goto failed
boot || goto failed

:shell
shell || goto failed

:netbootxyz
chain \${base-url}/netboot.xyz.kpxe || goto failed

:local
exit || goto failed

:failed
echo Boot failed, dropping to shell
shell
IPXE_EOF

    log "Building iPXE binaries..."
    make bin/undionly.kpxe EMBED=embed.ipxe
    make bin-x86_64-efi/ipxe.efi EMBED=embed.ipxe
    make bin-x86_64-efi/snponly.efi EMBED=embed.ipxe

    # Copy to netboot directory
    mkdir -p "$NETBOOT_DIR/tftp/ipxe"
    cp bin/undionly.kpxe "$NETBOOT_DIR/tftp/ipxe/"
    cp bin-x86_64-efi/ipxe.efi "$NETBOOT_DIR/tftp/ipxe/"
    cp bin-x86_64-efi/snponly.efi "$NETBOOT_DIR/tftp/ipxe/"

    # Create menu and shell variants
    cat > "$NETBOOT_DIR/tftp/ipxe/menu.ipxe" <<'IPXE_MENU'
#!ipxe
chain tftp://${next-server}/ipxe/undionly.kpxe
IPXE_MENU

    cat > "$NETBOOT_DIR/tftp/ipxe/shell.ipxe" <<'IPXE_SHELL'
#!ipxe
shell
IPXE_SHELL

    make bin/menu.kpxe EMBED=menu.ipxe
    make bin/shell.kpxe EMBED=shell.ipxe

    cp bin/menu.kpxe "$NETBOOT_DIR/tftp/ipxe/"
    cp bin/shell.kpxe "$NETBOOT_DIR/tftp/ipxe/"

    log "iPXE binaries built and installed to $NETBOOT_DIR/tftp/ipxe/"
}

cmd_netboot_xyz() {
    log "Setting up netboot.xyz..."

    mkdir -p "$NETBOOT_DIR/tftp/netboot.xyz"
    cd "$NETBOOT_DIR/tftp/netboot.xyz"

    # Download latest netboot.xyz
    wget -q https://boot.netboot.xyz/ipxe/netboot.xyz.kpxe -O netboot.xyz.kpxe
    wget -q https://boot.netboot.xyz/ipxe/netboot.xyz.efi -O netboot.xyz.efi

    # Also copy to tftp root for PXELINUX
    cp netboot.xyz.kpxe "$NETBOOT_DIR/tftp/"

    log "netboot.xyz installed"
}

cmd_serve() {
    local iso="${1:-}"
    [[ -z "$iso" ]] && { error "ISO path required"; usage; exit 1; }

    if [[ ! -f "$iso" ]]; then
        error "ISO not found: $iso"
        exit 1
    fi

    local iso_name=$(basename "$iso")
    log "Serving $iso over HTTP on port $HTTP_PORT..."

    ln -sf "$iso" "$NETBOOT_DIR/http/$iso_name"

    # Also extract kernel/initrd for direct boot
    local tmp_mount=$(mktemp -d)
    mount -o loop,ro "$iso" "$tmp_mount"

    if [[ -f "$tmp_mount/live/vmlinuz" ]]; then
        mkdir -p "$NETBOOT_DIR/tftp/rustos-recovery"
        cp "$tmp_mount/live/vmlinuz" "$NETBOOT_DIR/tftp/rustos-recovery/"
        cp "$tmp_mount/live/initramfs.img" "$NETBOOT_DIR/tftp/rustos-recovery/" 2>/dev/null || \
        cp "$tmp_mount/live/initrd.img" "$NETBOOT_DIR/tftp/rustos-recovery/" 2>/dev/null || true
        log "Kernel and initrd extracted for direct TFTP boot"
    fi

    umount "$tmp_mount"
    rmdir "$tmp_mount"

    cd "$NETBOOT_DIR/http"
    info "HTTP server running at http://$GATEWAY:$HTTP_PORT"
    info "ISO available at: http://$GATEWAY:$HTTP_PORT/$iso_name"
    python3 -m http.server "$HTTP_PORT"
}

cmd_client_config() {
    local mac="${1:-}"
    local ip="${2:-}"
    [[ -z "$mac" || -z "$ip" ]] && { error "MAC and IP required"; usage; exit 1; }

    auto_detect_gateway

    local mac_formatted=$(echo "$mac" | tr ':' '-')
    local config_file="$NETBOOT_DIR/tftp/pxelinux.cfg/01-$mac_formatted"

    log "Creating client config for $mac ($ip)"

    cat > "$config_file" <<EOF
DEFAULT rustos-recovery
TIMEOUT 0

LABEL rustos-recovery
    KERNEL rustos-recovery/vmlinuz
    INITRD rustos-recovery/initramfs.img
    APPEND ip=$ip::${GATEWAY}:255.255.255.0::eth0:off root=live:http://$GATEWAY:$HTTP_PORT/rustos-recovery.iso rd.live.image quiet
EOF

    log "Client config created: $config_file"
}

# Main
main() {
    CMD="${1:-}"
    shift || true

    case "$CMD" in
        pxe-install) cmd_pxe_install "$@" ;;
        create-menu) cmd_create_menu ;;
        ipxe-build) cmd_ipxe_build ;;
        netboot-xyz) cmd_netboot_xyz ;;
        serve) cmd_serve "$1" ;;
        client-config) cmd_client_config "$1" "$2" ;;
        *)
            usage
            exit 1
            ;;
    esac
}

main "$@"