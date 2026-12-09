#!/bin/bash
cd /mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current
# Decompress the index
zstd -dcf x86_64-repodata.zst > x86_64-repodata
echo "=== Testing xbps-install -S with uncompressed index ==="
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root -R file:///mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current -S 2>&1
echo "Sync exit code: $?"
echo "=== Testing xbps-install -n base-files ==="
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root -R file:///mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current -n base-files 2>&1
echo "Install exit code: $?"