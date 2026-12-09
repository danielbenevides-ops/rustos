$binaries = @('busybox', 'sh', 'mount', 'umount', 'switch_root', 'cryptsetup', 'dmsetup', 'mdadm', 'iscsistart', 'udevd', 'udevadm', 'modprobe', 'lsmod', 'insmod', 'rmmod', 'depmod', 'blkid', 'lsblk', 'findfs', 'fsck', 'fsck.ext4', 'fsck.xfs', 'fsck.btrfs', 'mkfs.ext4', 'mkfs.btrfs', 'ip', 'ss', 'dhcpcd', 'wpa_supplicant', 'iw', 'kexec', 'reboot', 'poweroff', 'init', 'vgscan', 'vgchange', 'runsv', 'runsvdir', 'sv', 'chpst', 'runit-init')
foreach ($bin in $binaries) {
    New-Item -ItemType File -Path "H:\rustos\fixtures\bin\$bin" -Force | Out-Null
    New-Item -ItemType File -Path "H:\rustos\fixtures\sbin\$bin" -Force | Out-Null
    New-Item -ItemType File -Path "H:\rustos\fixtures\usr\bin\$bin" -Force | Out-Null
    New-Item -ItemType File -Path "H:\rustos\fixtures\usr\sbin\$bin" -Force | Out-Null
}

$libraries = @('libkmod.so', 'libudev.so', 'libnl-3.so', 'libnl-genl-3.so', 'libblkid.so', 'libuuid.so', 'libmount.so', 'libcryptsetup.so', 'libdevmapper.so')
foreach ($lib in $libraries) {
    New-Item -ItemType File -Path "H:\rustos\fixtures\lib\$lib" -Force | Out-Null
    New-Item -ItemType File -Path "H:\rustos\fixtures\lib64\$lib" -Force | Out-Null
    New-Item -ItemType File -Path "H:\rustos\fixtures\usr\lib\$lib" -Force | Out-Null
    New-Item -ItemType File -Path "H:\rustos\fixtures\usr\lib64\$lib" -Force | Out-Null
}

New-Item -ItemType File -Path 'H:\rustos\fixtures\etc\inittab' -Force | Out-Null
New-Item -ItemType File -Path 'H:\rustos\fixtures\etc\fstab' -Force | Out-Null
New-Item -ItemType File -Path 'H:\rustos\fixtures\etc\mke2fs.conf' -Force | Out-Null
New-Item -ItemType File -Path 'H:\rustos\fixtures\etc\crypttab' -Force | Out-Null

Write-Host "Stub files created"