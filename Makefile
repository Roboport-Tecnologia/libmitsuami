# libmitsuami with plain make, on Linux, the BSDs and macOS:
#   make [EXTRAS=0] [KDE=1]
#   make install [PREFIX=/usr/local] [DESTDIR=...]
# Cargo builds the library; this names it for C and installs it with its
# headers, its registry and a pkg-config file. Needs GNU make.

# Windows' make would name the library for Unix: CMake and Meson build it
# there.
ifeq ($(OS),Windows_NT)
$(error On Windows, build libmitsuami with CMake or Meson)
endif

PREFIX ?= /usr/local
LIBDIR ?= $(PREFIX)/lib
INCLUDEDIR ?= $(PREFIX)/include
DATADIR ?= $(PREFIX)/share
CARGO ?= cargo
PROFILE ?= release
INSTALL ?= install

VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
# The C API's major: a breaking release is a new major.
SOVERSION := $(firstword $(subst ., ,$(VERSION)))

FEATURES :=
# mitsuami-extras' widgets (MIMI_ROP_extras), unless EXTRAS=0.
EXTRAS ?= 1
ifeq ($(EXTRAS),1)
FEATURES += extras
endif
ifeq ($(KDE),1)
FEATURES += kde
endif
comma := ,
empty :=
space := $(empty) $(empty)

# CARGO_TARGET_DIR, not --target-dir: the build script finds the folder
# through `cargo metadata`, which can't see the flag.
CARGO_DIR ?= $(CURDIR)/target
BUILT := $(CARGO_DIR)/$(if $(filter dev,$(PROFILE)),debug,$(PROFILE))
STAGE ?= build

# Each link, as <name>:<what it points to>.
ifeq ($(shell uname -s),Darwin)
LIB := libmitsuami.$(SOVERSION).dylib
CARGO_LIB := libmitsuami.dylib
LINKS := libmitsuami.dylib:$(LIB)
else
LIB := libmitsuami.so.$(VERSION)
CARGO_LIB := libmitsuami.so
LINKS := libmitsuami.so.$(SOVERSION):$(LIB) libmitsuami.so:libmitsuami.so.$(SOVERSION)
endif
LINK_NAMES := $(foreach l,$(LINKS),$(firstword $(subst :, ,$(l))))
# $(call make_links,<folder>)
make_links = $(foreach l,$(LINKS),ln -sf $(lastword $(subst :, ,$(l))) $(1)/$(firstword $(subst :, ,$(l)));)

.PHONY: all cargo install uninstall clean FORCE

all: cargo $(STAGE)/mitsuami.pc $(STAGE)/mitsuami++.pc

# Cargo decides what's stale, so it runs every time.
cargo:
	CARGO_TARGET_DIR=$(CARGO_DIR) $(CARGO) build --profile $(PROFILE) \
		--no-default-features --features "$(subst $(space),$(comma),$(strip $(FEATURES)))"
	@mkdir -p $(STAGE)/lib $(STAGE)/include $(STAGE)/share/mitsuami
	cp -p $(BUILT)/$(CARGO_LIB) $(STAGE)/lib/$(LIB)
	$(call make_links,$(STAGE)/lib)
	rm -rf $(STAGE)/include/mitsuami $(STAGE)/share/mitsuami/registry
	cp -pR $(BUILT)/include/mitsuami $(STAGE)/include/
	cp -pR $(BUILT)/share/mitsuami/registry $(STAGE)/share/mitsuami/

# Written every time, so it has the PREFIX this run was given.
$(STAGE)/%.pc: %.pc.in FORCE
	@mkdir -p $(STAGE)
	sed -e 's|@prefix@|$(PREFIX)|' -e 's|@libdir@|$(LIBDIR)|' \
	    -e 's|@includedir@|$(INCLUDEDIR)|' -e 's|@datadir@|$(DATADIR)|' \
	    -e 's|@version@|$(VERSION)|' $< > $@

install: all
	$(INSTALL) -d $(DESTDIR)$(LIBDIR)/pkgconfig $(DESTDIR)$(INCLUDEDIR)/mitsuami \
		$(DESTDIR)$(DATADIR)/mitsuami/registry
	$(INSTALL) -m 755 $(STAGE)/lib/$(LIB) $(DESTDIR)$(LIBDIR)/$(LIB)
	$(call make_links,$(DESTDIR)$(LIBDIR))
	$(INSTALL) -m 644 $(STAGE)/include/mitsuami/* $(DESTDIR)$(INCLUDEDIR)/mitsuami/
	$(INSTALL) -m 644 $(STAGE)/share/mitsuami/registry/* $(DESTDIR)$(DATADIR)/mitsuami/registry/
	$(INSTALL) -m 644 $(STAGE)/mitsuami.pc $(STAGE)/mitsuami++.pc $(DESTDIR)$(LIBDIR)/pkgconfig/

uninstall:
	rm -f $(DESTDIR)$(LIBDIR)/$(LIB) $(addprefix $(DESTDIR)$(LIBDIR)/,$(LINK_NAMES))
	rm -rf $(DESTDIR)$(INCLUDEDIR)/mitsuami $(DESTDIR)$(DATADIR)/mitsuami
	rm -f $(DESTDIR)$(LIBDIR)/pkgconfig/mitsuami.pc $(DESTDIR)$(LIBDIR)/pkgconfig/mitsuami++.pc

clean:
	rm -rf $(STAGE)
