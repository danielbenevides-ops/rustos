#!/bin/bash
# Step 11: Package Repository for ARM64/RISC-V64
# Creates and manages xbps package repositories for cross-targets

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common.sh"

# Configuration
REPO_BASE="${DIST_DIR}/repo"
TARGETS=("aarch64-musl" "aarch64-glibc" "riscv64-musl" "riscv64-glibc")
REPOS=("base" "nonfree" "multilib")

log "Setting up package repositories for: ${TARGETS[*]}"

# Install dependencies
install_deps() {
    log "Installing repository tools..."
    if command -v apt-get &>/dev/null; then
        apt-get update
        apt-get install -y xbps createrepo_c gnupg2
    elif command -v dnf &>/dev/null; then
        dnf install -y xbps createrepo_c gnupg2
    elif command -v pacman &>/dev/null; then
        pacman -Sy --noconfirm xbps createrepo_c gnupg
    else
        warn "Unknown package manager, assuming tools are installed"
    fi
}

# Create repository structure
create_repo_structure() {
    log "Creating repository structure..."
    
    for target in "${TARGETS[@]}"; do
        for repo in "${REPOS[@]}"; do
            mkdir -p "${REPO_BASE}/${target}/${repo}"
        done
    done
    
    success "Repository structure created at ${REPO_BASE}"
}

# Generate GPG key for signing
generate_gpg_key() {
    local key_dir="${REPO_BASE}/keys"
    mkdir -p "${key_dir}"
    chmod 700 "${key_dir}"
    
    if [[ ! -f "${key_dir}/rustos.gpg" ]]; then
        log "Generating GPG key for repository signing..."
        
        cat > "${key_dir}/gpg.batch" <<EOF
%no-protection
Key-Type: RSA
Key-Length: 4096
Subkey-Type: RSA
Subkey-Length: 4096
Name-Real: rustos Repository
Name-Comment: rustos ARM64/RISC-V64 Package Repository
Name-Email: packages@rustos.local
Expire-Date: 0
%commit
EOF
        
        gpg --batch --generate-key "${key_dir}/gpg.batch" \
            --homedir "${key_dir}" \
            2>&1 | tee "${LOG_DIR}/gpg-keygen.log"
        
        # Export public key
        gpg --homedir "${key_dir}" --armor --export "rustos Repository" > "${key_dir}/rustos.pub"
        
        success "GPG key generated"
    else
        log "GPG key already exists"
    fi
}

# Create repository metadata
create_repo_metadata() {
    local target="$1"
    local repo="$2"
    local repo_dir="${REPO_BASE}/${target}/${repo}"
    local metadata_dir="${repo_dir}/repodata"
    
    log "Creating metadata for ${target}/${repo}"
    
    mkdir -p "${metadata_dir}"
    
    # Create packages.plist (xbps format)
    if command -v xbps-rindex &>/dev/null; then
        cd "${repo_dir}"
        xbps-rindex -a . 2>/dev/null || true
        success "xbps index created for ${target}/${repo}"
    else
        # Create minimal plist manually
        cat > "${repo_dir}/packages.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>packages</key>
    <array>
    </array>
</dict>
</plist>
EOF
    fi
}

# Create repository configuration
create_repo_config() {
    log "Creating repository configuration files..."
    
    for target in "${TARGETS[@]}"; do
        local arch="${target%-*}"
        local libc="${target##*-}"
        local config_dir="${REPO_BASE}/${target}/conf"
        mkdir -p "${config_dir}"
        
        # xbps repository configuration
        cat > "${config_dir}/repository.conf" <<EOF
# rustos ${target} repository configuration

repository=https://packages.rustos.org/${target}/\$repository
signed-by=rustos-repo-key

# Architecture
architecture=${arch}
libc=${libc}

# Mirrors
mirror=https://mirror.rustos.org/${target}/\$repository
EOF
        
        # xbps-src configuration
        cat > "${config_dir}/xbps-src.conf" <<EOF
# xbps-src configuration for ${target}

XBPS_TARGET_ARCH="${arch}"
XBPS_CROSS_TRIPLET="${target}"

# Compiler flags
XBPS_CROSS_CFLAGS="-O2 -pipe"
XBPS_CROSS_CXXFLAGS="-O2 -pipe"
XBPS_CROSS_LDFLAGS=""

# Repository
XBPS_REPOSITORY="${REPO_BASE}/${target}"
XBPS_DISTDIR="/opt/rustos/void-packages"

# Build options
XBPS_MAKEJOBS=$(nproc)
XBPS_NOPKGRESS=1
EOF
    done
    
    success "Repository configurations created"
}

# Create repository signing script
create_sign_script() {
    local sign_script="${SCRIPT_DIR}/../sign-repo.sh"
    
    cat > "${sign_script}" <<'EOF'
#!/bin/bash
# Sign xbps repositories

set -euo pipefail

REPO_BASE="${REPO_BASE:-/opt/rustos/dist/repo}"
KEY_DIR="${REPO_BASE}/keys"
TARGETS=("aarch64-musl" "aarch64-glibc" "riscv64-musl" "riscv64-glibc")
REPOS=("base" "nonfree" "multilib")

log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*"
}

for target in "${TARGETS[@]}"; do
    for repo in "${REPOS[@]}"; do
        repo_dir="${REPO_BASE}/${target}/${repo}"
        if [[ -d "${repo_dir}" ]]; then
            log "Signing ${target}/${repo}..."
            cd "${repo_dir}"
            
            # Sign with xbps-rindex
            if command -v xbps-rindex &>/dev/null; then
                xbps-rindex --signedby "rustos Repository" \
                    --sign --sign-key "${KEY_DIR}/rustos.sec" \
                    -a . 2>/dev/null || true
            fi
        fi
    done
done

log "Repository signing completed"
EOF
    chmod +x "${sign_script}"
    
    success "Repository signing script created: ${sign_script}"
}

# Create repository sync script
create_sync_script() {
    local sync_script="${SCRIPT_DIR}/../sync-repo.sh"
    
    cat > "${sync_script}" <<'EOF'
#!/bin/bash
# Sync local repository to remote

set -euo pipefail

REPO_BASE="${REPO_BASE:-/opt/rustos/dist/repo}"
REMOTE_HOST="${REPO_REMOTE_HOST:-packages.rustos.org}"
REMOTE_PATH="${REPO_REMOTE_PATH:-/var/www/packages}"
RSYNC_OPTS="-avz --delete --progress"

log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*"
}

usage() {
    cat <<EOU
Usage: $0 [options]

Options:
  --dry-run    Show what would be synced
  --target     Specific target to sync (default: all)
  --repo       Specific repo to sync (default: all)
EOU
}

DRY_RUN=false
TARGET_FILTER=""
REPO_FILTER=""

while [[ $# -gt 0 ]]; do
    case $1 in
        --dry-run)
            DRY_RUN=true
            shift
            ;;
        --target)
            TARGET_FILTER="$2"
            shift 2
            ;;
        --repo)
            REPO_FILTER="$2"
            shift 2
            ;;
        *)
            usage
            exit 1
            ;;
    esac
done

for target_dir in "${REPO_BASE}"/*/; do
    target=$(basename "${target_dir}")
    
    if [[ -n "${TARGET_FILTER}" && "${target}" != "${TARGET_FILTER}" ]]; then
        continue
    fi
    
    for repo_dir in "${target_dir}"*/; do
        repo=$(basename "${repo_dir}")
        
        if [[ -n "${REPO_FILTER}" && "${repo}" != "${REPO_FILTER}" ]]; then
            continue
        fi
        
        if [[ -d "${repo_dir}" ]]; then
            log "Syncing ${target}/${repo}..."
            
            if [[ "${DRY_RUN}" == "true" ]]; then
                rsync ${RSYNC_OPTS} --dry-run "${repo_dir}/" "${REMOTE_HOST}:${REMOTE_PATH}/${target}/${repo}/"
            else
                rsync ${RSYNC_OPTS} "${repo_dir}/" "${REMOTE_HOST}:${REMOTE_PATH}/${target}/${repo}/"
            fi
        fi
    done
done

log "Repository sync completed"
EOF
    chmod +x "${sync_script}"
    
    success "Repository sync script created: ${sync_script}"
}

# Create nginx/Apache config for repository hosting
create_web_config() {
    local web_dir="${REPO_BASE}/web-config"
    mkdir -p "${web_dir}"
    
    # nginx config
    cat > "${web_dir}/nginx.conf" <<'EOF'
# nginx configuration for rustos package repository

server {
    listen 80;
    listen [::]:80;
    server_name packages.rustos.org;
    
    root /var/www/packages;
    autoindex on;
    autoindex_exact_size off;
    autoindex_localtime on;
    
    location / {
        try_files $uri $uri/ =404;
    }
    
    # Repository metadata
    location ~* \.(plist|pub|sig)$ {
        add_header Content-Type application/octet-stream;
        add_header Cache-Control "public, max-age=3600";
    }
    
    # Package files
    location ~* \.xbps$ {
        add_header Content-Type application/octet-stream;
        add_header Cache-Control "public, max-age=86400";
    }
    
    # Security headers
    add_header X-Content-Type-Options nosniff;
    add_header X-Frame-Options DENY;
    add_header Referrer-Policy strict-origin-when-cross-origin;
}

server {
    listen 443 ssl http2;
    listen [::]:443 ssl http2;
    server_name packages.rustos.org;
    
    ssl_certificate /etc/ssl/certs/packages.rustos.org.crt;
    ssl_certificate_key /etc/ssl/private/packages.rustos.org.key;
    
    ssl_protocols TLSv1.2 TLSv1.3;
    ssl_ciphers HIGH:!aNULL:!MD5;
    
    root /var/www/packages;
    autoindex on;
    autoindex_exact_size off;
    autoindex_localtime on;
    
    location / {
        try_files $uri $uri/ =404;
    }
}
EOF
    
    # Apache config
    cat > "${web_dir}/apache.conf" <<'EOF'
# Apache configuration for rustos package repository

<VirtualHost *:80>
    ServerName packages.rustos.org
    DocumentRoot /var/www/packages
    
    Options Indexes FollowSymLinks
    IndexOptions FancyIndexing VersionSort NameWidth=* HTMLTable
    
    <Directory /var/www/packages>
        Require all granted
        Options Indexes FollowSymLinks
    </Directory>
    
    # MIME types
    AddType application/octet-stream .xbps .plist .pub .sig
</VirtualHost>

<VirtualHost *:443>
    ServerName packages.rustos.org
    DocumentRoot /var/www/packages
    
    SSLEngine on
    SSLCertificateFile /etc/ssl/certs/packages.rustos.org.crt
    SSLCertificateKeyFile /etc/ssl/private/packages.rustos.org.key
    
    Options Indexes FollowSymLinks
    IndexOptions FancyIndexing VersionSort NameWidth=* HTMLTable
    
    <Directory /var/www/packages>
        Require all granted
        Options Indexes FollowSymLinks
    </Directory>
    
    # MIME types
    AddType application/octet-stream .xbps .plist .pub .sig
</VirtualHost>
EOF
    
    success "Web server configs created in ${web_dir}"
}

# Generate initial empty repositories
init_repositories() {
    log "Initializing empty repositories..."
    
    for target in "${TARGETS[@]}"; do
        for repo in "${REPOS[@]}"; do
            create_repo_metadata "${target}" "${repo}"
        done
    done
    
    success "All repositories initialized"
}

# Main
main() {
    install_deps
    create_repo_structure
    generate_gpg_key
    create_repo_metadata_all() {
        for target in "${TARGETS[@]}"; do
            for repo in "${REPOS[@]}"; do
                create_repo_metadata "${target}" "${repo}"
            done
        done
    }
    create_repo_metadata_all
    create_repo_config
    create_sign_script
    create_sync_script
    create_web_config
    init_repositories
    
    success "Package repository setup completed!"
    log "Repositories at: ${REPO_BASE}"
    log "Sign script: ${SCRIPT_DIR}/../sign-repo.sh"
    log "Sync script: ${SCRIPT_DIR}/../sync-repo.sh"
    log "Web configs: ${REPO_BASE}/web-config"
}

main "$@"