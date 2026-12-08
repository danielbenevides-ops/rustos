#!/bin/sh
# Rebuilds analysis/fixture (fake rootdir) for xbps-pkgdb smoke tests.
set -e
F="$(cd "$(dirname "$0")" && pwd)/fixture"
mkdir -p "$F/var/db/xbps" "$F/usr/bin" "$F/usr/lib" "$F/etc"
rm -f "$F/var/db/xbps/lock"
printf 'foo binary\n' > "$F/usr/bin/foo"
printf 'libfoo original\n' > "$F/usr/lib/libfoo.so"
printf 'bar binary\n' > "$F/usr/bin/bar"
printf 'conf=1\n' > "$F/etc/bar.conf"
SHA_FOO=$(sha256sum "$F/usr/bin/foo" | cut -d' ' -f1)
SHA_BAR=$(sha256sum "$F/usr/bin/bar" | cut -d' ' -f1)
WRONG=0000000000000000000000000000000000000000000000000000000000000000
hdr='<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">'
cat > "$F/var/db/xbps/.foo-files.plist" <<EOF
$hdr
<dict>
	<key>files</key>
	<array>
		<dict><key>file</key><string>/usr/bin/foo</string><key>sha256</key><string>$SHA_FOO</string></dict>
		<dict><key>file</key><string>/usr/lib/libfoo.so</string><key>sha256</key><string>$WRONG</string></dict>
		<dict><key>file</key><string>/usr/share/foo/gone.txt</string><key>sha256</key><string>$WRONG</string></dict>
	</array>
	<key>conf_files</key>
	<array>
		<dict><key>file</key><string>/etc/foo.conf</string><key>sha256</key><string>$WRONG</string></dict>
	</array>
	<key>links</key>
	<array>
		<dict><key>file</key><string>/usr/bin/foo-link</string><key>target</key><string>/usr/bin/foo</string></dict>
	</array>
</dict>
</plist>
EOF
cat > "$F/var/db/xbps/.bar-files.plist" <<EOF
$hdr
<dict>
	<key>files</key>
	<array>
		<dict><key>file</key><string>/usr/bin/bar</string><key>sha256</key><string>$SHA_BAR</string></dict>
	</array>
	<key>conf_files</key>
	<array>
		<dict><key>file</key><string>/etc/bar.conf</string><key>sha256</key><string>$WRONG</string></dict>
	</array>
</dict>
</plist>
EOF
MFOO=$(sha256sum "$F/var/db/xbps/.foo-files.plist" | cut -d' ' -f1)
MBAR=$(sha256sum "$F/var/db/xbps/.bar-files.plist" | cut -d' ' -f1)
cat > "$F/var/db/xbps/pkgdb-0.38.plist" <<EOF
$hdr
<dict>
	<key>_XBPS_ALTERNATIVES_</key>
	<dict><key>vi</key><array><string>foo</string></array></dict>
	<key>bar</key>
	<dict>
		<key>automatic-install</key><true/>
		<key>metafile-sha256</key><string>$MBAR</string>
		<key>pkgver</key><string>bar-1.2_1</string>
		<key>provides</key><array><string>libbar-1.0_1</string></array>
		<key>state</key><string>installed</string>
	</dict>
	<key>foo</key>
	<dict>
		<key>alternatives</key>
		<dict><key>vi</key><array><string>vi:/usr/bin/foo</string></array></dict>
		<key>download</key><true/>
		<key>metafile-sha256</key><string>$MFOO</string>
		<key>pkgver</key><string>foo-1.0_1</string>
		<key>replaces</key><array><string>foo&gt;=0</string></array>
		<key>repository-origin</key><string>https://repo.example/current</string>
		<key>run_depends</key><array><string>bar&gt;=1.0</string><string>libbar&gt;=1.0</string><string>missing&gt;=2.0</string></array>
		<key>state</key><string>installed</string>
	</dict>
</dict>
</plist>
EOF
echo "fixture ready: $F"
