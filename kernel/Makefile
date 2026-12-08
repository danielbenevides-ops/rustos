# Rust-for-Linux Kernel Development - Root Makefile
# Provides unified build interface for all kernel module development tasks

# ============================================================================
# Configuration
# ============================================================================

# Kernel source directory
KERNEL_SRC ?= /lib/modules/$(shell uname -r)/build
KERNEL_OUT ?= $(KERNEL_SRC)

# Architecture (x86_64, arm64, aarch64, riscv64, riscv)
ARCH ?= $(shell uname -m | sed 's/x86_64/x86_64/; s/aarch64/arm64/; s/riscv64/riscv/')

# Cross compilation prefix
CROSS_COMPILE ?=

# Rust toolchain
RUSTUP ?= rustup
CARGO ?= cargo

# Build mode
BUILD_MODE ?= kbuild

# Project directories
TEMPLATES_DIR := templates
SRC_DIR := src
BUILD_DIR := build
DIST_DIR := dist
TESTING_DIR := testing
SIGNING_DIR := signing
DEBUGGING_DIR := debugging
CROSS_DIR := cross

# Module names from templates
MODULES := $(shell find $(TEMPLATES_DIR) -maxdepth 1 -mindepth 1 -type d | xargs -n1 basename)

# Architecture mappings
KERNEL_ARCH_x86_64 := x86
KERNEL_ARCH_arm64 := arm64
KERNEL_ARCH_aarch64 := arm64
KERNEL_ARCH_riscv64 := riscv
KERNEL_ARCH_riscv := riscv

KERNEL_ARCH := $(KERNEL_ARCH_$(ARCH))

RUST_TARGET_x86_64 := x86_64-unknown-linux-gnu
RUST_TARGET_arm64 := aarch64-unknown-linux-gnu
RUST_TARGET_aarch64 := aarch64-unknown-linux-gnu
RUST_TARGET_riscv64 := riscv64gc-unknown-linux-gnu
RUST_TARGET_riscv := riscv64gc-unknown-linux-gnu

RUST_TARGET := $(RUST_TARGET_$(ARCH))

# Kernel version
KERNEL_VERSION := $(shell $(MAKE) -C $(KERNEL_SRC) kernelversion 2>/dev/null || echo "unknown")
KERNEL_RELEASE := $(shell $(MAKE) -C $(KERNEL_SRC) kernelrelease 2>/dev/null || echo "unknown")

# ============================================================================
# Compiler Flags
# ============================================================================

RUSTC_KERNEL_FLAGS := \
	--edition=2021 \
	-C panic=abort \
	-C opt-level=1 \
	-C debuginfo=2 \
	-C target-feature=+crt-static \
	-C link-arg=-Tkernel.ld \
	-C link-arg=-nostdlib \
	-C link-arg=-zmax-page-size=4096 \
	-C link-arg=-zcommon-page-size=4096 \
	-Z panic_abort_tests \
	--cfg=kernel_module \
	--cfg=target_arch="$(KERNEL_ARCH)" \
	--cfg=target_os="linux"

ifeq ($(ARCH),x86_64)
	RUSTC_KERNEL_FLAGS += --target=x86_64-unknown-linux-gnu -C target-cpu=x86-64
	LINKER_SCRIPT := kernel.ld
endif
ifeq ($(ARCH),aarch64)
	RUSTC_KERNEL_FLAGS += --target=aarch64-unknown-linux-gnu -C target-cpu=generic
	LINKER_SCRIPT := kernel_aarch64.ld
endif
ifeq ($(ARCH),arm64)
	RUSTC_KERNEL_FLAGS += --target=aarch64-unknown-linux-gnu -C target-cpu=generic
	LINKER_SCRIPT := kernel_aarch64.ld
endif
ifeq ($(ARCH),riscv64)
	RUSTC_KERNEL_FLAGS += --target=riscv64gc-unknown-linux-gnu -C target-cpu=generic
	LINKER_SCRIPT := kernel_riscv64.ld
endif
ifeq ($(ARCH),riscv)
	RUSTC_KERNEL_FLAGS += --target=riscv64gc-unknown-linux-gnu -C target-cpu=generic
	LINKER_SCRIPT := kernel_riscv64.ld
endif

CARGO_FLAGS := \
	--target=$(RUST_TARGET) \
	-Z build-std=core,alloc \
	-Z build-std-features=panic_immediate_abort

# ============================================================================
# Main Targets
# ============================================================================

.PHONY: all build clean test check lint fmt help info setup-deps kernel-check
.PHONY: kbuild-all cargo-all cross-build sign dist install
.PHONY: bindings qemu-x86_64 qemu-arm64 qemu-riscv64
.PHONY: ci ci-check ci-test ci-build

# Default target
all: build

# Build all modules (kbuild + cargo)
build: kernel-check
ifeq ($(BUILD_MODE),kbuild)
	$(MAKE) kbuild-all
else ifeq ($(BUILD_MODE),cargo)
	$(MAKE) cargo-all
else
	$(MAKE) kbuild-all cargo-all
endif

# Build using kernel's kbuild system
kbuild-all: $(addprefix kbuild-,$(MODULES))

kbuild-%: kernel-check
	@echo "Building $* with kbuild..."
	$(MAKE) -C $(KERNEL_SRC) M=$(CURDIR)/$(TEMPLATES_DIR)/$* \
		ARCH=$(ARCH) \
		CROSS_COMPILE=$(CROSS_COMPILE) \
		RUSTC="rustc" \
		RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" \
		modules

# Build using Cargo
cargo-all: $(addprefix cargo-,$(MODULES))

cargo-%: kernel-check
	@echo "Building $* with Cargo..."
	cd $(TEMPLATES_DIR)/$* && \
	RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" \
	$(CARGO) build $(CARGO_FLAGS) --manifest-path=Cargo.toml

# ============================================================================
# Development Helpers
# ============================================================================

kernel-check:
	@if [ ! -f $(KERNEL_SRC)/Makefile ]; then \
		echo "Error: Kernel source not found at $(KERNEL_SRC)"; \
		echo "Set KERNEL_SRC environment variable"; \
		exit 1; \
	fi
	@echo "Kernel: $(KERNEL_VERSION) ($(KERNEL_RELEASE))"
	@echo "Arch: $(ARCH) -> $(KERNEL_ARCH)"
	@echo "Rust target: $(RUST_TARGET)"

setup-deps:
	@echo "Setting up Rust-for-Linux development environment..."
	$(RUSTUP) target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu
	$(RUSTUP) component add rust-src llvm-tools-preview
	$(CARGO) install bindgen-cli --locked
	@echo "Install kernel headers for your distribution:"
	@echo "  Ubuntu/Debian: apt install linux-headers-$(shell uname -r)"
	@echo "  Fedora: dnf install kernel-devel-$(shell uname -r)"
	@echo "  Arch: pacman -S linux-headers"

info:
	@echo "Rust-for-Linux Kernel Development Setup"
	@echo "========================================"
	@echo "Kernel source: $(KERNEL_SRC)"
	@echo "Kernel output: $(KERNEL_OUT)"
	@echo "Kernel version: $(KERNEL_VERSION)"
	@echo "Kernel release: $(KERNEL_RELEASE)"
	@echo "Architecture: $(ARCH) ($(KERNEL_ARCH))"
	@echo "Rust target: $(RUST_TARGET)"
	@echo "Cross compile: $(CROSS_COMPILE)"
	@echo "Build mode: $(BUILD_MODE)"
	@echo "Modules: $(MODULES)"
	@echo ""
	@echo "Available targets:"
	@echo "  make build          - Build all modules (kbuild + cargo)"
	@echo "  make kbuild-all     - Build with kbuild only"
	@echo "  make cargo-all      - Build with Cargo only"
	@echo "  make test           - Run tests"
	@echo "  make check          - Run cargo check + clippy"
	@echo "  make lint           - Run clippy with strict warnings"
	@echo "  make fmt            - Format code"
	@echo "  make bindings       - Generate bindgen bindings"
	@echo "  make cross-build    - Cross-compile for all architectures"
	@echo "  make sign           - Sign modules"
	@echo "  make dist           - Create distribution package"
	@echo "  make install        - Install modules"
	@echo "  make clean          - Clean all build artifacts"
	@echo "  make setup-deps     - Install dependencies"
	@echo "  make info           - Show this information"
	@echo "  make qemu-x86_64    - Run QEMU x86_64 with GDB"
	@echo "  make qemu-arm64     - Run QEMU ARM64 with GDB"
	@echo "  make qemu-riscv64   - Run QEMU RISC-V with GDB"
	@echo "  make ci             - Run CI pipeline locally"

help: info

# ============================================================================
# Testing
# ============================================================================

test: kernel-check
	$(MAKE) kbuild-test
	$(MAKE) cargo-test

kbuild-test:
	@echo "Running kernel self-tests..."
	$(MAKE) -C $(KERNEL_SRC) M=$(CURDIR)/$(TESTING_DIR) \
		ARCH=$(ARCH) CROSS_COMPILE=$(CROSS_COMPILE) modules

cargo-test:
	@for mod in $(MODULES); do \
		echo "Testing $$mod (cargo)..."; \
		cd $(TEMPLATES_DIR)/$$mod && \
		RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" \
		$(CARGO) test $(CARGO_FLAGS) --manifest-path=Cargo.toml; \
	done

kselftest:
	@echo "Running kselftests..."
	./testing/kselftest_runner.sh --kernel-src $(KERNEL_SRC) --arch $(ARCH) --run all

# ============================================================================
# Code Quality
# ============================================================================

check: cargo-check clippy-check fmt-check

cargo-check:
	@for mod in $(MODULES); do \
		echo "Checking $$mod..."; \
		cd $(TEMPLATES_DIR)/$$mod && \
		RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" \
		$(CARGO) check $(CARGO_FLAGS) --manifest-path=Cargo.toml; \
	done

clippy-check:
	@for mod in $(MODULES); do \
		echo "Clippy $$mod..."; \
		cd $(TEMPLATES_DIR)/$$mod && \
		RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" \
		$(CARGO) clippy $(CARGO_FLAGS) --manifest-path=Cargo.toml -- -D warnings; \
	done

fmt-check:
	@for mod in $(MODULES); do \
		echo "Formatting $$mod..."; \
		cd $(TEMPLATES_DIR)/$$mod && $(CARGO) fmt --check; \
	done

fmt:
	@for mod in $(MODULES); do \
		echo "Formatting $$mod..."; \
		cd $(TEMPLATES_DIR)/$$mod && $(CARGO) fmt; \
	done

lint: clippy-check

# ============================================================================
# Bindgen
# ============================================================================

bindings: kernel-check
	@for mod in $(MODULES); do \
		echo "Generating bindings for $$mod..."; \
		cd $(TEMPLATES_DIR)/$$mod && python3 ../../bindgen/generate_bindings.py \
			--kernel-src $(KERNEL_SRC) \
			--kernel-out $(KERNEL_OUT) \
			--arch $(ARCH) \
			--cross-compile $(CROSS_COMPILE) \
			--output src/bindings.rs; \
	done

# ============================================================================
# Cross-Compilation
# ============================================================================

cross-build: cross-x86_64 cross-arm64 cross-riscv64

cross-x86_64:
	$(MAKE) ARCH=x86_64 CROSS_COMPILE= BUILD_MODE=kbuild build

cross-arm64:
	$(MAKE) ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- BUILD_MODE=kbuild build

cross-riscv64:
	$(MAKE) ARCH=riscv64 CROSS_COMPILE=riscv64-linux-gnu- BUILD_MODE=kbuild build

# Cross-compile with Cargo
cross-cargo:
	$(MAKE) ARCH=x86_64 CROSS_COMPILE= BUILD_MODE=cargo cargo-all
	$(MAKE) ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- BUILD_MODE=cargo cargo-all
	$(MAKE) ARCH=riscv64 CROSS_COMPILE=riscv64-linux-gnu- BUILD_MODE=cargo cargo-all

# ============================================================================
# Module Signing
# ============================================================================

sign: sign-modules

sign-modules:
	@for mod in $(MODULES); do \
		ko=$(CURDIR)/$(TEMPLATES_DIR)/$$mod/*.ko; \
		if [ -f $$ko ]; then \
			echo "Signing $$ko..."; \
			$(MAKE) -C $(SIGNING_DIR) sign-module MODULE=$$ko; \
		fi; \
	done

sign-generate-keys:
	$(MAKE) -C $(SIGNING_DIR) generate-keys

sign-enroll-mok:
	$(MAKE) -C $(SIGNING_DIR) enroll-mok

# ============================================================================
# Packaging
# ============================================================================

dist: clean build sign
	mkdir -p $(DIST_DIR)
	@for mod in $(MODULES); do \
		cp $(TEMPLATES_DIR)/$$mod/*.ko $(DIST_DIR)/ 2>/dev/null || true; \
	done
	tar -czf $(DIST_DIR)/rust-kernel-modules-$(KERNEL_RELEASE)-$(ARCH).tar.gz -C $(DIST_DIR) .

# ============================================================================
# Install
# ============================================================================

install: kernel-check
ifeq ($(BUILD_MODE),kbuild)
	$(MAKE) kbuild-install
else
	$(MAKE) cargo-install
endif

kbuild-install:
	$(MAKE) -C $(KERNEL_SRC) M=$(CURDIR)/$(TEMPLATES_DIR)/$(MODULE) \
		ARCH=$(ARCH) \
		CROSS_COMPILE=$(CROSS_COMPILE) \
		modules_install

cargo-install:
	@echo "Cargo install not directly supported for kernel modules"
	@echo "Use 'make kbuild-install' or manually copy .ko files"

# ============================================================================
# Clean
# ============================================================================

clean:
	$(MAKE) kbuild-clean
	$(MAKE) cargo-clean
	rm -rf $(BUILD_DIR) target $(DIST_DIR)

kbuild-clean:
	@for mod in $(MODULES); do \
		echo "Cleaning $$mod (kbuild)..."; \
		$(MAKE) -C $(KERNEL_SRC) M=$(CURDIR)/$(TEMPLATES_DIR)/$$mod \
			ARCH=$(ARCH) clean; \
	done

cargo-clean:
	@for mod in $(MODULES); do \
		echo "Cleaning $$mod (cargo)..."; \
		cd $(TEMPLATES_DIR)/$$mod && $(CARGO) clean; \
	done

# ============================================================================
# Debug/QEMU Targets
# ============================================================================

qemu-x86_64:
	@$(DEBUGGING_DIR)/qemu_debug.sh --arch x86_64 --kernel-src $(KERNEL_SRC)

qemu-arm64:
	@$(DEBUGGING_DIR)/qemu_debug.sh --arch arm64 --kernel-src $(KERNEL_SRC)

qemu-riscv64:
	@$(DEBUGGING_DIR)/qemu_debug.sh --arch riscv64 --kernel-src $(KERNEL_SRC)

kgdb-setup:
	@$(DEBUGGING_DIR)/kgdb_setup.sh --kernel-src $(KERNEL_SRC) --enable-kgdb

kgdb-script:
	@$(DEBUGGING_DIR)/kgdb_setup.sh --kernel-src $(KERNEL_SRC) --gen-gdb-script $(MODULE).ko

# ============================================================================
# CI Pipeline
# ============================================================================

ci: ci-check ci-test ci-build

ci-check:
	$(MAKE) check

ci-test:
	$(MAKE) test

ci-build:
	$(MAKE) cross-build

ci-bindgen:
	$(MAKE) ARCH=x86_64 bindings
	$(MAKE) ARCH=arm64 bindings
	$(MAKE) ARCH=riscv64 bindings

# ============================================================================
# Source Module Builds (src/ directory)
# ============================================================================

src-modules := driver fs net char

src-build: $(addprefix src-build-,$(src-modules))

src-build-%: kernel-check
	@echo "Building src/$* with Cargo..."
	cd $(SRC_DIR)/$* && \
	RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" \
	$(CARGO) build $(CARGO_FLAGS) --manifest-path=Cargo.toml

src-test: $(addprefix src-test-,$(src-modules))

src-test-%:
	@echo "Testing src/$*..."
	cd $(SRC_DIR)/$* && \
	RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" \
	$(CARGO) test $(CARGO_FLAGS) --manifest-path=Cargo.toml

src-check: $(addprefix src-check-,$(src-modules))

src-check-%:
	@echo "Checking src/$*..."
	cd $(SRC_DIR)/$* && \
	RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" \
	$(CARGO) check $(CARGO_FLAGS) --manifest-path=Cargo.toml

# ============================================================================
# Default
# ============================================================================

.DEFAULT_GOAL := help