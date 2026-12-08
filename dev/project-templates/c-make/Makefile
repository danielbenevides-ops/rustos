# Makefile for {{name}}
# rustOS build system

PROJECT = {{name}}
VERSION = {{version}}
PREFIX = /usr/local
DESTDIR =

CC = cc
CFLAGS = -std=c11 -Wall -Wextra -Wpedantic -Werror -O2 -fPIC
LDFLAGS = -shared
CPPFLAGS = -Iinclude

# pkg-config
PKG_CONFIG = pkg-config
GLIB_CFLAGS := $(shell $(PKG_CONFIG) --cflags glib-2.0)
GLIB_LIBS := $(shell $(PKG_CONFIG) --libs glib-2.0)

CFLAGS += $(GLIB_CFLAGS)
LDLIBS += $(GLIB_LIBS)

# Sources
SRCS = $(wildcard src/*.c)
OBJS = $(SRCS:.c=.o)
HEADERS = $(wildcard include/*.h)

# Targets
LIB = lib$(PROJECT).so.$(VERSION)
LIB_SONAME = lib$(PROJECT).so.$(shell echo $(VERSION) | cut -d. -f1)
BIN = $(PROJECT)

.PHONY: all clean install uninstall test check dist xbps-template

all: $(LIB) $(BIN)

$(LIB): $(OBJS)
	$(CC) $(LDFLAGS) -Wl,-soname,$(LIB_SONAME) -o $@ $^ $(LDLIBS)

$(BIN): src/main.o $(LIB)
	$(CC) -o $@ $< -L. -l$(PROJECT) $(LDLIBS)

%.o: %.c $(HEADERS)
	$(CC) $(CFLAGS) $(CPPFLAGS) -c -o $@ $<

install: all
	install -d $(DESTDIR)$(PREFIX)/lib
	install -d $(DESTDIR)$(PREFIX)/include
	install -d $(DESTDIR)$(PREFIX)/bin
	install -m 755 $(LIB) $(DESTDIR)$(PREFIX)/lib/
	ln -sf $(LIB) $(DESTDIR)$(PREFIX)/lib/$(LIB_SONAME)
	ln -sf $(LIB_SONAME) $(DESTDIR)$(PREFIX)/lib/lib$(PROJECT).so
	install -m 644 $(HEADERS) $(DESTDIR)$(PREFIX)/include/
	install -m 755 $(BIN) $(DESTDIR)$(PREFIX)/bin/

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/lib/$(LIB)
	rm -f $(DESTDIR)$(PREFIX)/lib/$(LIB_SONAME)
	rm -f $(DESTDIR)$(PREFIX)/lib/lib$(PROJECT).so
	rm -f $(DESTDIR)$(PREFIX)/include/$(PROJECT).h
	rm -f $(DESTDIR)$(PREFIX)/bin/$(BIN)

clean:
	rm -f $(OBJS) $(LIB) $(BIN)

test: all
	@echo "Running tests..."
	@./$(BIN) --test

check: test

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
build_style="make"
configure_args=""
make_build_args=""
make_install_args="DESTDIR=\$${DESTDIR} PREFIX=/usr"
hostmakedepends="pkgconf"
makedepends="glib-devel"
depends="glib"
short_desc="{{description}}"
maintainer="rustOS Team <team@rustos.org>"
license="MIT"
homepage="https://github.com/rustos/$(PROJECT)"
distfiles="https://github.com/rustos/$(PROJECT)/archive/refs/tags/v$(VERSION).tar.gz"
checksum="sha256:SKIP"
EOF