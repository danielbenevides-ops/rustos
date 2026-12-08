#!/bin/sh
# Regenerate analysis/fixture (fake Void rootdir) from scratch.
set -e
F="$(cd "$(dirname "$0")" && pwd)/fixture"
rm -rf "$F"; mkdir -p "$F/var/db/xbps" "$F/var/cache/xbps" "$F/usr/bin" "$F/usr/lib" "$F/usr/share/foo" "$F/etc"
echo "foo binary"     > "$F/usr/bin/foo"
echo "foo data"       > "$F/usr/share/foo/data.txt"
echo "libbar so"      > "$F/usr/lib/libbar.so.1"
echo "libbaz so"      > "$F/usr/lib/libbaz.so.2"
echo "orphan bin"     > "$F/usr/bin/orphan"
echo "keep bin"       > "$F/usr/bin/keep"
echo "foo=1"          > "$F/etc/foo.conf"
h() { sha256sum "$F$1" | cut -d' ' -f1; }
files_plist() { # name, then entries "file" ...
  n=$1; shift; out="$F/var/db/xbps/.$n-files.plist"
  { echo '<?xml version="1.0" encoding="UTF-8"?>'
    echo '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">'
    echo '<plist version="1.0"><dict><key>files</key><array>'
    for f in "$@"; do case $f in dir:*) ;; conf:*) ;; *) echo "<dict><key>file</key><string>$f</string><key>sha256</key><string>$(h $f)</string></dict>";; esac; done
    echo '</array><key>conf_files</key><array>'
    for f in "$@"; do case $f in conf:*) g=${f#conf:}; echo "<dict><key>file</key><string>$g</string><key>sha256</key><string>$(h $g)</string></dict>";; esac; done
    echo '</array><key>dirs</key><array>'
    for f in "$@"; do case $f in dir:*) echo "<dict><key>file</key><string>${f#dir:}</string></dict>";; esac; done
    echo '</array></dict></plist>'; } > "$out"
}
files_plist foo /usr/bin/foo /usr/share/foo/data.txt conf:/etc/foo.conf dir:/usr/share/foo
files_plist libbar /usr/lib/libbar.so.1
files_plist libbaz /usr/lib/libbaz.so.2
files_plist orphan /usr/bin/orphan
files_plist keep /usr/bin/keep
pkg() { # name ver auto size deps(comma) shlibprov shlibreq
  echo "<key>$1</key><dict><key>pkgver</key><string>$1-$2</string><key>state</key><string>installed</string>"
  echo "<key>automatic-install</key><$3/><key>installed_size</key><integer>$4</integer><key>architecture</key><string>x86_64</string>"
  if [ -n "$5" ]; then echo "<key>run_depends</key><array>"; for d in $(echo $5 | tr , ' '); do echo "<string>$d</string>"; done; echo "</array>"; fi
  [ -n "$6" ] && echo "<key>shlib-provides</key><array><string>$6</string></array>"
  [ -n "$7" ] && echo "<key>shlib-requires</key><array><string>$7</string></array>"
  echo "</dict>"
}
{ echo '<?xml version="1.0" encoding="UTF-8"?>'
  echo '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">'
  echo '<plist version="1.0"><dict>'
  pkg foo    1.0_1 false 20480   "libbar>=1.0_1"  ""            "libbar.so.1"
  pkg keep   2.1_3 false 4096    ""               ""            ""
  pkg libbar 1.2_1 true  1048576 "libbaz>=2.0_1"  "libbar.so.1" "libbaz.so.2"
  pkg libbaz 2.0_1 true  524288  ""               "libbaz.so.2" ""
  pkg orphan 0.9_2 true  8192    ""               ""            ""
  echo '</dict></plist>'; } > "$F/var/db/xbps/pkgdb-0.38.plist"
# cache: one obsolete binpkg, one wrong-arch, one junk file
echo junk > "$F/var/cache/xbps/old-0.1_1.x86_64.xbps"; touch "$F/var/cache/xbps/old-0.1_1.x86_64.xbps.sig2"
echo junk > "$F/var/cache/xbps/arm-1.0_1.aarch64.xbps"
echo junk > "$F/var/cache/xbps/README.txt"
echo "fixture ready: $F"
