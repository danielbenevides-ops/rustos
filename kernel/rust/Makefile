# RustOS Kernel Module Makefile
# Builds Rust kernel modules using the kernel's build system

KERNEL_DIR ?= /h/rustos/linux
RUST_MODULES_DIR := $(CURDIR)
OUTPUT_DIR := /h/rustos/kernel/output

# Module names (without .rs extension)
RUST_MODULES := hello chardev advanced network filesystem graphics audio initramfs

# Kernel build flags
KBUILD_CFLAGS := -Wno-error
LLVM := 1

.PHONY: all clean install modules modules_install

all: modules

# Build all Rust modules
modules: $(addprefix $(KERNEL_DIR)/,$(addsuffix .ko,$(RUST_MODULES)))

# Pattern rule for building each module
$(KERNEL_DIR)/%.ko: $(RUST_MODULES_DIR)/%.rs
	@echo "Building Rust module: $*"
	$(MAKE) -C $(KERNEL_DIR) M=$(RUST_MODULES_DIR) \
		KBUILD_CFLAGS="$(KBUILD_CFLAGS)" \
		LLVM=$(LLVM) \
		$*.ko

# Build using cargo (alternative method)
cargo-build:
	@echo "Building with cargo..."
	cd $(RUST_MODULES_DIR) && \
	cargo build --target x86_64-unknown-linux-gnu \
		-Z build-std=core,alloc \
		-Z build-std-features=compiler-builtins-mem \
		--release

# Install modules to output directory
install: modules
	@mkdir -p $(OUTPUT_DIR)/lib/modules/$(shell uname -r)/extra/rustos
	@cp -f $(KERNEL_DIR)/*.ko $(OUTPUT_DIR)/lib/modules/$(shell uname -r)/extra/rustos/ 2>/dev/null || true
	@depmod -b $(OUTPUT_DIR) $(shell uname -r)

# Clean build artifacts
clean:
	$(MAKE) -C $(KERNEL_DIR) M=$(RUST_MODULES_DIR) clean
	rm -f *.ko *.mod.c *.mod.o *.o .*.cmd Module.symvers modules.order
	rm -rf .tmp_versions

# Check module source
check:
	$(MAKE) -C $(KERNEL_DIR) M=$(RUST_MODULES_DIR) \
		KBUILD_CFLAGS="$(KBUILD_CFLAGS)" \
		LLVM=$(LLVM) \
		CHECK=1 \
		C=2 \
		modules

# Generate module dependencies
depmod:
	depmod -b $(OUTPUT_DIR) $(shell uname -r)

# Help
help:
	@echo "RustOS Kernel Module Makefile"
	@echo ""
	@echo "Targets:"
	@echo "  all         - Build all modules (default)"
	@echo "  modules     - Build all Rust modules"
	@echo "  cargo-build - Build using cargo (experimental)"
	@echo "  install     - Install modules to output directory"
	@echo "  clean       - Clean build artifacts"
	@echo "  check       - Run static analysis"
	@echo "  depmod      - Generate module dependencies"
	@echo "  help        - Show this help"
	@echo ""
	@echo "Variables:"
	@echo "  KERNEL_DIR  - Kernel source directory (default: /h/rustos/linux)"
	@echo "  OUTPUT_DIR  - Output directory (default: /h/rustos/kernel/output)"
	@echo "  LLVM        - Use LLVM/Clang (default: 1)"

# Include kernel build system
-include $(KERNEL_DIR)/scripts/Makefile.build