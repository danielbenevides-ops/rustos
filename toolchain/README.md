# RustOS Cross-Compilation Toolchain

A comprehensive cross-compilation toolchain for building RustOS targeting multiple architectures:
**x86_64, aarch64, riscv64, ppc64le, s390x**

## Features

- **musl-cross-make** - Lightweight musl-based toolchains
- **LLVM/Clang** - Modern compiler infrastructure with LLD, libc++, compiler-rt
- **GCC** - Full GNU toolchain with glibc (optional)
- **Rust** - Cross-compilation targets via rustup
- **Sysroots** - Complete headers, libraries, and CRT objects
- **QEMU** - User-mode and system-mode emulation for testing
- **CMake** - Cross-compilation toolchain files
- **pkg-config** - Cross-compilation wrapper
- **CI/CD** - GitHub Actions and GitLab CI pipelines

## Quick Start

### Prerequisites

- Windows with PowerShell 7+ (or Linux/macOS with pwsh)
- Git, wget/curl, tar, xz
- For building: make, cmake, ninja, python3, gcc/g++ (host)

### Build Everything

```powershell
# Build complete toolchain (takes several hours)
cd H:\rustos\toolchain\scripts
.\build_all.ps1 -Verbose
```

### Build Specific Components

```powershell
# Build only musl toolchains
.\build_musl_cross_make.ps1 -Targets x86_64,aarch64 -Verbose

# Build only LLVM/Clang
.\build_llvm_clang.ps1 -Verbose

# Setup only Rust targets
.\setup_rust_cross.ps1 -Verbose

# Generate only sysroots
.\generate_sysroot.ps1 -Targets x86_64,aarch64 -Verbose

# Build only QEMU
.\build_qemu.ps1 -Verbose

# Generate only CMake toolchains
cd ..\cmake
.\generate_cmake_toolchains.ps1 -Verbose
```

## Directory Structure

```
H:\rustos\toolchain\
├── config/
│   └── targets.toml          # Main configuration
├── scripts/
│   ├── build_all.ps1         # Master build script
│   ├── build_musl_cross_make.ps1
│   ├── build_llvm_clang.ps1
│   ├── build_gcc_cross.ps1
│   ├── setup_rust_cross.ps1
│   ├── generate_sysroot.ps1
│   └── build_qemu.ps1
├── toolchains/
│   ├── x86_64-linux-musl/    # musl toolchain
│   ├── aarch64-linux-musl/
│   ├── riscv64-linux-musl/
│   ├── powerpc64le-linux-musl/
│   ├── s390x-linux-musl/
│   ├── llvm/                 # LLVM/Clang
│   └── qemu/                 # QEMU binaries + wrappers
├── sysroots/
│   ├── x86_64-linux-musl/    # Complete sysroot
│   ├── aarch64-linux-musl/
│   ├── riscv64-linux-musl/
│   ├── powerpc64le-linux-musl/
│   └── s390x-linux-musl/
├── cmake/
│   ├── x86_64-linux-musl.cmake
│   ├── aarch64-linux-musl.cmake
│   ├── ...
│   ├── common.cmake
│   ├── host.cmake
│   └── modules/
├── cargo/
│   ├── config.toml           # Cargo cross-compilation config
│   └── targets/              # Target specification JSONs
├── pkg-config/
│   └── cross-pkg-config.ps1  # pkg-config wrapper
├── ci/
│   ├── github-actions.yml
│   └── gitlab-ci.yml
└── logs/                     # Build logs
```

## Usage

### Environment Setup

```powershell
# Add to your PATH
$env:PATH += ";H:\rustos\toolchain\cargo\bin"
$env:RUSTUP_HOME = "H:\rustos\toolchain\rustup"
$env:CARGO_HOME = "H:\rustos\toolchain\cargo"

# Or source the environment script
. H:\rustos\toolchain\cargo\env
```

### Cross-Compiling with Cargo

```bash
# Build for aarch64
cargo build --target aarch64-unknown-linux-musl --release

# Build for all targets
cargo build --target x86_64-unknown-linux-musl \
            --target aarch64-unknown-linux-musl \
            --target riscv64gc-unknown-linux-musl \
            --target powerpc64le-unknown-linux-musl \
            --target s390x-unknown-linux-musl \
            --release
```

### Cross-Compiling with CMake

```bash
# Configure for aarch64
cmake -DCMAKE_TOOLCHAIN_FILE=H:/rustos/toolchain/cmake/aarch64-linux-musl.cmake \
      -DCMAKE_BUILD_TYPE=Release \
      -B build_aarch64 .

# Build
cmake --build build_aarch64 --config Release
```

### Cross-Compiling with Make/GCC

```bash
# Set up environment
export TRIPLE=aarch64-linux-musl
export TOOLCHAIN=H:/rustos/toolchain/toolchains/$TRIPLE
export SYSROOT=H:/rustos/toolchain/sysroots/$TRIPLE
export CC=$TOOLCHAIN/bin/${TRIPLE}-gcc
export CXX=$TOOLCHAIN/bin/${TRIPLE}-g++
export AR=$TOOLCHAIN/bin/${TRIPLE}-ar
export STRIP=$TOOLCHAIN/bin/${TRIPLE}-strip

# Compile
$CC -static -o hello hello.c
$CXX -static -o hello hello.cpp
```

### Running Cross-Compiled Binaries with QEMU

```bash
# Using wrapper script (recommended)
H:/rustos/toolchain/toolchains/qemu/wrappers/qemu-aarch64-user ./hello

# Direct QEMU invocation
H:/rustos/toolchain/toolchains/qemu/bin/qemu-aarch64 \
  -L H:/rustos/toolchain/sysroots/aarch64-linux-musl \
  ./hello
```

### Using pkg-config

```bash
# Using wrapper
H:/rustos/toolchain/pkg-config/cross-pkg-config.ps1 -Target aarch64-linux-musl --cflags --libs pthread

# Or set up aliases
alias pkg-config-aarch64="H:/rustos/toolchain/pkg-config/cross-pkg-config.ps1 -Target aarch64-linux-musl"
pkg-config-aarch64 --cflags --libs libcurl
```

## Configuration

Edit `config/targets.toml` to customize:

- Target architectures and their properties
- Compiler versions and flags
- Build options (jobs, verbosity, etc.)
- Paths and directories

### Adding a New Target

1. Add target configuration to `targets.toml`
2. Run the build scripts with the new target name

## CI/CD Integration

### GitHub Actions

Copy `ci/github-actions.yml` to `.github/workflows/toolchain.yml`

### GitLab CI

Copy `ci/gitlab-ci.yml` to `.gitlab-ci.yml`

Both pipelines:
- Build all toolchains in parallel
- Generate sysroots
- Run cross-compilation tests
- Package and release artifacts

## Supported Targets

| Target | Triple | Rust Target | QEMU Arch | Kernel Arch |
|--------|--------|-------------|-----------|-------------|
| x86_64 | x86_64-linux-musl | x86_64-unknown-linux-musl | x86_64 | x86 |
| aarch64 | aarch64-linux-musl | aarch64-unknown-linux-musl | aarch64 | arm64 |
| riscv64 | riscv64-linux-musl | riscv64gc-unknown-linux-musl | riscv64 | riscv |
| ppc64le | powerpc64le-linux-musl | powerpc64le-unknown-linux-musl | ppc64le | powerpc |
| s390x | s390x-linux-musl | s390x-unknown-linux-musl | s390x | s390 |

## Toolchain Types

### musl (Default)
- Lightweight, static linking by default
- Fast build times
- Small binary sizes
- Good for embedded/kernel development

### GCC (glibc)
- Full GNU toolchain with glibc
- Dynamic linking support
- Complete POSIX compliance
- Larger binaries

### LLVM/Clang
- Modern optimizer
- Excellent diagnostics
- LLD linker (fast)
- libc++/libc++abi
- Sanitizers support

## Troubleshooting

### Build Failures

1. **Check logs**: `H:\rustos\toolchain\logs\`
2. **Increase verbosity**: Add `-Verbose` flag
3. **Clean rebuild**: Add `-Clean` flag
4. **Skip existing**: Use `-SkipExisting` to resume

### Common Issues

| Issue | Solution |
|-------|----------|
| Out of memory | Reduce `-Jobs` parameter |
| Missing dependencies | Install build dependencies (see prerequisites) |
| Permission errors | Run PowerShell as Administrator |
| Path too long | Enable long paths in Windows: `git config --system core.longpaths true` |

### QEMU Issues

```bash
# Test QEMU directly
H:/rustos/toolchain/toolchains/qemu/bin/qemu-x86_64 --version

# Check sysroot
ls H:/rustos/toolchain/sysroots/x86_64-linux-musl/usr/lib/
```

## License

This toolchain configuration is provided as-is for RustOS development.
Individual components (musl, LLVM, GCC, QEMU, Rust) have their own licenses.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make changes to scripts/configs
4. Test with `build_all.ps1`
5. Submit a pull request

## Support

- Check logs in `logs/` directory
- Open issues for build failures
- Refer to component documentation:
  - [musl-cross-make](https://github.com/richfelker/musl-cross-make)
  - [LLVM](https://llvm.org/docs/)
  - [Rust cross-compilation](https://doc.rust-lang.org/rustc/targets/index.html)
  - [QEMU](https://www.qemu.org/docs/master/)