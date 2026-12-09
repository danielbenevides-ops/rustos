#!/bin/bash
cd /mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current
# Create uncompressed packages for the index
for f in *.xbps.zst; do
    zstd -dcf "$f" > "${f%.zst}"
done
ls -la *.xbps
XBPS_ARCH=x86_64 xbps-rindex -a *.xbps 2>&1
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root -R file:///mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current -S 2>&1
echo "Exit code: $?"
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root -R file:///mnt/h/rustos/reconstruction/xbps-pkgdb/analysis/fixture/repo/current -n base-files 2>&1
echo "Exit code: $?"