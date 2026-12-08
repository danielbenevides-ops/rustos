# AppArmor profile for auditd
#include <tunables/global>

/usr/sbin/auditd {
	#include <abstractions/base>
	#include <abstractions/nameservice>

	capability audit_control,
	capability audit_write,
	capability dac_override,
	capability fowner,
	capability fsetid,
	capability sys_resource,
	capability sys_admin,
	capability net_admin,
	capability net_raw,

	/usr/sbin/auditd mr,
	/usr/sbin/audispd mr,
	/usr/bin/auditctl mr,
	/usr/bin/ausearch mr,
	/usr/bin/aureport mr,

	/etc/audit/** r,
	/var/log/audit/** rw,
	/run/auditd.pid rw,
	/run/audispd.pid rw,

	/proc/kmsg r,
	/sys/kernel/security/** r,
}