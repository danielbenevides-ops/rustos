#!/bin/bash
# Automated Recovery Script Runner - Ansible + Shell
# Part of RustOS Recovery Toolkit

set -euo pipefail

VERSION="1.0.0"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

log() { echo -e "${GREEN}[AUTO-RECOVERY]${NC} $*"; }
info() { echo -e "${BLUE}[INFO]${NC} $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; }

usage() {
    cat <<EOF
Automated Recovery Script Runner v$VERSION
Runs Ansible playbooks and shell scripts for automated recovery

Usage: auto-recovery [COMMAND] [OPTIONS]

Commands:
  run PLAYBOOK            Run Ansible playbook
  shell SCRIPT            Run shell script
  list                    List available playbooks/scripts
  create NAME             Create new playbook template
  inventory               Generate dynamic inventory
  test                    Test playbook syntax
  vault-create            Create encrypted vault file
  vault-edit FILE         Edit encrypted vault file
  vault-view FILE         View encrypted vault file

Options:
  -i, --inventory FILE    Inventory file (default: auto-generated)
  -e, --extra-vars VARS   Extra variables (key=value,key=value)
  -t, --tags TAGS         Run only tagged tasks
  -s, --skip-tags TAGS    Skip tagged tasks
  -v, --verbose           Verbose output (-v, -vv, -vvv)
  -c, --check             Dry run (check mode)
  -d, --diff              Show diffs
  -h, --help              Show this help
  --version               Show version

Examples:
  auto-recovery run full-recovery.yml
  auto-recovery run full-recovery.yml -e "target_disk=/dev/sda"
  auto-recovery run full-recovery.yml -t "bootloader,password"
  auto-recovery shell disk-check.sh
  auto-recovery create my-recovery
  auto-recovery inventory
  auto-recovery test full-recovery.yml
  auto-recovery vault-create secrets.yml

Directories:
  Playbooks: /etc/recovery/ansible/
  Scripts:   /etc/recovery/scripts/
  Inventory: /etc/recovery/ansible/inventory.yml

EOF
}

ANSIBLE_DIR="/etc/recovery/ansible"
SCRIPTS_DIR="/etc/recovery/scripts"

INVENTORY=""
EXTRA_VARS=""
TAGS=""
SKIP_TAGS=""
VERBOSE=0
CHECK=false
DIFF=false

parse_global_opts() {
    while [[ $# -gt 0 ]]; do
        case $1 in
            -i|--inventory) INVENTORY="$2"; shift 2 ;;
            -e|--extra-vars) EXTRA_VARS="$2"; shift 2 ;;
            -t|--tags) TAGS="$2"; shift 2 ;;
            -s|--skip-tags) SKIP_TAGS="$2"; shift 2 ;;
            -v|--verbose) VERBOSE=$((VERBOSE + 1)); shift ;;
            -c|--check) CHECK=true; shift ;;
            -d|--diff) DIFF=true; shift ;;
            *) break ;;
        esac
    done
}

setup_directories() {
    mkdir -p "$ANSIBLE_DIR" "$SCRIPTS_DIR"
}

cmd_run() {
    local playbook="${1:-}"
    [[ -z "$playbook" ]] && { error "Playbook required"; usage; exit 1; }

    setup_directories

    local playbook_path="$ANSIBLE_DIR/$playbook"
    [[ ! -f "$playbook_path" ]] && { error "Playbook not found: $playbook_path"; exit 1; }

    local cmd="ansible-playbook"

    [[ -n "$INVENTORY" ]] && cmd="$cmd -i $INVENTORY" || cmd="$cmd -i $ANSIBLE_DIR/inventory.yml"
    [[ -n "$EXTRA_VARS" ]] && cmd="$cmd -e \"$EXTRA_VARS\""
    [[ -n "$TAGS" ]] && cmd="$cmd --tags $TAGS"
    [[ -n "$SKIP_TAGS" ]] && cmd="$cmd --skip-tags $SKIP_TAGS"
    [[ $VERBOSE -gt 0 ]] && cmd="$cmd -$(printf 'v%.0s' $(seq 1 $VERBOSE))"
    [[ "$CHECK" == "true" ]] && cmd="$cmd --check"
    [[ "$DIFF" == "true" ]] && cmd="$cmd --diff"

    cmd="$cmd $playbook_path"

    log "Running Ansible playbook: $playbook"
    info "Command: $cmd"

    eval $cmd
}

cmd_shell() {
    local script="${1:-}"
    [[ -z "$script" ]] && { error "Script required"; usage; exit 1; }

    setup_directories

    local script_path="$SCRIPTS_DIR/$script"
    [[ ! -f "$script_path" ]] && { error "Script not found: $script_path"; exit 1; }

    log "Running shell script: $script"
    bash "$script_path"
}

cmd_list() {
    setup_directories

    echo "=== Ansible Playbooks ==="
    if [[ -d "$ANSIBLE_DIR" ]]; then
        find "$ANSIBLE_DIR" -maxdepth 1 -name "*.yml" -o -name "*.yaml" | sort | while read f; do
            echo "  $(basename "$f")"
        done
        [[ $(find "$ANSIBLE_DIR" -maxdepth 1 -name "*.yml" -o -name "*.yaml" | wc -l) -eq 0 ]] && echo "  (none)"
    else
        echo "  (directory not found)"
    fi

    echo ""
    echo "=== Shell Scripts ==="
    if [[ -d "$SCRIPTS_DIR" ]]; then
        find "$SCRIPTS_DIR" -maxdepth 1 -name "*.sh" | sort | while read f; do
            echo "  $(basename "$f")"
        done
        [[ $(find "$SCRIPTS_DIR" -maxdepth 1 -name "*.sh" | wc -l) -eq 0 ]] && echo "  (none)"
    else
        echo "  (directory not found)"
    fi
}

cmd_create() {
    local name="${1:-}"
    [[ -z "$name" ]] && { error "Name required"; usage; exit 1; }

    setup_directories

    local playbook_path="$ANSIBLE_DIR/$name.yml"

    if [[ -f "$playbook_path" ]]; then
        error "Playbook already exists: $playbook_path"
        exit 1
    fi

    log "Creating playbook template: $playbook_path"

    cat > "$playbook_path" <<EOF
---
- name: $name Recovery Playbook
  hosts: recovery_targets
  become: yes
  vars:
    recovery_target: "/mnt/target"
    backup_dir: "/mnt/backup"
    # Vault variables (create with: auto-recovery vault-create secrets.yml)
    # new_root_password: "{{ vault_recovery_root_password }}"
    # ssh_public_key: "{{ vault_recovery_ssh_key }}"

  pre_tasks:
    - name: Check target connectivity
      ping:

    - name: Gather target facts
      setup:

  tasks:
    # === MOUNT TARGET SYSTEM ===
    - name: Mount target root partition
      mount:
        path: "{{ recovery_target }}"
        src: "{{ target_root_partition }}"
        fstype: auto
        state: mounted
      when: target_root_partition is defined

    - name: Mount target EFI partition
      mount:
        path: "{{ recovery_target }}/boot/efi"
        src: "{{ target_efi_partition }}"
        fstype: vfat
        state: mounted
      when: target_efi_partition is defined

    - name: Bind mount system directories
      mount:
        path: "{{ recovery_target }}/{{ item }}"
        src: "/{{ item }}"
        fstype: none
        opts: bind
        state: mounted
      loop:
        - proc
        - sys
        - dev
        - dev/pts
        - run
      when: target_root_partition is defined

    # === RECOVERY TASKS ===
    - name: Repair bootloader (GRUB)
      command: boot-repair --disk {{ target_disk }} --mode auto
      register: boot_repair
      changed_when: boot_repair.rc == 0
      when: target_disk is defined
      tags: [bootloader]

    - name: Check and repair root filesystem
      command: fs-repair --type auto {{ target_root_partition }}
      register: fs_repair
      changed_when: fs_repair.rc == 0
      when: target_root_partition is defined
      tags: [filesystem]

    - name: Reset root password
      command: password-reset --device {{ target_root_partition }} --user root --password "{{ vault_recovery_root_password }}"
      register: pwd_reset
      changed_when: pwd_reset.rc == 0
      when: target_root_partition is defined and vault_recovery_root_password is defined
      tags: [password]

    - name: Verify package database
      command: pkgdb-recovery check
      delegate_to: localhost
      become: no
      tags: [packages]

    - name: Backup /etc configuration
      command: config-backup backup {{ backup_dir }}/config-{{ ansible_date_time.iso8601 }}
      delegate_to: localhost
      become: no
      tags: [config]

    # === REPORTING ===
    - name: Create recovery report
      copy:
        dest: "{{ backup_dir }}/recovery-report-{{ ansible_date_time.iso8601 }}.txt"
        content: |
          Recovery completed at {{ ansible_date_time.iso8601 }}
          Host: {{ inventory_hostname }}
          Playbook: $name
          Target disk: {{ target_disk | default('not specified') }}
          Boot repair: {{ boot_repair.stdout | default('skipped') }}
          Filesystem repair: {{ fs_repair.stdout | default('skipped') }}
          Password reset: {{ pwd_reset.stdout | default('skipped') }}
      delegate_to: localhost
      become: no

    # === CLEANUP ===
    - name: Unmount target system
      mount:
        path: "{{ recovery_target }}/{{ item }}"
        state: unmounted
      loop:
        - run
        - dev/pts
        - dev
        - sys
        - proc
        - boot/efi
      ignore_errors: yes
      when: target_root_partition is defined

    - name: Unmount root partition
      mount:
        path: "{{ recovery_target }}"
        state: unmounted
      ignore_errors: yes
      when: target_root_partition is defined

  post_tasks:
    - name: Display completion message
      debug:
        msg: "Recovery playbook completed successfully"
EOF

    log "Playbook template created"
    info "Edit $playbook_path to customize"
    info "Run with: auto-recovery run $name.yml"
}

cmd_inventory() {
    setup_directories

    local inventory_path="$ANSIBLE_DIR/inventory.yml"

    log "Generating inventory: $inventory_path"

    cat > "$inventory_path" <<EOF
all:
  hosts:
    localhost:
      ansible_connection: local
      ansible_user: root
  children:
    recovery_targets:
      hosts:
        target1:
          ansible_host: 192.168.1.100
          ansible_user: root
          ansible_port: 22
          # Target disk configuration
          target_disk: /dev/sda
          target_root_partition: /dev/sda2
          target_efi_partition: /dev/sda1
          # Recovery options
          recovery_root_password: "changeme"
          recovery_ssh_key: "ssh-rsa AAAAB3NzaC1yc2E..."

    # Add more targets as needed
    # target2:
    #   ansible_host: 192.168.1.101
    #   ansible_user: root
    #   target_disk: /dev/nvme0n1
    #   target_root_partition: /dev/nvme0n1p2
    #   target_efi_partition: /dev/nvme0n1p1
EOF

    log "Inventory template created"
    info "Edit $inventory_path with your target details"
}

cmd_test() {
    local playbook="${1:-}"
    [[ -z "$playbook" ]] && { error "Playbook required"; usage; exit 1; }

    local playbook_path="$ANSIBLE_DIR/$playbook"
    [[ ! -f "$playbook_path" ]] && { error "Playbook not found: $playbook_path"; exit 1; }

    log "Testing playbook syntax..."
    ansible-playbook --syntax-check "$playbook_path"

    log "Running ansible-lint..."
    ansible-lint "$playbook_path" 2>/dev/null || warn "ansible-lint not installed or failed"

    log "Playbook syntax OK"
}

cmd_vault_create() {
    local file="${1:-secrets.yml}"
    local vault_path="$ANSIBLE_DIR/$file"

    log "Creating encrypted vault: $vault_path"

    cat > /tmp/vault_template.yml <<EOF
# Recovery vault secrets
# Edit with: auto-recovery vault-edit $file
# View with: auto-recovery vault-view $file

vault_recovery_root_password: "changeme123"
vault_recovery_ssh_key: "ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABAQ..."
vault_recovery_api_token: ""
vault_recovery_encryption_key: ""
EOF

    ansible-vault create "$vault_path" < /tmp/vault_template.yml
    rm /tmp/vault_template.yml

    log "Vault created: $vault_path"
    info "Use --extra-vars \"@$vault_path\" when running playbooks"
}

cmd_vault_edit() {
    local file="${1:-}"
    [[ -z "$file" ]] && { error "Vault file required"; usage; exit 1; }

    local vault_path="$ANSIBLE_DIR/$file"
    [[ ! -f "$vault_path" ]] && { error "Vault file not found: $vault_path"; exit 1; }

    ansible-vault edit "$vault_path"
}

cmd_vault_view() {
    local file="${1:-}"
    [[ -z "$file" ]] && { error "Vault file required"; usage; exit 1; }

    local vault_path="$ANSIBLE_DIR/$file"
    [[ ! -f "$vault_path" ]] && { error "Vault file not found: $vault_path"; exit 1; }

    ansible-vault view "$vault_path"
}

# Main
main() {
    CMD="${1:-}"
    shift || true

    parse_global_opts "$@"

    case "$CMD" in
        run) cmd_run "$1" ;;
        shell) cmd_shell "$1" ;;
        list) cmd_list ;;
        create) cmd_create "$1" ;;
        inventory) cmd_inventory ;;
        test) cmd_test "$1" ;;
        vault-create) cmd_vault_create "$1" ;;
        vault-edit) cmd_vault_edit "$1" ;;
        vault-view) cmd_vault_view "$1" ;;
        *)
            usage
            exit 1
            ;;
    esac
}

main "$@"