# Makefile for {{name}} (Go)
# rustOS build system

PROJECT = {{name}}
VERSION = {{version}}
PREFIX = /usr/local
DESTDIR =

# Build flags
GO = go
GOFLAGS = -buildvcs=false
LDFLAGS = -ldflags="-s -w -X main.Version=$(VERSION) -X main.GitCommit=$(shell git rev-parse --short HEAD 2>/dev/null || echo unknown) -X main.BuildDate=$(shell date -u +%Y-%m-%dT%H:%M:%SZ)"

.PHONY: all build test clean install uninstall dist xbps-template

all: build

build:
	$(GO) build $(GOFLAGS) $(LDFLAGS) -o $(PROJECT) .

test:
	$(GO) test $(GOFLAGS) -v ./...

test-coverage:
	$(GO) test $(GOFLAGS) -coverprofile=coverage.out ./...
	$(GO) tool cover -html=coverage.out

lint:
	$(GO) vet ./...
	@which golangci-lint >/dev/null 2>&1 && golangci-lint run || echo "golangci-lint not installed"

fmt:
	$(GO) fmt ./...

clean:
	rm -f $(PROJECT) coverage.out

install: build
	install -d $(DESTDIR)$(PREFIX)/bin
	install -m 755 $(PROJECT) $(DESTDIR)$(PREFIX)/bin/

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/$(PROJECT)

dist: clean
	git archive --format=tar.gz --prefix=$(PROJECT)-$(VERSION)/ -o $(PROJECT)-$(VERSION).tar.gz HEAD

# XBPS integration
xbps-template:
	@echo "Generating XBPS template..."
	@mkdir -p xbps
	@cat > xbps/$(PROJECT).template << 'EOF'
# XBPS Template for $(PROJECT)
pkgname=$(PROJECT)
version=$(VERSION)
revision=1
archs="x86_64 aarch64"
build_style="go"
configure_args=""
make_build_args=""
make_install_args=""
hostmakedepends="go"
makedepends=""
depends="glibc"
short_desc="{{description}}"
maintainer="rustOS Team <team@rustos.org>"
license="MIT"
homepage="https://github.com/rustos/$(PROJECT)"
distfiles="https://github.com/rustos/$(PROJECT)/archive/refs/tags/v$(VERSION).tar.gz"
checksum="sha256:SKIP"
EOF