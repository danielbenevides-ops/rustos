# Module Signing Makefile
# Integrates with kernel build system for automated signing

# Signing configuration
SIGN_KEY_DIR ?= $(CURDIR)/keys
SIGN_PRIVATE_KEY ?= $(SIGN_KEY_DIR)/signing_key.pem
SIGN_CERT ?= $(SIGN_KEY_DIR)/signing_cert.pem
SIGN_CERT_DER ?= $(SIGN_KEY_DIR)/signing_cert.der

# Module to sign (can be overridden)
MODULE ?=

# Kernel scripts
KERNEL_SRC ?= /lib/modules/$(shell uname -r)/build
KMODSIGN := $(KERNEL_SRC)/scripts/sign-file

# Default target
.PHONY: all sign sign-module verify enroll-mok generate-keys clean help

all: sign

# Sign all modules in the project
sign:
	@echo "Signing all kernel modules..."
	@find $(CURDIR)/../templates -name "*.ko" -type f | while read ko; do \
		echo "Signing $$ko..."; \
		$(MAKE) sign-module MODULE=$$ko; \
	done

# Sign a specific module
sign-module:
	@if [ -z "$(MODULE)" ]; then \
		echo "Error: MODULE not specified"; \
		echo "Usage: make sign-module MODULE=path/to/module.ko"; \
		exit 1; \
	fi
	@if [ ! -f "$(MODULE)" ]; then \
		echo "Error: Module not found: $(MODULE)"; \
		exit 1; \
	fi
	@if [ ! -f "$(SIGN_PRIVATE_KEY)" ] || [ ! -f "$(SIGN_CERT)" ]; then \
		echo "Error: Signing keys not found"; \
		echo "Run 'make generate-keys' first"; \
		exit 1; \
	fi
	@echo "Signing $(MODULE)..."
	$(KMODSIGN) sha512 $(SIGN_PRIVATE_KEY) $(SIGN_CERT) $(MODULE)
	@echo "Verifying signature..."
	$(KMODSIGN) -v $(MODULE)

# Verify module signature
verify:
	@if [ -z "$(MODULE)" ]; then \
		echo "Error: MODULE not specified"; \
		exit 1; \
	fi
	$(KMODSIGN) -v $(MODULE)

# Enroll MOK key
enroll-mok:
	@if [ ! -f "$(SIGN_CERT_DER)" ]; then \
		echo "Error: DER certificate not found: $(SIGN_CERT_DER)"; \
		echo "Run 'make generate-keys' first"; \
		exit 1; \
	fi
	mokutil --import $(SIGN_CERT_DER)
	@echo "Reboot and complete enrollment in MOK manager"

# Generate signing keys
generate-keys:
	@$(CURDIR)/generate_keys.sh --key-dir $(SIGN_KEY_DIR)

# Clean generated keys
clean:
	rm -rf $(SIGN_KEY_DIR)

# Show help
help:
	@echo "Module Signing Makefile"
	@echo "======================"
	@echo ""
	@echo "Targets:"
	@echo "  make sign              - Sign all modules in templates/"
	@echo "  make sign-module MODULE=path/to/module.ko  - Sign specific module"
	@echo "  make verify MODULE=path/to/module.ko       - Verify module signature"
	@echo "  make enroll-mok        - Enroll MOK key for Secure Boot"
	@echo "  make generate-keys     - Generate new signing keys"
	@echo "  make clean             - Remove generated keys"
	@echo ""
	@echo "Variables:"
	@echo "  SIGN_KEY_DIR      - Key directory (default: $(SIGN_KEY_DIR))"
	@echo "  MODULE            - Module to sign/verify"
	@echo "  KERNEL_SRC        - Kernel source (default: /lib/modules/.../build)"