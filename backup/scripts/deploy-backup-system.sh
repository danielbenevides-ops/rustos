#!/bin/bash
# Deploy Backup System
# Installs all backup services, configs, and runit timers

set -euo pipefail

BACKUP_ROOT="H:/rustos/backup"
DEST_ROOT="/etc/backup"
SCRIPTS_DEST="/usr/local/bin"
RUNIT_SERVICES_DEST="/etc/sv"
RUNIT_TIMERS_DEST="/etc/runit-timers"
LOG_DIR="/var/log/backup"
LOCK_DIR="/var/lock/backup"

echo "=== Deploying rustos Backup System ==="

# Create directories
mkdir -p "${DEST_ROOT}"
mkdir -p "${SCRIPTS_DEST}"
mkdir -p "${RUNIT_SERVICES_DEST}"
mkdir -p "${RUNIT_TIMERS_DEST}"
mkdir -p "${LOG_DIR}"
mkdir -p "${LOCK_DIR}"
mkdir -p "/mnt/backup"

# Copy configuration files
echo "Copying configuration files..."
cp "${BACKUP_ROOT}/config/backup.conf" "${DEST_ROOT}/"
cp "${BACKUP_ROOT}/config/excludes.txt" "${DEST_ROOT}/"
cp "${BACKUP_ROOT}/config/rsync-excludes.txt" "${DEST_ROOT}/"
cp "${BACKUP_ROOT}/config/kopia-config.json" "${DEST_ROOT}/kopia/config.json"
cp "${BACKUP_ROOT}/config/rclone.conf.template" "${DEST_ROOT}/rclone.conf.template"
cp "${BACKUP_ROOT}/config/sanoid.conf.template" "${DEST_ROOT}/sanoid.conf.template"

# Create password files (user must fill in)
for PASS_FILE in restic.password borg.passphrase kopia.password duplicity.gpg-passphrase; do
    if [[ ! -f "${DEST_ROOT}/${PASS_FILE}" ]]; then
        echo "CHANGE_ME_$(openssl rand -hex 32)" > "${DEST_ROOT}/${PASS_FILE}"
        chmod 600 "${DEST_ROOT}/${PASS_FILE}"
        echo "Created ${DEST_ROOT}/${PASS_FILE} - PLEASE UPDATE WITH REAL PASSWORD!"
    fi
done

# Copy scripts
echo "Copying backup scripts..."
for SCRIPT in "${BACKUP_ROOT}/scripts/"*.sh; do
    cp "${SCRIPT}" "${SCRIPTS_DEST}/"
    chmod +x "${SCRIPTS_DEST}/$(basename "${SCRIPT}")"
done

# Deploy runit services
echo "Deploying runit services..."
for SERVICE_DIR in "${BACKUP_ROOT}/runit-services/"*/; do
    SERVICE_NAME=$(basename "${SERVICE_DIR}")
    cp -r "${SERVICE_DIR}" "${RUNIT_SERVICES_DEST}/${SERVICE_NAME}"
    chmod +x "${RUNIT_SERVICES_DEST}/${SERVICE_NAME}/run"
    
    # Create log/run for runit logging
    mkdir -p "${RUNIT_SERVICES_DEST}/${SERVICE_NAME}/log"
    cat > "${RUNIT_SERVICES_DEST}/${SERVICE_NAME}/log/run" <<EOF
#!/bin/bash
exec svlogd -tt /var/log/${SERVICE_NAME}
EOF
    chmod +x "${RUNIT_SERVICES_DEST}/${SERVICE_NAME}/log/run"
done

# Deploy runit timers
echo "Deploying runit timers..."
for TIMER_FILE in "${BACKUP_ROOT}/runit-timers/"*.timer; do
    cp "${TIMER_FILE}" "${RUNIT_TIMERS_DEST}/"
done

# Create runit-timer main service
cat > "${RUNIT_SERVICES_DEST}/runit-timer/run" <<'EOF'
#!/bin/bash
# runit-timer daemon
exec 2>&1
exec /usr/bin/runit-timer -c /etc/runit-timers
EOF
chmod +x "${RUNIT_SERVICES_DEST}/runit-timer/run"

mkdir -p "${RUNIT_SERVICES_DEST}/runit-timer/log"
cat > "${RUNIT_SERVICES_DEST}/runit-timer/log/run" <<'EOF'
#!/bin/bash
exec svlogd -tt /var/log/runit-timer
EOF
chmod +x "${RUNIT_SERVICES_DEST}/runit-timer/log/run"

# Create systemd service files as alternative
echo "Creating systemd service files..."
mkdir -p /etc/systemd/system

for SERVICE in restic-backup borg-backup kopia-backup duplicity-backup rsync-backup rclone-backup zfs-snapshot vm-backup db-backup disaster-recovery; do
    cat > "/etc/systemd/system/${SERVICE}.service" <<EOF
[Unit]
Description=${SERVICE}
After=network.target mnt-backup.mount
Requires=mnt-backup.mount

[Service]
Type=oneshot
ExecStart=/usr/local/bin/${SERVICE}.sh
EnvironmentFile=/etc/backup/backup.conf
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=multi-user.target
EOF

    cat > "/etc/systemd/system/${SERVICE}.timer" <<EOF
[Unit]
Description=Run ${SERVICE} periodically

[Timer]
OnCalendar=daily
Persistent=true
RandomizedDelaySec=30m

[Install]
WantedBy=timers.target
EOF
done

# Create mount unit for backup storage
cat > "/etc/systemd/system/mnt-backup.mount" <<'EOF'
[Unit]
Description=Backup Storage Mount
Before=backup.target

[Mount]
What=/dev/disk/by-label/BACKUP
Where=/mnt/backup
Type=auto
Options=defaults,noatime

[Install]
WantedBy=multi-user.target
EOF

# Create backup.target
cat > "/etc/systemd/system/backup.target" <<'EOF'
[Unit]
Description=Backup Target
Wants=restic-backup.timer borg-backup.timer kopia-backup.timer duplicity-backup.timer rsync-backup.timer rclone-backup.timer zfs-snapshot.timer vm-backup.timer db-backup.timer disaster-recovery.timer
EOF

# Enable and start timers (systemd)
echo "Enabling systemd timers..."
systemctl daemon-reload
for SERVICE in restic-backup borg-backup kopia-backup duplicity-backup rsync-backup rclone-backup zfs-snapshot vm-backup db-backup disaster-recovery; do
    systemctl enable "${SERVICE}.timer" 2>/dev/null || true
done

# Create backup management script
cat > "${SCRIPTS_DEST}/backup-manage.sh" <<'MANAGE_EOF'
#!/bin/bash
# Backup Management CLI

set -euo pipefail

source /etc/backup/backup.conf

usage() {
    cat <<EOF
Usage: backup-manage <command> [args]

Commands:
    status              Show status of all backups
    run <service>       Run a specific backup now
    list <service>      List backups/snapshots for a service
    restore <service>   Restore from backup
    verify <service>    Verify backup integrity
    logs <service>      Show recent logs
    cleanup             Clean up old backups per policy
    test-restore        Test restore to temporary location

Services: restic, borg, kopia, duplicity, rsync, rclone, zfs, vm, db
EOF
}

case "${1:-}" in
    status)
        echo "=== Backup System Status ==="
        echo "Restic:  $(restic -r "${RESTIC_REPO}" --password-file "${RESTIC_PASSWORD_FILE}" snapshots 2>/dev/null | tail -3 || echo 'Not initialized')"
        echo "Borg:    $(borg list "${BORG_REPO}" 2>/dev/null | tail -3 || echo 'Not initialized')"
        echo "Kopia:   $(kopia snapshot list --config-file="${KOPIA_CONFIG}" 2>/dev/null | tail -3 || echo 'Not initialized')"
        echo "Rsync:   $(ls -1dt "${RSYNC_DEST}"/backup-* 2>/dev/null | head -1 || echo 'No backups')"
        echo "Rclone:  $(rclone lsd "${RCLONE_CRYPT_REMOTE}:rustos-backup" 2>/dev/null | head -3 || echo 'Not configured')"
        echo "ZFS:     $(zfs list -t snapshot -H -o name -S creation | head -3 || echo 'No snapshots')"
        echo "VM:      $(ls "${VM_BACKUP_DIR}" 2>/dev/null | head -3 || echo 'No VM backups')"
        echo "DB:      $(ls "${DB_BACKUP_DIR}"/*.zst 2>/dev/null | wc -l) backup files"
        ;;
    run)
        SERVICE="${2:-}"
        if [[ -z "${SERVICE}" ]]; then
            echo "Specify service to run"
            exit 1
        fi
        "/usr/local/bin/${SERVICE}-backup.sh"
        ;;
    list)
        SERVICE="${2:-}"
        case "${SERVICE}" in
            restic) restic -r "${RESTIC_REPO}" --password-file "${RESTIC_PASSWORD_FILE}" snapshots ;;
            borg) borg list "${BORG_REPO}" ;;
            kopia) kopia snapshot list --config-file="${KOPIA_CONFIG}" ;;
            rsync) ls -1dt "${RSYNC_DEST}"/backup-* ;;
            rclone) rclone lsd "${RCLONE_CRYPT_REMOTE}:rustos-backup" ;;
            zfs) zfs list -t snapshot -H -o name,creation,used ;;
            vm) ls -la "${VM_BACKUP_DIR}" ;;
            db) ls -la "${DB_BACKUP_DIR}"/*.zst ;;
            *) echo "Unknown service: ${SERVICE}" ;;
        esac
        ;;
    restore)
        SERVICE="${2:-}"
        shift 2
        "/usr/local/bin/${SERVICE}-restore.sh" "$@"
        ;;
    verify)
        SERVICE="${2:-}"
        case "${SERVICE}" in
            restic) restic -r "${RESTIC_REPO}" --password-file "${RESTIC_PASSWORD_FILE}" check --read-data-subset=10% ;;
            borg) borg check --verify-data --last 10 "${BORG_REPO}" ;;
            kopia) kopia repository verify --config-file="${KOPIA_CONFIG}" --verify-files-percent=10 ;;
            duplicity) duplicity verify "${DUPLICITY_TARGET}" ${BACKUP_SOURCES} ;;
            zfs) zfs scrub "${ZFS_POOL}" ;;
            *) echo "Unknown service: ${SERVICE}" ;;
        esac
        ;;
    logs)
        SERVICE="${2:-}"
        if [[ -z "${SERVICE}" ]]; then
            ls -la /var/log/backup/
        else
            tail -100 "/var/log/backup/${SERVICE}-$(date +%Y%m%d)*.log" 2>/dev/null || echo "No logs found"
        fi
        ;;
    cleanup)
        echo "Running cleanup for all services..."
        restic -r "${RESTIC_REPO}" --password-file "${RESTIC_PASSWORD_FILE}" forget --keep-hourly 24 --keep-daily 30 --keep-weekly 12 --keep-monthly 12 --keep-yearly 5 --prune
        borg prune --keep-hourly 24 --keep-daily 30 --keep-weekly 12 --keep-monthly 12 --keep-yearly 5 "${BORG_REPO}"
        kopia maintenance run --config-file="${KOPIA_CONFIG}" --full=true
        duplicity remove-older-than 6M --force "${DUPLICITY_TARGET}"
        find "${RSYNC_DEST}" -maxdepth 1 -name 'backup-*' -type d | sort | head -n -30 | xargs -r rm -rf
        find "${DB_BACKUP_DIR}" -name "*.zst" -mtime +30 -delete
        echo "Cleanup completed."
        ;;
    test-restore)
        TEST_DIR="/tmp/backup-test-restore-$(date +%s)"
        echo "Testing restore to ${TEST_DIR}..."
        mkdir -p "${TEST_DIR}"
        restic -r "${RESTIC_REPO}" --password-file "${RESTIC_PASSWORD_FILE}" restore latest --target "${TEST_DIR}" --include /etc/hostname
        if [[ -f "${TEST_DIR}/etc/hostname" ]]; then
            echo "Test restore SUCCESSFUL"
            cat "${TEST_DIR}/etc/hostname"
        else
            echo "Test restore FAILED"
        fi
        rm -rf "${TEST_DIR}"
        ;;
    *)
        usage
        exit 1
        ;;
esac
MANAGE_EOF

chmod +x "${SCRIPTS_DEST}/backup-manage.sh"

# Create backup status script for monitoring
cat > "${SCRIPTS_DEST}/backup-status.sh" <<'STATUS_EOF'
#!/bin/bash
# Backup Status for Monitoring (Prometheus/NRPE/etc)

source /etc/backup/backup.conf

OUTPUT_FORMAT="${1:-text}"

check_service() {
    local name=$1
    local check_cmd=$2
    local warn_hours=${3:-25}
    local crit_hours=${4:-49}
    
    if eval "${check_cmd}" >/dev/null 2>&1; then
        LAST_BACKUP=$(eval "${check_cmd}" 2>/dev/null | head -1)
        LAST_EPOCH=$(date -d "${LAST_BACKUP}" +%s 2>/dev/null || echo 0)
        NOW_EPOCH=$(date +%s)
        AGE_HOURS=$(( (NOW_EPOCH - LAST_EPOCH) / 3600 ))
        
        if [[ ${AGE_HOURS} -gt ${crit_hours} ]]; then
            STATUS=2
            MSG="CRITICAL: ${name} last backup ${AGE_HOURS}h ago"
        elif [[ ${AGE_HOURS} -gt ${warn_hours} ]]; then
            STATUS=1
            MSG="WARNING: ${name} last backup ${AGE_HOURS}h ago"
        else
            STATUS=0
            MSG="OK: ${name} last backup ${AGE_HOURS}h ago"
        fi
    else
        STATUS=2
        MSG="CRITICAL: ${name} no backups found"
    fi
    
    if [[ "${OUTPUT_FORMAT}" == "prometheus" ]]; then
        echo "backup_${name}_status ${STATUS}"
        echo "backup_${name}_age_hours ${AGE_HOURS:-0}"
    else
        echo "${MSG}"
    fi
    
    return ${STATUS}
}

OVERALL=0

check_service "restic" "restic -r ${RESTIC_REPO} --password-file ${RESTIC_PASSWORD_FILE} snapshots --json | jq -r '.[-1].time'" 25 49 || OVERALL=$?
check_service "borg" "borg list ${BORG_REPO} --json | jq -r '.archives[-1].timestamp'" 25 49 || OVERALL=$?
check_service "kopia" "kopia snapshot list --json --config-file=${KOPIA_CONFIG} | jq -r '.[-1].startTime'" 25 49 || OVERALL=$?
check_service "rsync" "ls -1dt ${RSYNC_DEST}/backup-* 2>/dev/null | head -1 | xargs -I{} basename {} | sed 's/backup-//'" 25 49 || OVERALL=$?
check_service "rclone" "rclone lsl ${RCLONE_CRYPT_REMOTE}:rustos-backup --json 2>/dev/null | jq -r '.[-1].ModTime'" 25 49 || OVERALL=$?
check_service "zfs" "zfs list -t snapshot -H -o creation -S creation | head -1" 25 49 || OVERALL=$?
check_service "vm" "ls -1t ${VM_BACKUP_DIR}/*/*.qcow2* 2>/dev/null | head -1 | xargs stat -c %y" 169 337 || OVERALL=$?
check_service "db" "ls -1t ${DB_BACKUP_DIR}/*.zst 2>/dev/null | head -1 | xargs stat -c %y" 25 49 || OVERALL=$?

if [[ "${OUTPUT_FORMAT}" == "prometheus" ]]; then
    echo "backup_overall_status ${OVERALL}"
fi

exit ${OVERALL}
STATUS_EOF

chmod +x "${SCRIPTS_DEST}/backup-status.sh"

echo ""
echo "=== Deployment Complete ==="
echo ""
echo "Next steps:"
echo "1. Edit /etc/backup/backup.conf - configure paths and settings"
echo "2. Edit /etc/backup/*.password files - set real encryption passwords"
echo "3. Edit /etc/rclone/rclone.conf - configure cloud storage (copy from template)"
echo "4. Configure ZFS datasets: zfs create backup/root backup/home backup/var-lib backup/opt"
echo "5. For ZFS send/receive: set ZFS_BACKUP_POOL in backup.conf"
echo "6. Start services:"
echo "   - runit: ln -s /etc/sv/* /etc/runit/runsvdir/default/ && sv up *"
echo "   - systemd: systemctl start backup.target"
echo "7. Test backups: backup-manage run restic"
echo "8. Verify: backup-manage status"
echo ""
echo "Management commands:"
echo "  backup-manage status          # Show all backup status"
echo "  backup-manage run restic      # Run restic backup now"
echo "  backup-manage list restic     # List restic snapshots"
echo "  backup-manage restore restic latest /mnt/restore"
echo "  backup-manage verify restic   # Verify restic repo"
echo "  backup-manage test-restore    # Test restore"
echo ""
echo "Monitoring:"
echo "  backup-status.sh prometheus   # Prometheus metrics"
echo "  backup-status.sh              # Human readable"
MANAGE_EOF