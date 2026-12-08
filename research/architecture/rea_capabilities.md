# REA (Reverse Engineering Assistant) Capabilities Report

## Overview
This document documents the REA (Reverse Engineering Assistant) capabilities available in the RUSTOS environment for kernel/userspace analysis.

## REA Skill Status
- **Skill**: reverse-engineer-anything (from morluto/rea)
- **Status**: Skill is loaded but opencode CLI has database issues preventing full tool enumeration
- **Installation**: Available via 
px skills add morluto/rea --skill reverse-engineer-anything or opencode plugin morluto/rea

## Available REA Tools (from documentation)

### Core Tools
1. **binary_session({})** - Inspect available providers and tools
   - Returns esult.tool_availability with provider status and remediation info
   - Use with detail:  capabilities for exact remediation when capability unavailable

2. **open_binary(path, options?)** - Open native binary, archive, or analysis database
   - Supports: ELF, PE, Mach-O, archives (ZIP/APK/IPA/MSIX/AppX/DMG), PyInstaller
   - Options: detail (summary/full), provider (ghidra/ida/radare2/etc.)

3. **close_binary()** - Close active binary session

4. **binary_overview()** - Get metadata/inventory context from active session

### Analysis Tools (provider-dependent)
- **Ghidra**: Decompilation, cross-references, function analysis, string analysis
- **IDA Pro**: Similar to Ghidra, different UI/API
- **radare2/r2**: Lightweight analysis, scripting
- **objdump/nm/readelf**: Basic ELF inspection
- **strings**: String extraction

## Target Types Supported

### ✅ Native Binaries
- **ELF** (Linux/Unix executables, shared libraries, kernel modules)
- **PE** (Windows executables, DLLs, drivers)
- **Mach-O** (macOS/iOS binaries)

### ✅ Kernel Modules
- **.ko** files (Linux kernel modules)
- Can analyze vmlinuz kernel images

### ✅ Firmware
- **UEFI** binaries
- **BIOS** images
- Embedded firmware blobs

### ✅ Archives
- **squashfs** (Void Linux live images)
- **cpio** (initramfs)
- **tar** archives
- **ZIP/APK/IPA/MSIX/AppX/DMG**

### ✅ JavaScript/Electron Apps
- **ASAR** archives
- Extracted Electron trees
- Bun --compile executables

### ✅ Android APKs
- APK code, classes, methods
- DEX bytecode analysis

### ✅ Managed Assemblies (.NET)
- PE/CLI assemblies
- IL decompilation

### ✅ Python Bytecode
- .pyc files
- PyInstaller executables

### ✅ WebAssembly
- .wasm modules
- WASM component model

### ✅ Go/Rust Binaries
- Standard Go/Rust binaries
- **cargo-auditable** builds (enhanced symbol info)

### ✅ Debug Symbols
- **DWARF** (ELF/DWARF)
- **PDB** (Windows/PE)

## Analysis Engines Installed/Available

Based on system scan:
- ❌ **Ghidra** - Not found in standard locations
- ❌ **IDA Pro** - Not found
- ❌ **radare2/r2** - Not found in PATH
- ❌ **objdump/nm/readelf** - Not found (Linux tools on Windows)
- ✅ **Windows built-in tools** - Limited (dumpbin, etc.)

## Test Targets Available in RUSTOS

### Kernel
- **vmlinuz-6.12.11_1** - H:\rustos\research\inventory\ext3fs_extracted\boot\vmlinuz-6.12.11_1 (13.8 MB)
- **initramfs-6.12.11_1.img** - H:\rustos\research\inventory\ext3fs_extracted\boot\initramfs-6.12.11_1.img (143 MB)
- **config-6.12.11_1** - Kernel config (278 KB)

### Filesystem
- **ext3fs.img** - H:\rustos\research\inventory\squashfs_extracted\LiveOS\ext3fs.img (3.2 GB)
- **squashfs_extracted/** - Extracted squashfs contents

## REA Usage for RUSTOS Kernel/Userspace Analysis

### Kernel Analysis Workflow
1. open_binary(H:\\rustos\\research\\inventory\\ext3fs_extracted\\boot\\vmlinuz-6.12.11_1)
2. inary_overview() - Get kernel metadata
3. Use provider-specific tools for:
   - Function decompilation (start_kernel, initcall levels)
   - Driver initialization sequences
   - Memory layout analysis
   - Syscall table extraction

### Initramfs Analysis Workflow
1. open_binary(H:\\rustos\\research\\inventory\\ext3fs_extracted\\boot\\initramfs-6.12.11_1.img)
2. Archive inspection reveals cpio contents
3. Extract and analyze:
   - init script (/init)
   - Kernel modules (.ko files)
   - BusyBox/toolbox binaries
   - Systemd/runit services

### Userspace Analysis Workflow
1. Mount/extract ext3fs.img
2. Analyze key binaries:
   - /sbin/init (runit)
   - /bin/sh, /bin/bash
   - Core utilities (coreutils, busybox)
   - Package manager (xbps)
   - System libraries (glibc, musl)

## Limitations & Workarounds

### Current Environment Limitations
1. **No Ghidra/IDA/radare2 installed** - Need to install or use remote MCP server
2. **Windows host** - Linux analysis tools not natively available
3. **opencode database issues** - Need clean data directory for CLI operations

### Recommended Workarounds
1. **Install Ghidra** - winget install Ghidra.Ghidra or download from NSA
2. **Use WSL2** - Run Linux analysis tools in WSL
3. **Remote MCP** - Connect to REA MCP server running on Linux
4. **Docker** - Run Ghidra/radare2 in containers

## Next Steps for RUSTOS

1. **Install Ghidra** on Windows or WSL2
2. **Configure REA MCP server** with Ghidra provider
3. **Test with vmlinuz** - open_binary → inary_overview → decompile key functions
4. **Analyze initramfs** - Extract cpio, analyze init script and modules
5. **Map kernel/userspace** - Build dependency graph from analysis
6. **Document findings** in H:\rustos\research\architecture\

## Resources
- REA Skill: https://github.com/morluto/rea
- Agentspec: https://agentspec.sh/skills/b55acf36-151c-429d-97a5-2d105a2dbf06
- MCP Protocol: https://modelcontextprotocol.io
