#!/bin/bash
# ZFS Native Encryption Setup Script
# Creates encrypted ZFS datasets with proper key management

set -euo pipefail

# Configuration
KEY_DIR="/etc/zfs/keys"
KEY_PERMS=600
PBKDF2_ITERATIONS=350000

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() {
    local level="$1"; shift
    echo -e "[$(date '+%Y-%m-%d %H:%M:%S')] [$level] $*"
}
info() { log "INFO" "$@"; }
warn() { log "WARN" "${YELLOW}$*${NC}"; }
error() { log "ERROR" "${RED}$*${NC}"; }
success() { log "SUCCESS" "${GREEN}$*${NC}"; }

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] <command> [args]

Commands:
    create-key <keyname>           Create a new encryption key
    create-dataset <pool/dataset>  Create encrypted dataset
    load-key <pool/dataset>        Load encryption key for dataset
    unload-key <pool/dataset>      Unload encryption key
    change-key <pool/dataset>      Change encryption key
    rekey <pool/dataset>           Re-encrypt dataset with new key
    list-keys                      List managed keys
    backup-key <keyname> <file>    Backup key to file
    restore-key <keyname> <file>   Restore key from file

Options:
    -k, --key-dir DIR        Key directory (default: $KEY_DIR)
    -i, --iterations N       PBKDF2 iterations (default: $PBKDF2_ITERATIONS)
    -p, --passphrase         Use passphrase instead of random key
    -f, --force              Force operation
    -v, --verbose            Verbose output
    -h, --help               Show help

Examples:
    $0 create-key rpool-root
    $0 create-dataset -k rpool-root rpool/ROOT/encrypted
    $0 load-key rpool/ROOT/encrypted
    $0 change-key rpool/ROOT/encrypted
EOF
}

# Create key directory
init_key_dir() {
    mkdir -p "$KEY_DIR"
    chmod 700 "$KEY_DIR"
}

# Generate random key
generate_key() {
    local keyname="$1"
    local keyfile="$KEY_DIR/$keyname.key"

    if [[ -f "$keyfile" ]] && [[ "$FORCE" != "true" ]]; then
        error "Key already exists: $keyname (use -f to overwrite)"
        return 1
    fi

    info "Generating encryption key: $keyname"
    dd if=/dev/urandom of="$keyfile" bs=32 count=1 2>/dev/null
    chmod "$KEY_PERMS" "$keyfile"
    success "Key created: $keyfile"
}

# Create passphrase-based key
generate_passphrase_key() {
    local keyname="$1"
    local keyfile="$KEY_DIR/$keyname.key"

    if [[ -f "$keyfile" ]] && [[ "$FORCE" != "true" ]]; then
        error "Key already exists: $keyname (use -f to overwrite)"
        return 1
    fi

    info "Creating passphrase-based key: $keyname"
    read -s -p "Enter passphrase: " passphrase
    echo
    read -s -p "Confirm passphrase: " passphrase2
    echo

    if [[ "$passphrase" != "$passphrase2" ]]; then
        error "Passphrases do not match"
        return 1
    fi

    # Use PBKDF2 to derive key
    echo -n "$passphrase" | \
        openssl kdf -kdfopt pass:pass:- -kdfopt iter:$PBKDF2_ITERATIONS \
        -kdfopt keylen:32 PBKDF2 > "$keyfile" 2>/dev/null

    chmod "$KEY_PERMS" "$keyfile"
    success "Passphrase key created: $keyfile"
}

# Create encrypted dataset
create_encrypted_dataset() {
    local dataset="$1"
    local keyname="$2"
    local keyfile="$KEY_DIR/$keyname.key"

    if [[ ! -f "$keyfile" ]]; then
        error "Key not found: $keyname"
        return 1
    fi

    if zfs list -H "$dataset" >/dev/null 2>&1; then
        error "Dataset already exists: $dataset"
        return 1
    fi

    info "Creating encrypted dataset: $dataset"
    info "Using key: $keyname"

    # Create dataset with encryption
    zfs create -o encryption=aes-256-gcm \
        -o keyformat=raw \
        -o keylocation=file://"$keyfile" \
        "$dataset"

    success "Encrypted dataset created: $dataset"
}

# Load key for dataset
load_key() {
    local dataset="$1"
    local keylocation=$(zfs get -H -o value keylocation "$dataset" 2>/dev/null)

    if [[ -z "$keylocation" ]]; then
        error "Dataset not found or not encrypted: $dataset"
        return 1
    fi

    if [[ "$keylocation" != file://* ]]; then
        error "Only file:// keylocation supported: $keylocation"
        return 1
    fi

    local keyfile="${keylocation#file://}"

    if [[ ! -f "$keyfile" ]]; then
        error "Key file not found: $keyfile"
        return 1
    fi

    info "Loading key for: $dataset"
    zfs load-key "$dataset"
    success "Key loaded for: $dataset"
}

# Unload key
unload_key() {
    local dataset="$1"

    info "Unloading key for: $dataset"
    zfs unload-key "$dataset"
    success "Key unloaded for: $dataset"
}

# Change key
change_key() {
    local dataset="$1"
    local new_keyname="$2"
    local new_keyfile="$KEY_DIR/$new_keyname.key"

    if [[ ! -f "$new_keyfile" ]]; then
        error "New key not found: $new_keyname"
        return 1
    fi

    info "Changing key for: $dataset"
    zfs change-key -o keylocation=file://"$new_keyfile" -o keyformat=raw "$dataset"
    success "Key changed for: $dataset"
}

# Rekey (re-encrypt with new key)
rekey() {
    local dataset="$1"
    local new_keyname="$2"
    local new_keyfile="$KEY_DIR/$new_keyname.key"

    if [[ ! -f "$new_keyfile" ]]; then
        error "New key not found: $new_keyname"
        return 1
    fi

    warn "Re-encrypting dataset: $dataset (this may take a while)"
    zfs rekey -o keylocation=file://"$new_keyfile" -o keyformat=raw "$dataset"
    success "Dataset re-encrypted: $dataset"
}

# List keys
list_keys() {
    echo -e "${BLUE}Managed encryption keys:${NC}"
    for keyfile in "$KEY_DIR"/*.key; do
        [[ -f "$keyfile" ]] || continue
        local keyname=$(basename "$keyfile" .key)
        local perms=$(stat -c %a "$keyfile")
        echo -e "  ${GREEN}$keyname${NC} (perms: $perms)"
    done
}

# Backup key
backup_key() {
    local keyname="$1"
    local backup_file="$2"
    local keyfile="$KEY_DIR/$keyname.key"

    if [[ ! -f "$keyfile" ]]; then
        error "Key not found: $keyname"
        return 1
    fi

    info "Backing up key: $keyname -> $backup_file"
    cp "$keyfile" "$backup_file"
    chmod 600 "$backup_file"
    success "Key backed up to: $backup_file"
}

# Restore key
restore_key() {
    local keyname="$1"
    local backup_file="$2"
    local keyfile="$KEY_DIR/$keyname.key"

    if [[ ! -f "$backup_file" ]]; then
        error "Backup file not found: $backup_file"
        return 1
    fi

    if [[ -f "$keyfile" ]] && [[ "$FORCE" != "true" ]]; then
        error "Key already exists: $keyname (use -f to overwrite)"
        return 1
    fi

    info "Restoring key: $backup_file -> $keyname"
    cp "$backup_file" "$keyfile"
    chmod "$KEY_PERMS" "$keyfile"
    success "Key restored: $keyname"
}

# Main
main() {
    local command=""
    local use_passphrase=false
    local force=false
    local verbose=false

    while [[ $# -gt 0 ]]; do
        case $1 in
            -k|--key-dir) KEY_DIR="$2"; shift 2 ;;
            -i|--iterations) PBKDF2_ITERATIONS="$2"; shift 2 ;;
            -p|--passphrase) use_passphrase=true; shift ;;
            -f|--force) force=true; shift ;;
            -v|--verbose) verbose=true; shift ;;
            -h|--help) usage; exit 0 ;;
            create-key|create-dataset|load-key|unload-key|change-key|rekey|list-keys|backup-key|restore-key)
                command="$1"; shift; break ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    FORCE="$force"
    VERBOSE="$verbose"

    init_key_dir

    case "$command" in
        create-key)
            [[ $# -eq 1 ]] || { error "Usage: $0 create-key <keyname>"; exit 1; }
            if [[ "$use_passphrase" == "true" ]]; then
                generate_passphrase_key "$1"
            else
                generate_key "$1"
            fi
            ;;
        create-dataset)
            [[ $# -eq 2 ]] || { error "Usage: $0 create-dataset <keyname> <pool/dataset>"; exit 1; }
            create_encrypted_dataset "$2" "$1"
            ;;
        load-key)
            [[ $# -eq 1 ]] || { error "Usage: $0 load-key <pool/dataset>"; exit 1; }
            load_key "$1"
            ;;
        unload-key)
            [[ $# -eq 1 ]] || { error "Usage: $0 unload-key <pool/dataset>"; exit 1; }
            unload_key "$1"
            ;;
        change-key)
            [[ $# -eq 2 ]] || { error "Usage: $0 change-key <pool/dataset> <new_keyname>"; exit 1; }
            change_key "$1" "$2"
            ;;
        rekey)
            [[ $# -eq 2 ]] || { error "Usage: $0 rekey <pool/dataset> <new_keyname>"; exit 1; }
            rekey "$1" "$2"
            ;;
        list-keys)
            list_keys
            ;;
        backup-key)
            [[ $# -eq 2 ]] || { error "Usage: $0 backup-key <keyname> <file>"; exit 1; }
            backup_key "$1" "$2"
            ;;
        restore-key)
            [[ $# -eq 2 ]] || { error "Usage: $0 restore-key <keyname> <file>"; exit 1; }
            restore_key "$1" "$2"
            ;;
        *)
            error "Unknown command: $command"
            usage
            exit 1
            ;;
    esac
}

main "$@"