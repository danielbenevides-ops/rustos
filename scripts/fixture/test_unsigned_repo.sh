#!/bin/bash
set -e

TEST_DIR=/mnt/h/rustos/scripts/fixture/testrepo2
rm -rf "$TEST_DIR"
mkdir -p "$TEST_DIR"
cd "$TEST_DIR"

# Create test package
mkdir -p testpkg/usr/bin
echo '#!/bin/sh\necho test' > testpkg/usr/bin/test
chmod +x testpkg/usr/bin/test

echo "=== Creating package ==="
xbps-create -A x86_64 -n test-1.0_1 -s 'test package' -l MIT -H https://example.com -m 'Test <test@test.com>' testpkg 2>&1

echo "=== Creating repository index (unsigned) ==="
xbps-rindex -a *.xbps 2>&1

echo "=== Repository files ==="
ls -la

echo "=== Configuring repository ==="
mkdir -p /tmp/xbps-test-root3/etc/xbps.d
echo 'repository=file:///mnt/h/rustos/scripts/fixture/testrepo2' > /tmp/xbps-test-root3/etc/xbps.d/00-test.conf

echo "=== Testing xbps-query -L ==="
XBPS_ARCH=x86_64 xbps-query -r /tmp/xbps-test-root3 -L 2>&1
echo "Exit code: $?"

echo "=== Testing xbps-query -s test ==="
XBPS_ARCH=x86_64 xbps-query -r /tmp/xbps-test-root3 -s test 2>&1
echo "Exit code: $?"

echo "=== Testing xbps-install -S ==="
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root3 -S 2>&1
echo "Exit code: $?"

echo "=== Testing xbps-install -n test ==="
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root3 -n test 2>&1
echo "Exit code: $?"