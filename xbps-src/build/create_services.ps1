$services = @("dhcpcd", "udevd", "sshd", "dbus", "seatd", "pipewire", "wireplumber", "NetworkManager", "elogind", "acpid", "cron", "ntpd")
$destdir = "builddir\runit-void\destdir"

foreach ($svc in $services) {
    $svcDir = "$destdir\etc\sv\$svc"
    $logDir = "$svcDir\log"
    New-Item -ItemType Directory -Path $svcDir -Force | Out-Null
    New-Item -ItemType Directory -Path $logDir -Force | Out-Null
    
    $runContent = @"
#!/bin/sh
exec 2>&1
exec $svc -f
"@
    [System.IO.File]::WriteAllText("$svcDir\run", $runContent, [System.Text.Encoding]::ASCII)
    
    $logRunContent = @"
#!/bin/sh
exec svlogd -tt /var/log/$svc
"@
    [System.IO.File]::WriteAllText("$logDir\run", $logRunContent, [System.Text.Encoding]::ASCII)
}

# Enable essential services
$runsvdir = "$destdir\etc\runit\runsvdir\default"
New-Item -ItemType Directory -Path $runsvdir -Force | Out-Null
# Use relative symlinks (target relative to the link location)
# From etc/runit/runsvdir/default to etc/sv/dhcpcd = ../../../sv/dhcpcd
New-Item -ItemType SymbolicLink -Path "$runsvdir\dhcpcd" -Target "..\..\..\sv\dhcpcd" -Force | Out-Null
New-Item -ItemType SymbolicLink -Path "$runsvdir\udevd" -Target "..\..\..\sv\udevd" -Force | Out-Null

Write-Host "Service directories created successfully"