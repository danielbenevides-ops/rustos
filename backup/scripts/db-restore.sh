#!/bin/bash
# Database Restore Script

set -euo pipefail

source /etc/backup/backup.conf

DB_TYPE="${1:-postgresql}"
DB_NAME="${2}"
BACKUP_FILE="${3}"

if [[ -z "${DB_NAME}" ]] || [[ -z "${BACKUP_FILE}" ]]; then
    echo "Usage: $0 <postgresql|mysql|sqlite> <db_name> <backup_file>"
    exit 1
fi

# Decompress if needed
if [[ "${BACKUP_FILE}" == *.zst ]]; then
    TEMP_FILE=$(mktemp)
    zstd -d "${BACKUP_FILE}" -o "${TEMP_FILE}"
    BACKUP_FILE="${TEMP_FILE}"
    CLEANUP_TEMP=true
else
    CLEANUP_TEMP=false
fi

case "${DB_TYPE}" in
    postgresql)
        echo "Restoring PostgreSQL database: ${DB_NAME}"
        # Terminate connections
        psql -U postgres -c "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '${DB_NAME}' AND pid <> pg_backend_pid();"
        # Drop and recreate
        psql -U postgres -c "DROP DATABASE IF EXISTS ${DB_NAME};"
        psql -U postgres -c "CREATE DATABASE ${DB_NAME};"
        # Restore
        pg_restore -U postgres -d "${DB_NAME}" "${BACKUP_FILE}"
        ;;
    mysql)
        echo "Restoring MySQL database: ${DB_NAME}"
        mysql -u root -e "DROP DATABASE IF EXISTS \`${DB_NAME}\`; CREATE DATABASE \`${DB_NAME}\`;"
        mysql -u root "${DB_NAME}" < "${BACKUP_FILE}"
        ;;
    sqlite)
        echo "Restoring SQLite database: ${DB_NAME}"
        sqlite3 "${DB_NAME}" ".restore '${BACKUP_FILE}'"
        ;;
    *)
        echo "Unknown database type: ${DB_TYPE}"
        exit 1
        ;;
esac

if [[ "${CLEANUP_TEMP}" == true ]]; then
    rm -f "${TEMP_FILE}"
fi

echo "Restore completed."