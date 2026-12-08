<#
.SYNOPSIS
    Setup network for QEMU VMs on Windows

.DESCRIPTION
    Configures network backends for QEMU: user-mode, TAP, or bridge.
    Requires Administrator privileges for TAP/bridge modes.

.PARAMETER Mode
    Network mode: user, tap, bridge

.PARAMETER TapName
    TAP interface name (for tap mode)

.PARAMETER BridgeName
    Bridge name (for bridge mode)

.PARAMETER VmMac
    MAC address for VM (optional)
#>

param(
    [Parameter(Mandatory=$true)]
    [ValidateSet('user', 'tap', 'bridge')]
    [string]$Mode,

    [string]$TapName = "qemu-tap0",
    [string]$BridgeName = "qemu-bridge0",
    [string]$VmMac = "52:54:00:$(Get-Random -Format 'X2'):$(Get-Random -Format 'X2'):$(Get-Random -Format 'X2')"
)

# Check admin rights
$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error "This script requires Administrator privileges"
    exit 1
}

Write-Host "Setting up $Mode network for QEMU"

switch ($Mode) {
    'user' {
        Write-Host "User-mode networking (SLIRP) - no setup required"
        Write-Host "QEMU args: -netdev user,id=net0 -device virtio-net-pci,netdev=net0"
        Write-Host "Port forwarding example: -netdev user,id=net0,hostfwd=tcp::2222-:22"
    }
    'tap' {
        Write-Host "Setting up TAP interface: $TapName"

        # Check if OpenVPN TAP driver is installed
        $tapAdapter = Get-NetAdapter | Where-Object {$_.Name -like "*TAP*" -or $_.InterfaceDescription -like "*TAP*"}
        if (-not $tapAdapter) {
            Write-Warning "TAP adapter not found. Install OpenVPN with TAP driver."
            Write-Warning "Download from: https://openvpn.net/community-downloads/"
            exit 1
        }

        # Rename TAP adapter if needed
        if ($tapAdapter.Name -ne $TapName) {
            Rename-NetAdapter -Name $tapAdapter.Name -NewName $TapName
            Write-Host "Renamed TAP adapter to $TapName"
        }

        # Configure IP
        $tapAdapter | Set-NetIPInterface -Dhcp Disabled
        $tapAdapter | New-NetIPAddress -IPAddress 192.168.100.1 -PrefixLength 24

        Write-Host "TAP interface configured: 192.168.100.1/24"
        Write-Host "QEMU args: -netdev tap,id=net0,ifname=$TapName,script=no,downscript=no -device virtio-net-pci,netdev=net0,mac=$VmMac"
    }
    'bridge' {
        Write-Host "Setting up bridge: $BridgeName"

        # Get physical adapter
        $physicalAdapter = Read-Host "Enter physical adapter name to bridge (e.g., Ethernet, Wi-Fi)"
        if (-not $physicalAdapter) {
            Write-Error "Physical adapter name required"
            exit 1
        }

        # Create bridge
        try {
            New-NetSwitchTeam -Name $BridgeName -TeamMembers $physicalAdapter
            Write-Host "Created bridge $BridgeName with $physicalAdapter"
        }
        catch {
            Write-Warning "Switch team creation failed, trying alternative..."
            # Alternative: Hyper-V external switch
            New-VMSwitch -Name $BridgeName -NetAdapterName $physicalAdapter -AllowManagementOS $true
            Write-Host "Created Hyper-V switch $BridgeName"
        }

        Write-Host "QEMU args: -netdev bridge,id=net0,br=$BridgeName -device virtio-net-pci,netdev=net0,mac=$VmMac"
    }
}

Write-Host ""
Write-Host "MAC address for VM: $VmMac"
Write-Host ""
Write-Host "Add to qemu-config.yaml:"
Write-Host "  network:"
Write-Host "    backend: \"$Mode\""
Write-Host "    hostfwd:"
Write-Host "      - \"tcp::2222-:22\""
Write-Host "      - \"tcp::8080-:80\""