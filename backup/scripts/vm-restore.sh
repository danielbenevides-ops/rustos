#!/bin/bash
# VM Restore Script

set -euo pipefail

source /etc/backup/backup.conf

VM_NAME="${1}"
BACKUP_DATE="${2:-latest}"
TARGET_DIR="${3:-/var/lib/libvirt/images}"

if [[ -z "${VM_NAME}" ]]; then
    echo "Usage: $0 <vm_name> [backup_date] [target_dir]"
    exit 1
fi

VM_BACKUP_PATH="${VM_BACKUP_DIR}/${VM_NAME}"

if [[ ! -d "${VM_BACKUP_PATH}" ]]; then
    echo "Error: No backups found for VM ${VM_NAME}"
    exit 1
fi

if [[ "${BACKUP_DATE}" == "latest" ]]; then
    # Find latest backup
    BACKUP_FILE=$(ls -1t "${VM_BACKUP_PATH}"/*.qcow2* 2>/dev/null | head -1)
else
    BACKUP_FILE=$(ls "${VM_BACKUP_PATH}"/*"${BACKUP_DATE}"* 2>/dev/null | head -1)
fi

if [[ -z "${BACKUP_FILE}" ]]; then
    echo "Error: No backup found for date ${BACKUP_DATE}"
    exit 1
fi

echo "Restoring VM ${VM_NAME} from ${BACKUP_FILE}..."

# Decompress if needed
if [[ "${BACKUP_FILE}" == *.zst ]]; then
    echo "Decompressing..."
    zstd -d "${BACKUP_FILE}" -o "${TARGET_DIR}/${VM_NAME}.qcow2"
    RESTORED_DISK="${TARGET_DIR}/${VM_NAME}.qcow2"
else
    cp "${BACKUP_FILE}" "${TARGET_DIR}/${VM_NAME}.qcow2"
    RESTORED_DISK="${TARGET_DIR}/${VM_NAME}.qcow2"
fi

# Restore VM definition
XML_FILE="${VM_BACKUP_PATH}/${VM_NAME}.xml"
if [[ -f "${XML_FILE}" ]]; then
    echo "Restoring VM definition..."
    # Update disk path in XML
    sed -i "s|<source file='.*'/>|<source file='${RESTORED_DISK}'/>|" "${XML_FILE}"
    virsh define "${XML_FILE}"
    echo "VM ${VM_NAME} defined. Start with: virsh start ${VM_NAME}"
else
    echo "Warning: VM definition XML not found. You'll need to create the VM manually."
fi

echo "Restore completed."