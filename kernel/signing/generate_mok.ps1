#!/usr/bin/env pwsh
<#
.SYNOPSIS
    Generate MOK (Machine Owner Key) for kernel module signing on Windows

.DESCRIPTION
    This script creates a key pair and certificate for signing kernel modules
    using OpenSSL. Requires OpenSSL to be installed and in PATH.

.NOTES
    Author: Rust-for-Linux Team
    License: GPL-2.0-only
#>

param(
    [string]$KeyDir = "$PSScriptRoot",
    [string]$KeyName = "MOK",
    [int]$KeySize = 2048,
    [int]$ValidityDays = 36500,
    [string]$Subject = "/CN=Rust Kernel Module Signing/"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Write-Color([string]$Message, [ConsoleColor]$Color = [ConsoleColor]::Green) {
    Write-Host $Message -ForegroundColor $Color
}

Write-Color "Generating MOK key pair for kernel module signing..."

# Create key directory if it doesn't exist
if (-not (Test-Path $KeyDir)) {
    New-Item -ItemType Directory -Path $KeyDir -Force | Out-Null
}

$PrivKey = Join-Path $KeyDir "$KeyName.priv"
$PubKey = Join-Path $KeyDir "$KeyName.pub"
$CertPem = Join-Path $KeyDir "$KeyName.pem"
$CertDer = Join-Path $KeyDir "$KeyName.der"

# Generate private key
Write-Color "Generating RSA private key ($KeySize bits)..."
openssl genrsa -out $PrivKey $KeySize

# Generate public key
Write-Color "Generating public key..."
openssl rsa -in $PrivKey -pubout -out $PubKey

# Generate self-signed certificate (PEM)
Write-Color "Generating self-signed certificate (PEM)..."
openssl req -new -x509 -key $PrivKey -out $CertPem -days $ValidityDays -subj $Subject

# Generate certificate in DER format (for MOK import)
Write-Color "Generating certificate (DER format for MOK)..."
openssl x509 -in $CertPem -outform DER -out $CertDer

# Display certificate info
Write-Color "`nCertificate information:"
openssl x509 -in $CertPem -text -noout | Select-Object -First 20

# Set permissions (readable by owner only for private key)
icacls $PrivKey /inheritance:r /grant:r "$env:USERNAME:(R)" | Out-Null
icacls $CertDer /inheritance:r /grant:r "$env:USERNAME:(R)" | Out-Null
icacls $CertPem /inheritance:r /grant:r "$env:USERNAME:(R)" | Out-Null

Write-Color "`nMOK key pair generated successfully!" -Color Green
Write-Color "Private key: $PrivKey"
Write-Color "Public key: $PubKey"
Write-Color "Certificate (PEM): $CertPem"
Write-Color "Certificate (DER): $CertDer"

Write-Color "`nTo enroll the key in UEFI Secure Boot:" -Color Yellow
Write-Color "  mokutil --import $CertDer"

Write-Color "`nTo sign a kernel module:" -Color Yellow
Write-Color "  scripts/sign-file sha256 $PrivKey $CertDer module.ko"

# Create helper script for signing
$SignScript = Join-Path $KeyDir "sign_module.ps1"
@"
#!/usr/bin/env pwsh
<#
.SYNOPSIS
    Sign kernel modules using MOK key
#>

param(
    [Parameter(Mandatory, ValueFromPipeline)]
    [string[]]$Modules
)

$KeyDir = "$PSScriptRoot"
$PrivKey = Join-Path $KeyDir "MOK.priv"
$Cert = Join-Path $KeyDir "MOK.der"

# Find sign-file tool
$SignTool = "C:\Program Files\Linux\scripts\sign-file.exe"
if (-not (Test-Path $SignTool)) {
    # Try WSL
    $SignTool = "wsl /usr/src/kernels/$(wsl uname -r)/scripts/sign-file"
    if (-not (Test-Path (Split-Path $SignTool))) {
        Write-Error "sign-file tool not found. Install kernel headers."
        exit 1
    }
}

foreach ($module in $Modules) {
    if (-not (Test-Path $module)) {
        Write-Warning "$module not found, skipping"
        continue
    }
    
    Write-Host "Signing $module..."
    & $SignTool sha256 $PrivKey $Cert $module
    Write-Host "Signed: $module"
}
"@ | Set-Content -Path $SignScript -Encoding UTF8

Write-Color "`nCreated helper script: $SignScript" -Color Green