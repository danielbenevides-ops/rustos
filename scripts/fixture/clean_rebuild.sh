#!/bin/bash
set -e

REPO_DIR="/mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current"

# Clean the repository
echo "Cleaning repository..."
rm -f "${REPO_DIR}"/*.xbps "${REPO_DIR}"/*.xbps.zst "${REPO_DIR}"/x86_64-repodata* 2>/dev/null || true

# Copy fresh packages from build directory
BUILD_DIR="/tmp/xbps-fixture-build"
PKGDESTDIR="${BUILD_DIR}/packages"

if [[ ! -d "${PKGDESTDIR}" ]]; then
    echo "Build directory not found, need to run full build first"
    exit 1
fi

echo "Copying packages..."
cp "${PKGDESTDIR}"/*.xbps.zst "${REPO_DIR}/"

# Decompress for indexing
cd "${REPO_DIR}"
for f in *.xbps.zst; do
    zstd -dcf "$f" > "${f%.zst}"
done

# Create fresh index
echo "Creating fresh index..."
XBPS_ARCH=x86_64 xbps-rindex -a *.xbps 2>&1

# Test install
echo "Testing install..."
mkdir -p /tmp/xbps-test-root/var/db/xbps/keys
cat > /tmp/xbps-test-root/var/db/xbps/keys/repo-pubkey.plist << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>repository</key>
    <string>file:///mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current</string>
    <key>key</key>
    <data>
    LS0tLS1CRUdJTiBQVUJMSUMgS0VZLS0tLS0KTUlJQklqQU5CZ2txaGtpRzl3MEJBUUVGQUFPQ0FROEFNSUlCQ2dLQ0FRRUF4aG9JekxKZ09hN3Z5YlZxCk1tYWdZS3RrZ3hKdmVZNE82MEI4TGpBZ0dBWU5yQUdKYkJjZzVjRlVYWjlGdWkxNW5SZ3lDZ1lFQXlXZGUKZlJ0b2JmWkRQN3Z6aG1ZcWl5NXVyZ3lDZ1lFQXlXZGUKLS0tLS1FTkQgUFVCTElDIEtFWS0tLS0tCg==
    </data>
</dict>
</plist>
EOF

XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root -R file:///mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current -S 2>&1
echo "Sync exit code: $?"

XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root -R file:///mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current -n base-files 2>&1
echo "Install exit code: $?"

XBPS_ARCH=x86_64 xbps-query -r /tmp/xbps-test-root -R file:///mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current -s 'base-files' 2>&1
echo "Query exit code: $?"