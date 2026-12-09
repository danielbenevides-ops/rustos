#!/bin/bash
set -e

TEST_DIR=/mnt/h/rustos/scripts/fixture/testrepo
rm -rf "$TEST_DIR"
mkdir -p "$TEST_DIR"
cd "$TEST_DIR"

# Create test package
mkdir -p testpkg/usr/bin
echo '#!/bin/sh\necho test' > testpkg/usr/bin/test
chmod +x testpkg/usr/bin/test

echo "=== Creating package ==="
xbps-create -A x86_64 -n test-1.0_1 -s 'test package' -l MIT -H https://example.com -m 'Test <test@test.com>' testpkg 2>&1

echo "=== Creating repository index ==="
xbps-rindex -a *.xbps 2>&1

echo "=== Generating RSA key ==="
openssl genrsa -out privkey.pem 2048 2>/dev/null

echo "=== Signing repository ==="
xbps-rindex --sign --signedby 'Test <test@test.com>' --privkey privkey.pem . 2>&1

echo "=== Signing package ==="
xbps-rindex --sign-pkg test-1.0_1.x86_64.xbps --privkey privkey.pem 2>&1

echo "=== Extracting public key ==="
openssl rsa -in privkey.pem -pubout -out pubkey.pem 2>/dev/null

echo "=== Creating pubkey.plist ==="
mkdir -p /tmp/xbps-test-root/var/db/xbps/keys
cat > /tmp/xbps-test-root/var/db/xbps/keys/repo-pubkey.plist << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>repository</key>
    <string>file:///mnt/h/rustos/scripts/fixture/testrepo</string>
    <key>key</key>
    <data>
EOF
openssl rsa -in privkey.pem -pubout -outform DER 2>/dev/null | base64 -w 0 >> /tmp/xbps-test-root/var/db/xbps/keys/repo-pubkey.plist
cat >> /tmp/xbps-test-root/var/db/xbps/keys/repo-pubkey.plist << 'EOF'
    </data>
</dict>
</plist>
EOF

echo "=== Testing xbps-install -S (verbose) ==="
XBPS_ARCH=x86_64 xbps-install -d -r /tmp/xbps-test-root -R file:///mnt/h/rustos/scripts/fixture/testrepo -S 2>&1
echo "Sync exit code: $?"

echo "=== Testing xbps-install -n test ==="
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root -R file:///mnt/h/rustos/scripts/fixture/testrepo -n test 2>&1
echo "Install exit code: $?"

echo "=== Listing repository ==="
ls -la "$TEST_DIR"