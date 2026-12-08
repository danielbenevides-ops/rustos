#!/bin/bash
# Database Backup Script
# pg_dump, mysqldump, sqlite

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/db-backup-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== Database Backup Started: $(date) ==="

mkdir -p "${DB_BACKUP_DIR}"

TIMESTAMP=$(date +%Y%m%d-%H%M%S)

# PostgreSQL backup
if command -v pg_dump >/dev/null 2>&1; then
    echo "Backing up PostgreSQL databases..."
    
    # Get list of databases
    PG_DATABASES=$(psql -U postgres -t -c "SELECT datname FROM pg_database WHERE datistemplate = false;" 2>/dev/null | tr -d ' ' | grep -v "^$" || true)
    
    for DB in ${PG_DATABASES}; do
        if [[ -n "${DB}" ]]; then
            BACKUP_FILE="${DB_BACKUP_DIR}/postgresql-${DB}-${TIMESTAMP}.dump"
            echo "Dumping PostgreSQL database: ${DB}"
            pg_dump ${PG_DUMP_OPTS} -U postgres -d "${DB}" -f "${BACKUP_FILE}"
            
            # Compress
            zstd -T0 -19 "${BACKUP_FILE}" -o "${BACKUP_FILE}.zst"
            rm "${BACKUP_FILE}"
        fi
    done
    
    # Global objects
    pg_dumpall ${PG_DUMP_OPTS} -U postgres -g -f "${DB_BACKUP_DIR}/postgresql-globals-${TIMESTAMP}.sql"
    zstd -T0 -19 "${DB_BACKUP_DIR}/postgresql-globals-${TIMESTAMP}.sql" -o "${DB_BACKUP_DIR}/postgresql-globals-${TIMESTAMP}.sql.zst"
    rm "${DB_BACKUP_DIR}/postgresql-globals-${TIMESTAMP}.sql"
fi

# MySQL/MariaDB backup
if command -v mysqldump >/dev/null 2>&1; then
    echo "Backing up MySQL/MariaDB databases..."
    
    MYSQL_DATABASES=$(mysql -u root -e "SHOW DATABASES;" 2>/dev/null | tail -n +2 | grep -v -E "^(information_schema|performance_schema|mysql|sys)$" || true)
    
    for DB in ${MYSQL_DATABASES}; do
        if [[ -n "${DB}" ]]; then
            BACKUP_FILE="${DB_BACKUP_DIR}/mysql-${DB}-${TIMESTAMP}.sql"
            echo "Dumping MySQL database: ${DB}"
            mysqldump ${MYSQL_DUMP_OPTS} -u root "${DB}" > "${BACKUP_FILE}"
            
            # Compress
            zstd -T0 -19 "${BACKUP_FILE}" -o "${BACKUP_FILE}.zst"
            rm "${BACKUP_FILE}"
        fi
    done
fi

# SQLite backup
echo "Backing up SQLite databases..."
find / -name "*.db" -o -name "*.sqlite" -o -name "*.sqlite3" 2>/dev/null | \
    grep -v -E "(/proc|/sys|/dev|/run|/tmp|/var/cache|/mnt/backup)" | \
    while read -r SQLITE_FILE; do
        if [[ -f "${SQLITE_FILE}" ]]; then
            REL_PATH="${SQLITE_FILE#/}"
            REL_PATH="${REL_PATH//\//_}"
            BACKUP_FILE="${DB_BACKUP_DIR}/sqlite-${REL_PATH}-${TIMESTAMP}.bak"
            echo "Backing up SQLite: ${SQLITE_FILE}"
            sqlite3 "${SQLITE_FILE}" ".backup '${BACKUP_FILE}'"
            zstd -T0 -19 "${BACKUP_FILE}" -o "${BACKUP_FILE}.zst"
            rm "${BACKUP_FILE}"
        fi
    done

# Cleanup old backups
echo "Cleaning up old database backups (older than ${DB_KEEP_DAYS} days)..."
find "${DB_BACKUP_DIR}" -type f -name "*.zst" -mtime +${DB_KEEP_DAYS} -delete

echo "=== Database Backup Completed: $(date) ==="