<#
.SYNOPSIS
    Create cloud-init seed image for QEMU VMs

.DESCRIPTION
    Creates a seed.img with user-data and meta-data for cloud-init
    to configure the VM on first boot (SSH keys, users, network, etc.)
#>

param(
    [string]$OutputPath = "C:\rustos\images\seed.img",
    [string]$User = "root",
    [string]$Password = "",
    [string]$SshPubKey = "",
    [string]$Hostname = "rustos-test"
)

# Create temporary directory
$tempDir = [System.IO.Path]::GetTempPath() + "cloud-init-seed-" + [Guid]::NewGuid()
New-Item -ItemType Directory -Path $tempDir | Out-Null

Write-Host "Creating seed image in $tempDir"

# Create meta-data
$metaData = @"
instance-id: rustos-test-$(Get-Random)
local-hostname: $Hostname
"@
$metaData | Out-File -FilePath "$tempDir\meta-data" -Encoding utf8

# Create user-data
$userData = @"
#cloud-config
hostname: $Hostname
manage_etc_hosts: true

users:
  - name: $User
    sudo: ALL=(ALL) NOPASSWD:ALL
    shell: /bin/bash
    lock_passwd: false
"@

if ($Password) {
    $userData += "    passwd: $Password`n"
}
else {
    $userData += "    lock_passwd: true`n"
}

if ($SshPubKey) {
    $userData += "    ssh_authorized_keys:`n      - $SshPubKey`n"
}
else {
    # Generate SSH key if not provided
    $sshDir = "$env:USERPROFILE\.ssh"
    $pubKey = "$sshDir\id_rsa.pub"
    if (Test-Path $pubKey) {
        $keyContent = Get-Content $pubKey -Raw
        $userData += "    ssh_authorized_keys:`n      - $keyContent`n"
    }
}

$userData += @"
ssh_pwauth: true
disable_root: false

package_update: true
package_upgrade: true
packages:
  - openssh
  - dhcpcd
  - curl
  - vim

runcmd:
  - systemctl enable sshd
  - systemctl start sshd
  - systemctl enable dhcpcd
  - systemctl start dhcpcd

write_files:
  - path: /etc/ssh/sshd_config.d/test.conf
    content: |
      PermitRootLogin yes
      PasswordAuthentication yes
      PubkeyAuthentication yes
    permissions: '0644'

final_message: "RustOS test VM ready. Login with: ssh root@<ip>"
"@

$userData | Out-File -FilePath "$tempDir\user-data" -Encoding utf8

# Create network config
$networkConfig = @"
version: 2
ethernets:
  eth0:
    dhcp4: true
    dhcp6: false
"@
$networkConfig | Out-File -FilePath "$tempDir\network-config" -Encoding utf8

# Create vendor-data (empty)
"" | Out-File -FilePath "$tempDir\vendor-data" -Encoding utf8

# Create ISO image using genisoimage or mkisofs
$isoTools = @(
    "C:\Program Files\cdrtools\mkisofs.exe",
    "C:\Program Files\genisoimage\genisoimage.exe",
    "mkisofs",
    "genisoimage"
)

$isoTool = $null
foreach ($tool in $isoTools) {
    try {
        & $tool --version 2>$null | Out-Null
        $isoTool = $tool
        break
    }
    catch {
        continue
    }
}

if (-not $isoTool) {
    Write-Error "mkisofs/genisoimage not found. Install cdrtools or genisoimage."
    exit 1
}

Write-Host "Using $isoTool to create ISO"

$isoArgs = @(
    "-output", $OutputPath,
    "-volid", "cidata",
    "-joliet",
    "-rock",
    "-quiet",
    $tempDir
)

& $isoTool @isoArgs

if ($LASTEXITCODE -eq 0) {
    Write-Host "Seed image created: $OutputPath"
    $size = (Get-Item $OutputPath).Length
    Write-Host "Size: $([math]::Round($size/1MB, 2)) MB"
}
else {
    Write-Error "Failed to create seed image"
    exit 1
}

# Cleanup
Remove-Item -Recurse -Force $tempDir -ErrorAction SilentlyContinue