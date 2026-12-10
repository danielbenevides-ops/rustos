# Marker text is split from its argument so echoed input cannot satisfy a marker.
_rq_marker() { printf 'RUSTOS_QEMU_%s\n' "$1"; }
_rq_fail() { _rq_marker "$1_FAIL"; exit 1; }
_rq_marker G4_SHELL_OK

# G5 checks: runit and DHCP
command -v pidof >/dev/null 2>&1 || _rq_fail G5_RUNIT
_rq_runit_pid=$(pidof runsvdir 2>/dev/null)
[ -n "$_rq_runit_pid" ] || _rq_fail G5_RUNIT
_rq_marker G5_RUNIT_OK
command -v ip >/dev/null 2>&1 || _rq_fail G5_DHCP
command -v grep >/dev/null 2>&1 || _rq_fail G5_DHCP
_rq_dhcp_pid=$(pidof dhcpcd 2>/dev/null)
if [ -z "$_rq_dhcp_pid" ]; then _rq_dhcp_pid=$(pidof dhclient 2>/dev/null); fi
if [ -z "$_rq_dhcp_pid" ]; then _rq_dhcp_pid=$(pidof udhcpc 2>/dev/null); fi
[ -n "$_rq_dhcp_pid" ] || _rq_fail G5_DHCP
ip -4 addr show scope global 2>/dev/null | grep -q 'inet ' || _rq_fail G5_DHCP
ip -4 route show 2>/dev/null | grep -q '^default ' || _rq_fail G5_DHCP
_rq_marker G5_DHCP_OK

# G6: mount repo CD and run real XBPS install/remove
command -v xbps-install >/dev/null 2>&1 || _rq_fail G6_XBPS_INSTALL
command -v xbps-query >/dev/null 2>&1 || _rq_fail G6_XBPS_INSTALL
command -v xbps-remove >/dev/null 2>&1 || _rq_fail G6_XBPS_REMOVE
umask 077
_rq_root="/tmp/rustos-qemu-xbps-$$"
[ ! -e "$_rq_root" ] || _rq_fail G6_XBPS_ROOT
mkdir -p "$_rq_root" || _rq_fail G6_XBPS_ROOT
mkdir -p /mnt/xbps-repo
mount -t iso9660 -o ro /dev/sr1 /mnt/xbps-repo 2>/dev/null || _rq_fail G6_XBPS_REPO
XBPS_ALLOW_UNSIGNED=1 xbps-install -r "$_rq_root" -R /mnt/xbps-repo -y libxcrypt-compat || _rq_fail G6_XBPS_INSTALL
XBPS_ALLOW_UNSIGNED=1 xbps-query -r "$_rq_root" -S libxcrypt-compat >/dev/null 2>&1 || _rq_fail G6_XBPS_INSTALL
_rq_marker G6_XBPS_INSTALL_OK
XBPS_ALLOW_UNSIGNED=1 xbps-remove -r "$_rq_root" -y libxcrypt-compat || _rq_fail G6_XBPS_REMOVE
if XBPS_ALLOW_UNSIGNED=1 xbps-query -r "$_rq_root" -S libxcrypt-compat >/dev/null 2>&1; then _rq_fail G6_XBPS_REMOVE; else _rq_query_rc=$?; fi
case "${_rq_query_rc:-99}" in 1|2) ;; *) _rq_fail G6_XBPS_REMOVE_QUERY ;; esac
_rq_marker G6_XBPS_REMOVE_OK
rm -rf -- "$_rq_root"
umount /mnt/xbps-repo 2>/dev/null || true
