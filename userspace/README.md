# rustos Userspace

This directory contains the userspace components for rustos, a modern Rust-based operating system.

## Structure

```
userspace/
├── Cargo.toml              # Workspace configuration
├── build.sh                # Build script
├── xbps-src-rust/          # xbps-src package builder for Rust packages
│   ├── xbps-rust.sh        # xbps-src wrapper script
│   └── templates/          # Package templates
│       ├── rustos-libc/
│       ├── rustos-coreutils/
│       ├── rustos-shell/
│       ├── rustos-init/
│       ├── rustos-login-tools/
│       ├── rustos-network-tools/
│       ├── rustos-compression/
│       ├── rustos-archive/
│       └── rustos-fs-tools/
├── libc/                   # musl libc bindings and build system
├── coreutils/              # Rust core utilities (uutils port)
├── shell/                  # Modern Rust shell (reedline-based)
├── init/                   # Rust init system
├── login-tools/            # Login utilities (login, passwd, su, sudo)
├── network-tools/          # Network utilities (ip, ss, ping, etc.)
├── compression/            # Compression tools (gzip, xz, zstd, bzip2, tar)
├── archive/                # Archive tools (cpio, ar)
├── fs-tools/               # Filesystem tools (mount, umount, fsck, etc.)
├── bin/                    # Essential binaries (symlinks)
├── sbin/                   # System binaries (symlinks)
├── etc/                    # Configuration files
├── lib/                    # Libraries
├── usr/
│   ├── bin/                # User binaries
│   ├── sbin/               # System binaries
│   └── lib/                # User libraries
```

## Components

### 1. libc (musl)
- **Location**: `libc/`
- **Description**: musl libc build system with Rust bindings
- **Features**: Static linking, cross-compilation support, minimal size
- **Build**: `cargo build --release`

### 2. coreutils (uutils port)
- **Location**: `coreutils/`
- **Description**: Rust implementation of GNU coreutils
- **Utilities**: 100+ commands (ls, cp, mv, cat, echo, etc.)
- **Features**: Feature-gated compilation, single binary with symlinks
- **Build**: `cargo build --release --features=default`

### 3. shell
- **Location**: `shell/`
- **Description**: Modern Rust shell with reedline-based line editing
- **Features**: Vi/Emacs modes, tab completion, job control, history
- **Build**: `cargo build --release`

### 4. init
- **Location**: `init/`
- **Description**: Rust init system with service supervision
- **Features**: Parallel startup, dependency resolution, socket activation
- **Build**: `cargo build --release`

### 5. login-tools
- **Location**: `login-tools/`
- **Description**: Login utilities (login, passwd, su, sudo)
- **Features**: PAM support, shadow passwords, sudoers
- **Build**: `cargo build --release`

### 6. network-tools
- **Location**: `network-tools/`
- **Description**: Network utilities using rtnetlink
- **Commands**: ip, ss, ping, netstat, route, arp, hostname
- **Features**: IPv4/IPv6, JSON output, VRF support
- **Build**: `cargo build --release`

### 7. compression
- **Location**: `compression/`
- **Description**: Compression utilities
- **Commands**: gzip, bzip2, xz, zstd, tar
- **Features**: Progress bars, multi-threading, streaming
- **Build**: `cargo build --release`

### 8. archive
- **Location**: `archive/`
- **Description**: Archive utilities
- **Commands**: cpio, ar
- **Build**: `cargo build --release`

### 9. fs-tools
- **Location**: `fs-tools/`
- **Description**: Filesystem management tools
- **Commands**: mount, umount, fsck, mkfs, blkid, lsblk, findmnt, df, du
- **Build**: `cargo build --release`

## Building

### Using cargo directly
```bash
# Build all packages
./build.sh build

# Build specific package
./build.sh build rustos-shell

# Run tests
./build.sh test

# Clean
./build.sh clean
```

### Using xbps-src (for packaging)
```bash
# Bootstrap
./xbps-src-rust/xbps-rust.sh bootstrap

# Build all packages
./xbps-src-rust/xbps-rust.sh build

# Build specific package
./xbps-src-rust/xbps-rust.sh build rustos-shell

# Install to masterdir
./xbps-src-rust/xbps-rust.sh install rustos-shell

# List available templates
./xbps-src-rust/xbps-rust.sh list
```

## Cross-compilation

All packages support cross-compilation via xbps-src:

```bash
# Set target architecture
export XBPS_TARGET_MACHINE=aarch64-linux-musl
export XBPS_CROSS_BUILD=yes

# Build
./build.sh build-xbps
```

Supported targets:
- x86_64-linux-musl
- aarch64-linux-musl
- riscv64-linux-musl
- i686-linux-musl
- arm-linux-musleabihf

## Package Templates

Each package has an xbps template in `xbps-src-rust/templates/<pkg>/template` with:
- Package metadata (name, version, description, license)
- Build dependencies
- Build/install scripts
- Cross-compilation support

## Development

### Adding a new utility to coreutils
1. Add feature flag in `coreutils/Cargo.toml`
2. Create module in `coreutils/src/cmd_<name>.rs`
3. Register in `coreutils/src/main.rs`
4. Add to default features list

### Adding a new network tool
1. Create module in `network-tools/src/`
2. Register in `network-tools/src/main.rs`
3. Add clap subcommand

## Testing

```bash
# Run all tests
cargo test --workspace

# Test specific package
cd coreutils && cargo test

# Test with specific features
cd coreutils && cargo test --features "ls,cp,mv"
```

## License

All components are licensed under MIT OR Apache-2.0 unless otherwise noted.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests: `./build.sh test`
5. Submit a pull request

## Design Principles

1. **Pure Rust where possible** - Minimize C dependencies
2. **Single binary with symlinks** - Reduce disk usage and complexity
3. **Feature-gated compilation** - Build only what you need
4. **Cross-platform** - Support multiple architectures
5. **Modern APIs** - Use async/await, proper error handling
6. **Standards compliance** - Follow POSIX where applicable