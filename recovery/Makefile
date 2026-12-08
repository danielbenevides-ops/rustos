# RustOS Recovery Toolkit Makefile

VERSION := 1.0.0
BUILD_DIR := /tmp/rustos-recovery-build
OUTPUT_DIR := iso
SCRIPTS_DIR := scripts
ANSIBLE_DIR := ansible
PROFILE_DIR := profiles

.PHONY: all build clean test install scripts ansible iso lint help

all: build

help:
	@echo "RustOS Recovery Toolkit Build System"
	@echo ""
	@echo "Targets:"
	@echo "  make build       - Build recovery ISO"
	@echo "  make scripts     - Install scripts to system"
	@echo "  make ansible     - Install ansible playbooks"
	@echo "  make test        - Run tests"
	@echo "  make lint        - Lint scripts"
	@echo "  make clean       - Clean build artifacts"
	@echo "  make install     - Install to system (/usr/local/bin)"
	@echo ""

build: scripts ansible
	@echo "Building RustOS Recovery ISO v$(VERSION)..."
	@./build-recovery-iso.sh

scripts:
	@echo "Validating scripts..."
	@for script in $(SCRIPTS_DIR)/*.sh; do \
		bash -n $$script || exit 1; \
	done
	@echo "All scripts valid"

ansible:
	@echo "Validating ansible playbooks..."
	@for playbook in $(ANSIBLE_DIR)/*.yml; do \
		ansible-playbook --syntax-check $$playbook || exit 1; \
	done
	@echo "All playbooks valid"

test:
	@echo "Running tests..."
	@./test-recovery.sh

lint:
	@echo "Linting scripts..."
	@shellcheck $(SCRIPTS_DIR)/*.sh 2>/dev/null || echo "shellcheck not installed"
	@ansible-lint $(ANSIBLE_DIR)/*.yml 2>/dev/null || echo "ansible-lint not installed"

clean:
	@echo "Cleaning..."
	@rm -rf $(BUILD_DIR)
	@rm -rf $(OUTPUT_DIR)/*.iso
	@echo "Clean complete"

install: scripts
	@echo "Installing recovery tools to /usr/local/bin..."
	@for script in $(SCRIPTS_DIR)/*.sh; do \
		install -m 755 $$script /usr/local/bin/$$(basename $$script .sh); \
	done
	@echo "Installation complete"

uninstall:
	@echo "Uninstalling recovery tools..."
	@for script in $(SCRIPTS_DIR)/*.sh; do \
		rm -f /usr/local/bin/$$(basename $$script .sh); \
	done
	@echo "Uninstall complete"

# Development targets
dev-build: clean build

dev-test: test lint

# ISO targets
iso-only:
	@./build-recovery-iso.sh

iso-clean:
	@rm -rf $(OUTPUT_DIR)/*.iso

# Quick targets
quick-fix-boot:
	@./scripts/quick-recovery.sh fix-boot $(DISK) $(PART)

quick-fix-fs:
	@./scripts/quick-recovery.sh fix-fs $(DEVICE)

quick-reset-pass:
	@./scripts/quick-recovery.sh reset-pass $(DEVICE) $(USER)

quick-backup-config:
	@./scripts/quick-recovery.sh backup-config $(DEST)

quick-full-recovery:
	@./scripts/quick-recovery.sh full-recovery $(DISK)

.PHONY: all build clean test install uninstall scripts ansible lint help dev-build dev-test iso-only iso-clean quick-fix-boot quick-fix-fs quick-reset-pass quick-backup-config quick-full-recovery