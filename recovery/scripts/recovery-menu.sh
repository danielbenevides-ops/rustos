#!/bin/bash
# RustOS Recovery Main Menu
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
MAGENTA='\033[0;35m'
BOLD='\033[1m'
NC='\033[0m'

# Check if running in terminal
if [[ ! -t 0 ]] || [[ ! -t 1 ]]; then
    exec >/dev/tty 2>/dev/tty || exec >/dev/console 2>/dev/console || true
fi

show_banner() {
    clear
    cat <<EOF
${CYAN}╔══════════════════════════════════════════════════════════════════════════════╗
║${BOLD}                    RustOS Recovery Live ISO v$VERSION                         ${CYAN}║
║${BOLD}                     Comprehensive System Recovery Toolkit                    ${CYAN}║
${CYAN}╠══════════════════════════════════════════════════════════════════════════════╣
║                                                                            ║
║  ${GREEN}1)${NC}  Boot Repair          - GRUB, systemd-boot, UEFI bootloader repair    ${CYAN}║
║  ${GREEN}2)${NC}  Partition Recovery   - testdisk/photorec partition & file recovery    ${CYAN}║
║  ${GREEN}3)${NC}  Filesystem Repair    - ext4, btrfs, zfs, xfs, f2fs repair             ${CYAN}║
║  ${GREEN}4)${NC}  Password Reset       - Chroot + passwd for any user                   ${CYAN}║
║  ${GREEN}5)${NC}  Package DB Recovery  - xbps-pkgdb check/repair/rebuild                ${CYAN}║
║  ${GREEN}6)${NC}  Config Backup/Restore- etckeeper + timeshift integration              ${CYAN}║
║  ${GREEN}7)${NC}  Disaster Recovery    - Bare metal restore, disk imaging/cloning       ${CYAN}║
║  ${GREEN}8)${NC}  Network Boot Setup   - PXE, iPXE, netboot.xyz configuration           ${CYAN}║
║  ${GREEN}9)${NC}  Automated Recovery   - Ansible playbooks + shell scripts              ${CYAN}║
║  ${GREEN}10)${NC} Hardware Info        - Show system hardware details                   ${CYAN}║
║  ${GREEN}11)${NC} Disk Tools           - fdisk, parted, lsblk, smartctl                 ${CYAN}║
║  ${GREEN}12)${NC} Network Tools        - ip, ss, ping, nmap, tcpdump                    ${CYAN}║
║  ${GREEN}13)${NC} Shell                - Drop to root shell                             ${CYAN}║
║  ${GREEN}14)${NC} Reboot               - Reboot system                                  ${CYAN}║
║  ${GREEN}15)${NC} Poweroff             - Power off system                               ${CYAN}║
║                                                                            ║
${CYAN}╠══════════════════════════════════════════════════════════════════════════════╣
║  ${YELLOW}Quick Commands:${NC}                                                              ${CYAN}║
║  boot-repair, partition-recovery, fs-repair, password-reset,                ${CYAN}║
║  pkgdb-recovery, config-backup, disaster-recovery, netboot-setup,           ${CYAN}║
║  auto-recovery, recovery-menu                                               ${CYAN}║
${CYAN}╚══════════════════════════════════════════════════════════════════════════════╝${NC}
EOF
}

show_hardware() {
    clear
    echo -e "${BOLD}=== System Information ===${NC}"
    echo "Hostname: $(hostname)"
    echo "Kernel: $(uname -r)"
    echo "Architecture: $(uname -m)"
    echo "Uptime: $(uptime -p)"
    echo ""
    echo -e "${BOLD}=== CPU ===${NC}"
    lscpu | grep -E "Model name|CPU\(s\)|Thread|Core|Socket|MHz|Cache"
    echo ""
    echo -e "${BOLD}=== Memory ===${NC}"
    free -h
    echo ""
    echo -e "${BOLD}=== Disks ===${NC}"
    lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL,SERIAL
    echo ""
    echo -e "${BOLD}=== Network ===${NC}"
    ip -brief addr show
    echo ""
    echo -e "${BOLD}=== PCI Devices ===${NC}"
    lspci | head -20
    echo ""
    read -p "Press Enter to continue..."
}

show_disk_tools() {
    while true; do
        clear
        echo -e "${BOLD}=== Disk Tools ===${NC}"
        echo ""
        echo "1) fdisk -l                    (List partitions)"
        echo "2) parted -l                   (List partitions - GPT)"
        echo "3) lsblk -f                    (List filesystems)"
        echo "4) smartctl -a /dev/sda        (SMART data)"
        echo "5) fdisk /dev/sda              (Interactive partitioning)"
        echo "6) parted /dev/sda             (Interactive GPT partitioning)"
        echo "7) cfdisk /dev/sda             (Curses partitioning)"
        echo "8) nvme list                   (NVMe devices)"
        echo "9) blkid                       (Block device attributes)"
        echo "10) hdparm -I /dev/sda         (Drive identification)"
        echo "11) Back to main menu"
        echo ""
        read -p "Select [1-11]: " choice

        case $choice in
            1) fdisk -l ;;
            2) parted -l ;;
            3) lsblk -f ;;
            4) smartctl -a /dev/sda ;;
            5) fdisk /dev/sda ;;
            6) parted /dev/sda ;;
            7) cfdisk /dev/sda ;;
            8) nvme list ;;
            9) blkid ;;
            10) hdparm -I /dev/sda ;;
            11) return ;;
            *) echo "Invalid option" ;;
        esac
        read -p "Press Enter to continue..."
    done
}

show_network_tools() {
    while true; do
        clear
        echo -e "${BOLD}=== Network Tools ===${NC}"
        echo ""
        echo "1) ip addr show                (Show interfaces)"
        echo "2) ip route show               (Show routes)"
        echo "3) ss -tuln                    (Listening sockets)"
        echo "4) ping 8.8.8.8                (Test connectivity)"
        echo "5) nmap -sn 192.168.1.0/24     (Network scan)"
        echo "6) tcpdump -i any -n           (Packet capture)"
        echo "7) nmcli device show           (NetworkManager)"
        echo "8) iw dev                      (Wireless interfaces)"
        echo "9) ethtool eth0                (Ethernet settings)"
        echo "10) Back to main menu"
        echo ""
        read -p "Select [1-10]: " choice

        case $choice in
            1) ip addr show ;;
            2) ip route show ;;
            3) ss -tuln ;;
            4) ping -c 4 8.8.8.8 ;;
            5) nmap -sn 192.168.1.0/24 ;;
            6) timeout 10 tcpdump -i any -n ;;
            7) nmcli device show ;;
            8) iw dev ;;
            9) ethtool eth0 ;;
            10) return ;;
            *) echo "Invalid option" ;;
        esac
        read -p "Press Enter to continue..."
    done
}

run_tool() {
    local tool="$1"
    shift
    clear
    echo -e "${BOLD}Running: $tool $*${NC}"
    echo ""
    $tool "$@"
    echo ""
    read -p "Press Enter to continue..."
}

main() {
    while true; do
        show_banner
        read -p "Select option [1-15]: " choice

        case $choice in
            1) run_tool boot-repair ;;
            2) run_tool partition-recovery ;;
            3) run_tool fs-repair ;;
            4) run_tool password-reset ;;
            5) run_tool pkgdb-recovery ;;
            6) run_tool config-backup ;;
            7) run_tool disaster-recovery ;;
            8) run_tool netboot-setup ;;
            9) run_tool auto-recovery ;;
            10) show_hardware ;;
            11) show_disk_tools ;;
            12) show_network_tools ;;
            13)
                clear
                echo -e "${YELLOW}Dropping to root shell. Type 'exit' or 'recovery-menu' to return.${NC}"
                bash
                ;;
            14)
                read -p "Reboot system? (y/N): " -n 1 -r
                echo
                [[ $REPLY =~ ^[Yy]$ ]] && reboot
                ;;
            15)
                read -p "Power off system? (y/N): " -n 1 -r
                echo
                [[ $REPLY =~ ^[Yy]$ ]] && poweroff
                ;;
            *)
                echo "Invalid option"
                sleep 1
                ;;
        esac
    done
}

# Handle command line arguments
if [[ $# -gt 0 ]]; then
    case $1 in
        --version) echo "recovery-menu v$VERSION"; exit 0 ;;
        --help)
            cat <<EOF
RustOS Recovery Menu v$VERSION
Interactive menu for system recovery tools

Usage: recovery-menu [OPTIONS]

Options:
  --version    Show version
  --help       Show this help

The menu auto-starts on tty1. Run manually with: recovery-menu
EOF
            exit 0
            ;;
        *) exec "$@" ;;
    esac
fi

main