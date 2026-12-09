#!/bin/bash
mkdir -p /tmp/xbps-test-root/etc/xbps.d
echo 'repository=file:///mnt/h/rustos/scripts/fixture/testrepo' > /tmp/xbps-test-root/etc/xbps.d/00-test.conf
echo "=== Testing xbps-query -L ==="
XBPS_ARCH=x86_64 xbps-query -r /tmp/xbps-test-root -L 2>&1
echo "Exit code: $?"
echo "=== Testing xbps-query -s test ==="
XBPS_ARCH=x86_64 xbps-query -r /tmp/xbps-test-root -s test 2>&1
echo "Exit code: $?"