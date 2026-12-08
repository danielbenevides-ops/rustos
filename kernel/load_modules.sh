#!/bin/bash
#
# RustOS Kernel Module Loader
# Loads all Rust kernel modules with proper dependencies
#

set -euo pipefail

MODULE_DIR="${MODULE_DIR:-/h/rustos/kernel/output/lib/modules/$(uname -r)/extra/rustos}"
MODULES=("hello_rust" "rust_chardev" "advanced_rust" "network_rust" "filesystem_rust" "graphics_rust" "audio_rust" "initramfs_rust")

log_info() {
    echo -e "\033[0;34m[INFO]\033[0m $1"
}

log_success() {
    echo -e "\033[0;32m[SUCCESS]\033[0m $1"
}

log_error() {
    echo -e "\033[0;31m[ERROR]\033[0m $1"
}

check_root() {
    if [ "$EUID" -ne 0 ]; then
        log_error "This script must be run as root"
        exit 1
    fi
}

load_module() {
    local module=$1
    local path="$MODULE_DIR/$module.ko"

    if [ ! -f "$path" ]; then
        log_error "Module not found: $path"
        return 1
    fi

    log_info "Loading $module..."
    if insmod "$path"; then
        log_success "Loaded $module"
        return 0
    else
        log_error "Failed to load $module"
        return 1
    fi
}

unload_module() {
    local module=$1

    log_info "Unloading $module..."
    if rmmod "$module"; then
        log_success "Unloaded $module"
        return 0
    else
        log_error "Failed to unload $module"
        return 1
    fi
}

status_modules() {
    log_info "Module status:"
    for module in "${MODULES[@]}"; do
        if lsmod | grep -q "^$module "; then
            echo -e "  \033[0;32m●\033[0m $module (loaded)"
        else
            echo -e "  \033[0;31m○\033[0m $module (not loaded)"
        fi
    done
}

load_all() {
    check_root
    log_info "Loading all Rust modules from $MODULE_DIR"

    local failed=0
    for module in "${MODULES[@]}"; do
        load_module "$module" || failed=1
    done

    if [ $failed -eq 0 ]; then
        log_success "All modules loaded successfully"
    else
        log_error "Some modules failed to load"
        exit 1
    fi
}

unload_all() {
    check_root
    log_info "Unloading all Rust modules"

    # Unload in reverse order
    for ((i=${#MODULES[@]}-1; i>=0; i--)); do
        unload_module "${MODULES[i]}" || true
    done

    log_success "All modules unloaded"
}

reload_all() {
    unload_all
    sleep 1
    load_all
}

show_logs() {
    log_info "Recent kernel messages for Rust modules:"
    dmesg -T | grep -i -E "(rust|RUST|hello_rust|rust_chardev|advanced_rust|network_rust|filesystem_rust|graphics_rust|audio_rust|initramfs_rust)" | tail -30
}

usage() {
    cat << EOF
Usage: $0 [command]

Commands:
  load      Load all modules (default)
  unload    Unload all modules
  reload    Reload all modules
  status    Show module status
  logs      Show kernel logs for Rust modules
  help      Show this help

Environment:
  MODULE_DIR    Module directory (default: /h/rustos/kernel/output/lib/modules/\$(uname -r)/extra/rustos)
EOF
}

main() {
    case "${1:-load}" in
        load)
            load_all
            ;;
        unload)
            unload_all
            ;;
        reload)
            reload_all
            ;;
        status)
            status_modules
            ;;
        logs)
            show_logs
            ;;
        help|--help|-h)
            usage
            ;;
        *)
            log_error "Unknown command: $1"
            usage
            exit 1
            ;;
    esac
}

main "$@"