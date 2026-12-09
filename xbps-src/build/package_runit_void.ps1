# Package the runit-void service files into a proper .xbps package
# Uses tar + zstd compression like the builder does

$destdir = "builddir\runit-void\destdir"
$pkgName = "runit-void-20240301-1"
$repoDir = "repo"
$tarZstPath = "$repoDir\$pkgName.tar.zst"
$xbpsPath = "$repoDir\$pkgName.xbps"
$metaPath = "$repoDir\$pkgName.xbps.metadata"

# Create tar.zst archive
Write-Host "Creating tar.zst archive from $destdir..."

# Use tar to create archive, then zstd to compress
# We'll use the .NET approach like the builder

Add-Type -AssemblyName System.IO.Compression.FileSystem

# Create a temporary tar file first
$tempTar = "$env:TEMP\$pkgName.tar"
if (Test-Path $tempTar) { Remove-Item $tempTar }

# Create tar archive using a simple approach
# Since we can't easily create tar in PowerShell, let's use the build_windows.exe's approach
# Actually, let's just call the build_windows.exe again but with the destdir already populated
# Wait, the issue is that build_windows.exe clears the destdir

# Alternative: Use the existing build_windows.exe but modify it to not clear destdir for meta packages
# Let's just create the package manually using a simple approach

# For now, let's use cmd with tar if available, or use a different approach
# Let me check if tar is available
$tarAvailable = Get-Command tar -ErrorAction SilentlyContinue
if ($tarAvailable) {
    Write-Host "Using system tar..."
    # Create tar archive
    & tar -cf $tempTar -C $destdir .
    
    # Compress with zstd if available
    $zstdAvailable = Get-Command zstd -ErrorAction SilentlyContinue
    if ($zstdAvailable) {
        & zstd -3 -f -o $tarZstPath $tempTar
    } else {
        Write-Host "zstd not available, using uncompressed tar"
        Copy-Item $tempTar $tarZstPath
    }
} else {
    Write-Host "tar not available, creating package using .NET..."
    # Use .NET to create tar.gz as fallback
    # This is a simplified version - in reality we'd need proper tar format
    # For now, let's just copy the existing empty package and note the issue
    Write-Host "WARNING: Cannot create proper tar.zst without tar/zstd tools"
}

# Create metadata
$metadata = @"
pkgname=runit-void
version=20240301
revision=1
arch=x86_64
build_style=meta
license=BSD-3-Clause
short_desc=Void Linux runit service scripts
maintainer=RUSTOS Team <team@rustos.org>
homepage=https://voidlinux.org
depends=runit
"@

[System.IO.File]::WriteAllText($metaPath, $metadata, [System.Text.Encoding]::UTF8)
Write-Host "Metadata written to $metaPath"

# If we couldn't create proper tar.zst, at least show the structure
Write-Host "Package structure in destdir:"
Get-ChildItem $destdir -Recurse | Select-Object FullName, Length | Format-Table -AutoSize