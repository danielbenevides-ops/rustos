#!/bin/bash
cd /tmp/testrepo4
# Extract public key
openssl rsa -in privkey.pem -pubout -out pubkey.pem 2>/dev/null

# Create pubkey.plist for xbps
mkdir -p /tmp/xbps-test-root4/var/db/xbps/keys
cat > /tmp/xbps-test-root4/var/db/xbps/keys/repo-pubkey.plist << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>repository</key>
    <string>file:///tmp/testrepo4</string>
    <key>key</key>
    <data>
EOF
# Add base64 encoded public key
openssl rsa -in privkey.pem -pubout -outform DER 2>/dev/null | base64 -w 0 >> /tmp/xbps-test-root4/var/db/xbps/keys/repo-pubkey.plist
cat >> /tmp/xbps-test-root4/var/db/xbps/keys/repo-pubkey.plist << 'EOF'
    </data>
</dict>
</plist>
EOF
cat /tmp/xbps-test-root4/var/db/xbps/keys/repo-pubkey.plist

echo "=== Testing signed repo ==="
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root4 -R file:///tmp/testrepo4 -S 2>&1
echo "Sync exit code: $?"
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root4 -R file:///tmp/testrepo4 -n test 2>&1
echo "Install exit code: $?"