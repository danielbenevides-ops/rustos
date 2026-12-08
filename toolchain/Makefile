# RustOS Cross-Compilation Toolchain Makefile
# Provides convenient targets for building and testing

# Configuration
TOOLCHAIN_ROOT := $(CURDIR)
SCRIPTS_DIR := $(TOOLCHAIN_ROOT)/scripts
BUILD_DIR := $(TOOLCHAIN_ROOT)/build
INSTALL_DIR := $(TOOLCHAIN_ROOT)/install

# Targets
TARGETS := x86_64 aarch64 riscv64 ppc64le s390x
STAGES := musl llvm gcc rust sysroot qemu cargo pkgconfig cmake ci

# Default parallel jobs
JOBS ?= $(shell nproc 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 4)

# Colors
RED := \033[0;31m
GREEN := \033[0;32m
YELLOW := \033[1;33m
BLUE := \033[0;34m
NC := \033[0m

# Default target
.PHONY: all
all: build-all

# Help target
.PHONY: help
help:
	@echo "RustOS Cross-Compilation Toolchain"
	@echo "=================================="
	@echo ""
	@echo "Build targets:"
	@echo "  make build-all           - Build everything for all targets"
	@echo "  make build-<target>      - Build everything for specific target"
	@echo "  make stage-<stage>       - Build specific stage for all targets"
	@echo "  make stage-<stage>-<target> - Build specific stage for target"
	@echo ""
	@echo "Available targets: $(TARGETS)"
	@echo "Available stages: $(STAGES)"
	@echo ""
	@echo "Test targets:"
	@echo "  make test                - Run all tests"
	@echo "  make test-<target>       - Test specific target"
	@echo ""
	@echo "Utility targets:"
	@echo "  make clean               - Clean build directories"
	@echo "  make distclean           - Clean everything including install"
	@echo "  make env-<target>        - Print environment for target"
	@echo "  make docker-build        - Build using Docker"
	@echo "  make docker-test         - Test using Docker"
	@echo ""
	@echo "Variables:"
	@echo "  JOBS=$(JOBS) - Parallel jobs (default: auto-detect)"

# Build all targets, all stages
.PHONY: build-all
build-all:
	@echo "$(BLUE)Building all targets...$(NC)"
	@for target in $(TARGETS); do \
		echo "$(BLUE)Building $$target...$(NC)"; \
		$(SCRIPTS_DIR)/build-toolchain.sh $$target all; \
	done

# Build specific target (all stages)
.PHONY: build-%
build-%:
	@target=$*; \
	if echo "$(TARGETS)" | grep -qw "$$target"; then \
		echo "$(BLUE)Building $$target...$(NC)"; \
		$(SCRIPTS_DIR)/build-toolchain.sh $$target all; \
	else \
		echo "$(RED)Error: Unknown target '$$target'$(NC)"; \
		echo "Available targets: $(TARGETS)"; \
		exit 1; \
	fi

# Build specific stage for all targets
.PHONY: stage-%
stage-%:
	@stage=$*; \
	if echo "$(STAGES)" | grep -qw "$$stage"; then \
		echo "$(BLUE)Building stage $$stage for all targets...$(NC)"; \
		for target in $(TARGETS); do \
			echo "$(BLUE)  -> $$target...$(NC)"; \
			$(SCRIPTS_DIR)/build-toolchain.sh $$target $$stage; \
		done; \
	else \
		echo "$(RED)Error: Unknown stage '$$stage'$(NC)"; \
		echo "Available stages: $(STAGES)"; \
		exit 1; \
	fi

# Build specific stage for specific target
.PHONY: stage-%-%
stage-%-%:
	@stage=$(word 1,$(subst -, ,$*)); \
	target=$(word 2,$(subst -, ,$*)); \
	if echo "$(STAGES)" | grep -qw "$$stage" && echo "$(TARGETS)" | grep -qw "$$target"; then \
		echo "$(BLUE)Building $$stage for $$target...$(NC)"; \
		$(SCRIPTS_DIR)/build-toolchain.sh $$target $$stage; \
	else \
		echo "$(RED)Error: Unknown stage '$$stage' or target '$$target'$(NC)"; \
		exit 1; \
	fi

# Test all targets
.PHONY: test
test:
	@echo "$(BLUE)Running tests for all targets...$(NC)"
	@$(SCRIPTS_DIR)/test-toolchain.sh

# Test specific target
.PHONY: test-%
test-%:
	@target=$*; \
	if echo "$(TARGETS)" | grep -qw "$$target"; then \
		echo "$(BLUE)Testing $$target...$(NC)"; \
		source $(SCRIPTS_DIR)/setup-env.sh $$target && \
		echo 'int main() { return 0; }' | $$CC -x c - -o /tmp/test_$$target && \
		qemu-$$target /tmp/test_$$target && \
		rm -f /tmp/test_$$target && \
		echo "$(GREEN)Test passed for $$target$(NC)"; \
	else \
		echo "$(RED)Error: Unknown target '$$target'$(NC)"; \
		exit 1; \
	fi

# Print environment for target
.PHONY: env-%
env-%:
	@target=$*; \
	if echo "$(TARGETS)" | grep -qw "$$target"; then \
		source $(SCRIPTS_DIR)/setup-env.sh $$target && \
		echo "RUSTOS_TARGET=$$RUSTOS_TARGET"; \
		echo "RUSTOS_TRIPLE=$$RUSTOS_TRIPLE"; \
		echo "RUSTOS_GCC_TRIPLE=$$RUSTOS_GCC_TRIPLE"; \
		echo "RUSTOS_LLVM_TRIPLE=$$RUSTOS_LLVM_TRIPLE"; \
		echo "RUSTOS_QEMU_ARCH=$$RUSTOS_QEMU_ARCH"; \
		echo "SYSROOT_DIR=$$SYSROOT_DIR"; \
		echo "CC=$$CC"; \
		echo "CXX=$$CXX"; \
		echo "AR=$$AR"; \
		echo "PKG_CONFIG_PATH=$$PKG_CONFIG_PATH"; \
		echo "PKG_CONFIG_LIBDIR=$$PKG_CONFIG_LIBDIR"; \
		echo "PKG_CONFIG_SYSROOT_DIR=$$PKG_CONFIG_SYSROOT_DIR"; \
	else \
		echo "$(RED)Error: Unknown target '$$target'$(NC)"; \
		exit 1; \
	fi

# Clean build directories
.PHONY: clean
clean:
	@echo "$(YELLOW)Cleaning build directories...$(NC)"
	@rm -rf $(BUILD_DIR)
	@rm -rf $(TOOLCHAIN_ROOT)/musl-cross/output
	@echo "$(GREEN)Clean complete$(NC)"

# Clean everything including install
.PHONY: distclean
distclean: clean
	@echo "$(YELLOW)Cleaning install directory...$(NC)"
	@rm -rf $(INSTALL_DIR)
	@rm -rf $(TOOLCHAIN_ROOT)/src
	@echo "$(GREEN)Distclean complete$(NC)"

# Docker build
.PHONY: docker-build
docker-build:
	@echo "$(BLUE)Building with Docker...$(NC)"
	@docker-compose build build-all

# Docker test
.PHONY: docker-test
docker-test:
	@echo "$(BLUE)Testing with Docker...$(NC)"
	@docker-compose run --rm build-all ./scripts/test-toolchain.sh

# Quick build (musl + gcc + sysroot only)
.PHONY: quick
quick:
	@echo "$(BLUE)Quick build (musl, gcc, sysroot)...$(NC)"
	@for target in $(TARGETS); do \
		echo "$(BLUE)Building $$target...$(NC)"; \
		$(SCRIPTS_DIR)/build-toolchain.sh $$target musl,gcc,sysroot; \
	done

# Install Cargo config globally
.PHONY: install-cargo-config
install-cargo-config:
	@echo "$(BLUE)Installing Cargo config globally...$(NC)"
	@mkdir -p ~/.cargo
	@cp $(TOOLCHAIN_ROOT)/cargo/config.toml ~/.cargo/config.toml
	@echo "$(GREEN)Cargo config installed to ~/.cargo/config.toml$(NC)"

# Verify toolchain installation
.PHONY: verify
verify:
	@echo "$(BLUE)Verifying toolchain installation...$(NC)"
	@for target in $(TARGETS); do \
		echo "Checking $$target..."; \
		if [ -d "$(INSTALL_DIR)/sysroot/$$target" ]; then \
			echo "  $(GREEN)✓ Sysroot$(NC)"; \
		else \
			echo "  $(RED)✗ Sysroot missing$(NC)"; \
		fi; \
		if [ -f "$(TOOLCHAIN_ROOT)/cmake/toolchain-$$target.cmake" ]; then \
			echo "  $(GREEN)✓ CMake toolchain$(NC)"; \
		else \
			echo "  $(RED)✗ CMake toolchain missing$(NC)"; \
		fi; \
		if [ -f "$(TOOLCHAIN_ROOT)/pkgconfig/pkg-config-$$target.sh" ]; then \
			echo "  $(GREEN)✓ pkg-config wrapper$(NC)"; \
		else \
			echo "  $(RED)✗ pkg-config wrapper missing$(NC)"; \
		fi; \
	done

# Create release package
.PHONY: package
package:
	@echo "$(BLUE)Creating release package...$(NC)"
	@cd $(TOOLCHAIN_ROOT) && \
	tar -czf rustos-toolchain-$(shell date +%Y%m%d).tar.gz \
		install/ cargo/ cmake/ pkgconfig/ scripts/ targets/ config.toml README.md
	@echo "$(GREEN)Package created: rustos-toolchain-$(shell date +%Y%m%d).tar.gz$(NC)"

# Show toolchain info
.PHONY: info
info:
	@echo "$(BLUE)RustOS Cross-Compilation Toolchain Info$(NC)"
	@echo "========================================="
	@echo "Root: $(TOOLCHAIN_ROOT)"
	@echo "Build dir: $(BUILD_DIR)"
	@echo "Install dir: $(INSTALL_DIR)"
	@echo "Targets: $(TARGETS)"
	@echo "Stages: $(STAGES)"
	@echo "Jobs: $(JOBS)"
	@echo ""
	@echo "Installed toolchains:"
	@ls -la $(INSTALL_DIR)/ 2>/dev/null | grep ^d | awk '{print "  " $$9}' || echo "  (none)"
	@echo ""
	@echo "Available sysroots:"
	@ls -la $(INSTALL_DIR)/sysroot/ 2>/dev/null | grep ^d | awk '{print "  " $$9}' || echo "  (none)"

# Ensure scripts are executable
.PHONY: fix-perms
fix-perms:
	@chmod +x $(SCRIPTS_DIR)/*.sh
	@chmod +x $(TOOLCHAIN_ROOT)/pkgconfig/*.sh
	@echo "$(GREEN)Permissions fixed$(NC)"