# Makefile for initramfs-rust

.PHONY: help build test lint fmt check docs clean install release cross windows profile

# Default target
help:
	@echo "initramfs-rust - Initramfs Generator"
	@echo ""
	@echo "Targets:"
	@echo "  build       - Build debug binary"
	@echo "  release     - Build release binary"
	@echo "  test        - Run all tests"
	@echo "  lint        - Run clippy and fmt checks"
	@echo "  fmt         - Format code with rustfmt"
	@echo "  check       - Check code compiles (no build)"
	@echo "  docs        - Generate documentation"
	@echo "  clean       - Clean build artifacts"
	@echo "  install     - Install binary to ~/.cargo/bin"
	@echo "  cross       - Cross-compile for Linux musl targets"
	@echo "  windows     - Build for Windows"
	@echo "  profile     - Generate default profile"
	@echo "  demo        - Build demo initramfs with minimal profile"
	@echo "  help        - Show this help"

# Build targets
build:
	cargo build --all-targets --all-features

release:
	cargo build --release --all-features

# Testing
test:
	cargo test --all-targets --all-features

test-integration:
	cargo test --test integration_test --all-features

# Linting
lint:
	cargo fmt --all -- --check
	cargo clippy --all-targets --all-features -- -D warnings

fmt:
	cargo fmt --all

check:
	cargo check --all-targets --all-features

# Documentation
docs:
	cargo doc --all-features --no-deps --document-private-items

# Clean
clean:
	cargo clean
	rm -rf release/ test-output/

# Installation
install:
	cargo install --path . --all-features

# Cross-compilation
cross:
	rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
	cargo build --target x86_64-unknown-linux-musl --all-features --release
	cargo build --target aarch64-unknown-linux-musl --all-features --release

# Windows build
windows:
	rustup target add x86_64-pc-windows-msvc
	cargo build --target x86_64-pc-windows-msvc --all-features --release

# Profile generation
profile:
	cargo run --bin initramfs-gen -- gen-profile -o profile.toml

# Demo build
demo:
	@mkdir -p demo-output
	cargo run --bin initramfs-gen -- build minimal -o demo-output/initramfs-minimal.img --no-compress
	@echo "Demo initramfs created: demo-output/initramfs-minimal.img"

# Development helpers
dev-setup:
	rustup component add rustfmt clippy rust-src rust-analyzer
	rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-msvc
	cargo install cargo-audit cargo-outdated cargo-machete pre-commit
	pre-commit install

update-deps:
	cargo update
	cargo audit
	cargo outdated || true

# Benchmarks
bench:
	cargo bench --all-features

# Release preparation
prepare-release: lint test cross
	@echo "Ready for release!"

# CI simulation
ci: lint test cross audit
	@echo "All CI checks passed!"