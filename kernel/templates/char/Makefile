# Character Device Template Makefile
# Builds the Rust character device module using kbuild

KERNEL_DIR ?= /lib/modules/$(shell uname -r)/build
ARCH ?= $(shell uname -m | sed 's/x86_64/x86_64/; s/aarch64/arm64/; s/riscv64/riscv/')
CROSS_COMPILE ?=

MODULE_NAME := rust_char_template

# Kernel build flags
KBUILD_CFLAGS := -Wno-error
LLVM := 1

# Rust flags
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
	--cfg=target_arch="$(shell echo $(ARCH) | sed 's/x86_64/x86/; s/aarch64/arm64/; s/riscv64/riscv/')" \
	--cfg=target_os="linux"

.PHONY: all clean install modules modules_install check help

all: modules

modules:
	$(MAKE) -C $(KERNEL_DIR) M=$(CURDIR) \
		ARCH=$(ARCH) \
		CROSS_COMPILE=$(CROSS_COMPILE) \
		KBUILD_CFLAGS="$(KBUILD_CFLAGS)" \
		LLVM=$(LLVM) \
		RUSTC="rustc" \
		RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" \
		modules

install: modules
	$(MAKE) -C $(KERNEL_DIR) M=$(CURDIR) \
		ARCH=$(ARCH) \
		CROSS_COMPILE=$(CROSS_COMPILE) \
		modules_install

clean:
	$(MAKE) -C $(KERNEL_DIR) M=$(CURDIR) \
		ARCH=$(ARCH) \
		CROSS_COMPILE=$(CROSS_COMPILE) \
		clean
	rm -f *.ko *.mod.c *.mod.o *.o .*.cmd Module.symvers modules.order
	rm -rf .tmp_versions

check:
	$(MAKE) -C $(KERNEL_DIR) M=$(CURDIR) \
		ARCH=$(ARCH) \
		CROSS_COMPILE=$(CROSS_COMPILE) \
		KBUILD_CFLAGS="$(KBUILD_CFLAGS)" \
		LLVM=$(LLVM) \
		CHECK=1 \
		C=2 \
		modules

# Cargo build (alternative)
cargo-build:
	RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" cargo build \
		--target=$(shell echo $(ARCH) | sed 's/x86_64/x86_64-unknown-linux-gnu/; s/arm64/aarch64-unknown-linux-gnu/; s/aarch64/aarch64-unknown-linux-gnu/; s/riscv64/riscv64gc-unknown-linux-gnu/; s/riscv/riscv64gc-unknown-linux-gnu/') \
		-Z build-std=core,alloc \
		-Z build-std-features=panic_immediate_abort \
		--manifest-path=Cargo.toml

cargo-test:
	RUSTFLAGS="$(RUSTC_KERNEL_FLAGS)" cargo test \
		--target=$(shell echo $(ARCH) | sed 's/x86_64/x86_64-unknown-linux-gnu/; s/arm64/aarch64-unknown-linux-gnu/; s/aarch64/aarch64-unknown-linux-gnu/; s/riscv64/riscv64gc-unknown-linux-gnu/; s/riscv/riscv64gc-unknown-linux-gnu/') \
		-Z build-std=core,alloc \
		-Z build-std-features=panic_immediate_abort \
		--manifest-path=Cargo.toml

help:
	@echo "Character Device Template Makefile"
	@echo ""
	@echo "Targets:"
	@echo "  make modules       - Build kernel module (kbuild)"
	@echo "  make install       - Install module"
	@echo "  make clean         - Clean build artifacts"
	@echo "  make check         - Run static analysis"
	@echo "  make cargo-build   - Build with Cargo"
	@echo "  make cargo-test    - Test with Cargo"
	@echo ""
	@echo "Variables:"
	@echo "  KERNEL_DIR    - Kernel source (default: /lib/modules/.../build)"
	@echo "  ARCH          - Architecture (default: native)"
	@echo "  CROSS_COMPILE - Cross compiler prefix"