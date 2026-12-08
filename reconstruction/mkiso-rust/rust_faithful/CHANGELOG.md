# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Initial Rust implementation of mkiso.sh
- TOML-based configuration with profiles (base, base-minimal, lxde, xfce)
- Parallel package installation using rayon
- Memory-safe filesystem operations
- Progress reporting with indicatif
- Cross-platform support (Linux, Windows, macOS)
- ISO9660 + UDF hybrid image creation
- GRUB2 BIOS and UEFI bootloader support
- Initramfs generation (dracut replacement in Rust)
- GPG signing support
- SHA256/SHA512 checksum generation
- Profile management (list, show, validate)
- Configuration validation
- Default configuration generation

### Changed
- N/A (initial release)

### Deprecated
- N/A (initial release)

### Removed
- N/A (initial release)

### Fixed
- N/A (initial release)

### Security
- N/A (initial release)