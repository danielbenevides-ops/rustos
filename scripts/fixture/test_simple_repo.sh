#!/bin/bash
mkdir -p /tmp/xbps-test-root2/var/db/xbps/keys
cat > /tmp/xbps-test-root2/var/db/xbps/keys/repo-pubkey.plist << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>repository</key>
    <string>file:///tmp/testrepo</string>
    <key>key</key>
    <data>
    LS0tLS1CRUdJTiBQVUJMSUMgS0VZLS0tLS0KTUlJQklqQU5CZ2txaGtpRzl3MEJBUUVGQUFPQ0FROEFNSUlCQ2dLQ0FRRUF4aG9JekxKZ09hN3Z5YlZxCk1tYWdZS3RrZ3hKdmVZNE82MEI4TGpBZ0dBWU5yQUdKYkJjZzVjRlVYWjlGdWkxNW5SZ3lDZ1lFQXlXZGUKZlJ0b2JmWkRQN3Z6aG1ZcWl5NXVyZ3lDZ1lFQXlXZGUKLS0tLS1FTkQgUFVCTElDIEtFWS0tLS0tCg==
    </data>
</dict>
</plist>
EOF
echo "=== Testing simple repo ==="
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root2 -R file:///tmp/testrepo -S 2>&1
echo "Sync exit code: $?"
XBPS_ARCH=x86_64 xbps-install -r /tmp/xbps-test-root2 -R file:///tmp/testrepo -n test 2>&1
echo "Install exit code: $?"