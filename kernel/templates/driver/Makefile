# Kbuild Makefile for Rust kernel driver template
# This integrates with the kernel's build system (kbuild)

obj-$(CONFIG_RUST_DRIVER_TEMPLATE) += rust_driver_template.o

# Rust module target
rust_driver_template-y := src/lib.o

# Kernel build flags for Rust modules
ccflags-y += -I$(src)/include
ccflags-y += -I$(srctree)/rust
ccflags-y += -I$(srctree)/rust/kernel
ccflags-y += -I$(srctree)/rust/kernel/sync
ccflags-y += -I$(srctree)/rust/kernel/types
ccflags-y += -I$(srctree)/rust/kernel/macros

# Rust-specific flags
RUSTC_FLAGS := \
    --edition=2021 \
    -C panic=abort \
    -C opt-level=1 \
    -C debuginfo=2 \
    -C target-feature=+crt-static \
    -C link-arg=-T$(src)/kernel.ld \
    -C link-arg=-nostdlib \
    -C link-arg=-zmax-page-size=4096 \
    -C link-arg=-zcommon-page-size=4096 \
    -Z panic_abort_tests \
    --cfg=kernel_module

# Architecture-specific flags
ifeq ($(ARCH),x86_64)
    RUSTC_FLAGS += --target=x86_64-unknown-linux-gnu
    RUSTC_FLAGS += -C target-cpu=x86-64
endif

ifeq ($(ARCH),arm64)
    RUSTC_FLAGS += --target=aarch64-unknown-linux-gnu
    RUSTC_FLAGS += -C target-cpu=generic
endif

ifeq ($(ARCH),riscv)
    RUSTC_FLAGS += --target=riscv64gc-unknown-linux-gnu
    RUSTC_FLAGS += -C target-cpu=generic
endif

# Feature flags
ifeq ($(CONFIG_RUST_DRIVER_TEMPLATE_ALLOC),y)
    RUSTC_FLAGS += --cfg=feature=\"alloc\"
endif

# Export Rust flags for kbuild
export RUSTC_FLAGS

# Cargo-based build (alternative to kbuild)
# Use this for out-of-tree development
CARGO_TARGET_DIR := $(shell pwd)/target
CARGO_BUILD := cargo build --target=$(RUST_TARGET) --manifest-path=$(src)/Cargo.toml

# Module installation
mod_install_dir := $(MODLIB)/kernel/drivers/rust

# Phony targets
.PHONY: all clean cargo-build cargo-test cargo-check

all: modules

modules:
	$(MAKE) -C $(KERNEL_SRC) M=$(PWD) modules

modules_install:
	$(MAKE) -C $(KERNEL_SRC) M=$(PWD) modules_install

clean:
	$(MAKE) -C $(KERNEL_SRC) M=$(PWD) clean
	rm -rf $(CARGO_TARGET_DIR)

# Cargo-based targets for development
cargo-build:
	RUSTFLAGS="$(RUSTC_FLAGS)" $(CARGO_BUILD)

cargo-test:
	RUSTFLAGS="$(RUSTC_FLAGS)" cargo test --target=$(RUST_TARGET) --manifest-path=$(src)/Cargo.toml

cargo-check:
	RUSTFLAGS="$(RUSTC_FLAGS)" cargo check --target=$(RUST_TARGET) --manifest-path=$(src)/Cargo.toml

# Generate bindings
bindings:
	cd $(src) && cargo build --target=$(RUST_TARGET) -p bindgen-cli 2>/dev/null || true
	cd $(src) && bindgen wrapper.h \
		--rust-target=nightly \
		--generate=rust \
		--no-layout-tests \
		--size-t-is-usize \
		--allowlist-function=".*" \
		--allowlist-type=".*" \
		--allowlist-var=".*" \
		--blocklist-type="__.*" \
		--blocklist-function="__.*" \
		--blocklist-var="__.*" \
		-o src/bindings.rs

# Help target
help:
	@echo "Rust Driver Template - Build Targets:"
	@echo "  make modules          - Build kernel module via kbuild"
	@echo "  make modules_install  - Install kernel module"
	@echo "  make clean            - Clean build artifacts"
	@echo "  make cargo-build      - Build with Cargo (out-of-tree)"
	@echo "  make cargo-test       - Run tests with Cargo"
	@echo "  make cargo-check      - Check with Cargo"
	@echo "  make bindings         - Regenerate bindgen bindings"
	@echo ""
	@echo "Environment variables:"
	@echo "  KERNEL_SRC  - Kernel source directory (default: /lib/modules/\$$(uname -r)/build)"
	@echo "  ARCH        - Target architecture (x86_64, arm64, riscv)"
	@echo "  CROSS_COMPILE - Cross-compiler prefix"
	@echo "  RUST_TARGET - Rust target triple"