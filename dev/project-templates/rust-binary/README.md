# {{name}}

{{description}}

## Features

- Written in Rust for safety and performance
- Follows rustOS development guidelines
- Includes XBPS package template for easy distribution

## Installation

### From Source

```bash
cargo install --git https://github.com/rustos/{{name}}
```

### From XBPS Repository (rustOS)

```bash
xbps-install {{name}}
```

## Usage

```bash
{{name}} --help
```

## Development

### Prerequisites

- Rust 1.75+ (install via `rustup`)
- `cargo` and `rustfmt`
- `clippy` for linting

### Building

```bash
# Debug build
cargo build

# Release build
cargo build --release

# Run tests
cargo test

# Run benchmarks
cargo bench

# Check formatting
cargo fmt --all -- --check

# Run clippy
cargo clippy --workspace --all-targets -- -D warnings
```

### XBPS Package Building

```bash
# Install xbps-src
git clone https://github.com/void-linux/void-packages.git
cd void-packages
./xbps-src binary-bootstrap

# Build package
cp xbps/template void-packages/srcpkgs/{{name}}/template
cd void-packages
./xbps-src pkg {{name}}
```

## Project Structure

```
{{name}}/
├── Cargo.toml          # Package manifest
├── Cargo.lock          # Lock file
├── src/
│   └── main.rs         # Main entry point
├── tests/              # Integration tests
├── benches/            # Benchmarks
├── xbps/
│   └── template        # XBPS package template
├── .github/
│   └── workflows/      # CI/CD workflows
└── README.md           # This file
```

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests and linting
5. Submit a pull request

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

## Code of Conduct

This project follows the [Rust Code of Conduct](https://www.rust-lang.org/policies/code-of-conduct).