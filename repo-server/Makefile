.PHONY: build test run clean install uninstall docker-build docker-run docker-stop lint fmt check

# Variables
CARGO = cargo
BINARY = repo-server
TARGET_DIR = target/release
CONFIG = config.toml

# Default target
all: build

# Build release binary
build:
	$(CARGO) build --release

# Build debug binary
build-debug:
	$(CARGO) build

# Run tests
test:
	$(CARGO) test --all-features

# Run with cargo
run:
	$(CARGO) run --release -- --config $(CONFIG)

# Run with debug logging
run-debug:
	RUST_LOG=debug $(CARGO) run -- --config $(CONFIG)

# Generate default config
gen-config:
	$(CARGO) run --release -- --generate-config $(CONFIG)

# Initialize database
init-db:
	$(CARGO) run --release -- --init-db --config $(CONFIG)

# Migrate database
migrate:
	$(CARGO) run --release -- --migrate --config $(CONFIG)

# Lint code
lint:
	$(CARGO) clippy --all-targets --all-features -- -D warnings

# Format code
fmt:
	$(CARGO) fmt --all

# Check code (fmt + clippy)
check: fmt lint

# Clean build artifacts
clean:
	$(CARGO) clean
	rm -rf $(TARGET_DIR)

# Install binary to /usr/local/bin
install: build
	sudo cp $(TARGET_DIR)/$(BINARY) /usr/local/bin/
	sudo mkdir -p /etc/repo-server
	sudo cp $(CONFIG) /etc/repo-server/
	sudo mkdir -p /var/lib/repo-server/packages
	sudo mkdir -p /var/lib/repo-server/repodata
	sudo mkdir -p /var/lib/repo-server/gpg
	sudo mkdir -p /var/log/repo-server

# Install runit service
install-runit: install
	sudo ./runit/install.sh

# Install systemd service
install-systemd: install
	sudo cp repo-server.service /etc/systemd/system/
	sudo systemctl daemon-reload
	sudo systemctl enable repo-server
	sudo systemctl start repo-server

# Uninstall
uninstall:
	sudo rm -f /usr/local/bin/$(BINARY)
	sudo rm -f /etc/systemd/system/repo-server.service
	sudo systemctl daemon-reload

# Docker build
docker-build:
	docker build -t rustos/repo-server:latest .

# Docker run
docker-run:
	docker-compose up -d

# Docker stop
docker-stop:
	docker-compose down

# Docker logs
docker-logs:
	docker-compose logs -f repo-server

# Development: watch for changes and rebuild
watch:
	cargo watch -x "run --release -- --config $(CONFIG)"

# Development: run with auto-reload
dev:
	RUST_LOG=debug cargo watch -x "run -- --config $(CONFIG)"

# Generate documentation
doc:
	$(CARGO) doc --all-features --no-deps --open

# Audit dependencies
audit:
	cargo audit

# Update dependencies
update:
	$(CARGO) update

# Show outdated dependencies
outdated:
	cargo outdated

# Benchmark
bench:
	$(CARGO) bench

# Cross-compile for different targets
cross-build:
	cross build --release --target x86_64-unknown-linux-musl
	cross build --release --target aarch64-unknown-linux-musl

# Package release
package: build
	mkdir -p release
	cp $(TARGET_DIR)/$(BINARY) release/
	cp $(CONFIG) release/
	cp -r runit release/
	tar -czf release/$(BINARY)-$(shell git describe --tags --always).tar.gz -C release .
	rm -rf release/$(BINARY) release/$(CONFIG) release/runit

# Help
help:
	@echo "Available targets:"
	@echo "  build         - Build release binary"
	@echo "  build-debug   - Build debug binary"
	@echo "  test          - Run tests"
	@echo "  run           - Run server with cargo"
	@echo "  run-debug     - Run with debug logging"
	@echo "  gen-config    - Generate default config.toml"
	@echo "  init-db       - Initialize database"
	@echo "  migrate       - Run database migrations"
	@echo "  lint          - Run clippy lints"
	@echo "  fmt           - Format code"
	@echo "  check         - Run fmt and lint"
	@echo "  clean         - Clean build artifacts"
	@echo "  install       - Install binary and config"
	@echo "  install-runit - Install as runit service"
	@echo "  install-systemd - Install as systemd service"
	@echo "  uninstall     - Uninstall binary and service"
	@echo "  docker-build  - Build Docker image"
	@echo "  docker-run    - Run with docker-compose"
	@echo "  docker-stop   - Stop docker-compose"
	@echo "  docker-logs   - View docker logs"
	@echo "  watch         - Watch for changes and rebuild"
	@echo "  dev           - Development mode with auto-reload"
	@echo "  doc           - Generate documentation"
	@echo "  audit         - Audit dependencies"
	@echo "  update        - Update dependencies"
	@echo "  outdated      - Show outdated dependencies"
	@echo "  bench         - Run benchmarks"
	@echo "  cross-build   - Cross-compile for multiple targets"
	@echo "  package       - Create release package"
	@echo "  help          - Show this help"