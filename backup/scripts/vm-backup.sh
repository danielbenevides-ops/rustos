#!/bin/bash
# VM Backup Script
# libvirt, virt-backup support

set -euo pipefail

source /etc/backup/backup.conf

LOG_FILE="${LOG_DIR}/vm-backup-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "${LOG_FILE}") 2>&1

echo "=== VM Backup Started: $(date) ==="

mkdir -p "${VM_BACKUP_DIR}"

# Get list of VMs
if [[ -f "${VM_LIST}" ]]; then
    VM_XMLS=("${VM_LIST}")
else
    # Auto-discover running VMs
    VM_XMLS=($(virsh list --all --name | grep -v "^$"))
fi

for VM in "${VM_XMLS[@]}"; do
    if [[ -z "${VM}" ]]; then
        continue
    fi
    
    # Get VM name from XML if it's a path
    if [[ "${VM}" == *.xml ]]; then
        VM_NAME=$(basename "${VM}" .xml)
    else
        VM_NAME="${VM}"
    fi
    
    echo "Backing up VM: ${VM_NAME}"
    
    VM_BACKUP_PATH="${VM_BACKUP_DIR}/${VM_NAME}"
    mkdir -p "${VM_BACKUP_PATH}"
    
    # Get disk paths
    DISKS=$(virsh domblklist "${VM_NAME}" --details | grep disk | awk '{print $3}')
    
    case "${VM_BACKUP_MODE}" in
        snapshot)
            # Create external snapshot
            for DISK in ${DISKS}; do
                SNAPSHOT_NAME="${VM_NAME}-backup-$(date +%Y%m%d-%H%M%S)"
                echo "Creating snapshot for disk ${DISK}..."
                
                # Create snapshot XML
                cat > "/tmp/${SNAPSHOT_NAME}.xml" <<EOF
<domainsnapshot>
  <name>${SNAPSHOT_NAME}</name>
  <disks>
    <disk name='$(basename "${DISK}")' snapshot='external'/>
  </disks>
</domainsnapshot>
EOF
                
                virsh snapshot-create-as "${VM_NAME}" "${SNAPSHOT_NAME}" \
                    --diskspec "$(basename "${DISK}"),file=${VM_BACKUP_PATH}/${SNAPSHOT_NAME}.qcow2,snapshot=external" \
                    --disk-only --atomic --no-metadata
                
                # Compress the snapshot
                if [[ "${VM_COMPRESSION}" == "zstd" ]]; then
                    echo "Compressing with zstd..."
                    zstd -T0 -19 "${VM_BACKUP_PATH}/${SNAPSHOT_NAME}.qcow2" -o "${VM_BACKUP_PATH}/${SNAPSHOT_NAME}.qcow2.zst"
                    rm "${VM_BACKUP_PATH}/${SNAPSHOT_NAME}.qcow2"
                fi
            done
            ;;
        shutdown)
            echo "Shutting down VM for backup..."
            virsh shutdown "${VM_NAME}"
            # Wait for shutdown
            for i in {1..60}; do
                if virsh domstate "${VM_NAME}" | grep -q "shut off"; then
                    break
                fi
                sleep 2
            done
            
            # Copy disks
            for DISK in ${DISKS}; do
                cp "${DISK}" "${VM_BACKUP_PATH}/$(basename "${DISK}").$(date +%Y%m%d).bak"
            done
            
            # Restart VM
            virsh start "${VM_NAME}"
            ;;
        suspend)
            echo "Suspending VM for backup..."
            virsh suspend "${VM_NAME}"
            
            for DISK in ${DISKS}; do
                cp "${DISK}" "${VM_BACKUP_PATH}/$(basename "${DISK}").$(date +%Y%m%d).bak"
            done
            
            virsh resume "${VM_NAME}"
            ;;
    esac
    
    # Backup VM definition
    virsh dumpxml "${VM_NAME}" > "${VM_BACKUP_PATH}/${VM_NAME}.xml"
    
    # Cleanup old backups
    echo "Cleaning up old backups for ${VM_NAME}..."
    cd "${VM_BACKUP_PATH}"
    ls -1dt *.qcow2* *.bak *.xml 2>/dev/null | tail -n +$((VM_KEEP_COUNT + 1)) | xargs -r rm -f
done

echo "=== VM Backup Completed: $(date) ==="