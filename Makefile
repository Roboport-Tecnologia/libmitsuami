# libmitsuami with plain make, on Linux, the BSDs and macOS:
#   make [EXTRAS=0] [TOOLKIT=gtk|kde|gtk-kde] (KDE=1 is TOOLKIT=kde; on
#   Linux gtk-kde is the default)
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
# What Cargo builds: the library, and the plug-ins installed beside it.
# libmitsuami-files puts the headers, registry and wrappers beside it.
PACKAGES := -p libmitsuami -p libmitsuami-files
PLUGINS :=
# mitsuami-extras' widgets (MIMI_ROP_extras), unless EXTRAS=0: a plug-in,
# which the library loads from mitsuami/extensions beside it.
EXTRAS ?= 1
ifeq ($(EXTRAS),1)
FEATURES += extras
PACKAGES += -p mitsuami-extras-ffi
PLUGINS += mitsuami_extras
endif
ifeq ($(KDE),1)
TOOLKIT := kde
endif
# Linux's is gtk-kde: GTK 4 linked, and Kirigami loaded as the app starts
# where Qt and Kirigami are installed, so the library needs no Qt to run.
# (override: TOOLKIT= on the command line means the default too.)
ifeq ($(TOOLKIT),)
ifeq ($(shell uname -s),Linux)
override TOOLKIT := gtk-kde
endif
endif
ifeq ($(TOOLKIT),gtk)
ifeq ($(shell uname -s),Darwin)
$(error TOOLKIT=gtk: GTK 4 is Linux's and the BSDs' toolkit)
endif
else ifneq ($(TOOLKIT),)
ifeq ($(filter $(TOOLKIT),kde gtk-kde),)
$(error TOOLKIT=$(TOOLKIT): make builds gtk, kde or gtk-kde (Windows' are CMake's and Meson's))
endif
FEATURES += $(TOOLKIT)
endif
comma := ,
empty :=
space := $(empty) $(empty)

# CARGO_TARGET_DIR, not --target-dir: the build script finds the folder
# through `cargo metadata`, which can't see the flag.
CARGO_DIR ?= $(CURDIR)/target
BUILT := $(CARGO_DIR)/$(if $(filter dev,$(PROFILE)),debug,$(PROFILE))
STAGE ?= build
# Its folders are removed and remade: empty, they'd be /lib and the rest.
ifeq ($(strip $(STAGE)),)
$(error STAGE mustn't be empty)
endif

# Each link, as <name>:<what it points to>.
ifeq ($(shell uname -s),Darwin)
LIB := libmitsuami.$(SOVERSION).dylib
CARGO_LIB := libmitsuami.dylib
PLUGIN_FILES := $(patsubst %,lib%.dylib,$(PLUGINS))
LINKS := libmitsuami.dylib:$(LIB)
else
LIB := libmitsuami.so.$(VERSION)
CARGO_LIB := libmitsuami.so
PLUGIN_FILES := $(patsubst %,lib%.so,$(PLUGINS))
LINKS := libmitsuami.so.$(SOVERSION):$(LIB) libmitsuami.so:libmitsuami.so.$(SOVERSION)
endif
# What a binary carries: libmitsuami's licences, and those of what's in it.
LICENSES := LICENSE-MIT LICENSE-APACHE THIRD-PARTY-NOTICES.txt
LINK_NAMES := $(foreach l,$(LINKS),$(firstword $(subst :, ,$(l))))
# $(call make_links,<folder>)
make_links = $(foreach l,$(LINKS),ln -sf $(lastword $(subst :, ,$(l))) $(1)/$(firstword $(subst :, ,$(l)));)

.PHONY: all cargo install uninstall clean FORCE

all: cargo $(STAGE)/mitsuami.pc $(STAGE)/mitsuami++.pc

# Cargo decides what's stale, so it runs every time.
cargo:
	CARGO_TARGET_DIR='$(CARGO_DIR)' $(CARGO) build --locked $(PACKAGES) --profile $(PROFILE) \
		--no-default-features --features "$(subst $(space),$(comma),$(strip $(FEATURES)))"
	@mkdir -p $(STAGE)/lib $(STAGE)/include $(STAGE)/share/mitsuami
	cp -p $(BUILT)/$(CARGO_LIB) $(STAGE)/lib/$(LIB)
	$(call make_links,$(STAGE)/lib)
	rm -rf $(STAGE)/lib/mitsuami
	@mkdir -p $(STAGE)/lib/mitsuami/extensions
	$(foreach f,$(PLUGIN_FILES),cp -p $(BUILT)/$(f) $(STAGE)/lib/mitsuami/extensions/;)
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
		$(DESTDIR)$(DATADIR)/mitsuami/registry $(DESTDIR)$(DATADIR)/licenses/mitsuami
	$(INSTALL) -m 755 $(STAGE)/lib/$(LIB) $(DESTDIR)$(LIBDIR)/$(LIB)
	$(call make_links,$(DESTDIR)$(LIBDIR))
	$(INSTALL) -d $(DESTDIR)$(LIBDIR)/mitsuami/extensions
	$(foreach f,$(PLUGIN_FILES),$(INSTALL) -m 755 $(STAGE)/lib/mitsuami/extensions/$(f) $(DESTDIR)$(LIBDIR)/mitsuami/extensions/;)
	$(INSTALL) -m 644 $(STAGE)/include/mitsuami/* $(DESTDIR)$(INCLUDEDIR)/mitsuami/
	$(INSTALL) -m 644 $(STAGE)/share/mitsuami/registry/* $(DESTDIR)$(DATADIR)/mitsuami/registry/
	$(INSTALL) -m 644 $(LICENSES) $(DESTDIR)$(DATADIR)/licenses/mitsuami/
	$(INSTALL) -m 644 $(STAGE)/mitsuami.pc $(STAGE)/mitsuami++.pc $(DESTDIR)$(LIBDIR)/pkgconfig/

uninstall:
	rm -f $(DESTDIR)$(LIBDIR)/$(LIB) $(addprefix $(DESTDIR)$(LIBDIR)/,$(LINK_NAMES))
	rm -f $(addprefix $(DESTDIR)$(LIBDIR)/mitsuami/extensions/,$(PLUGIN_FILES))
	-rmdir $(DESTDIR)$(LIBDIR)/mitsuami/extensions $(DESTDIR)$(LIBDIR)/mitsuami 2>/dev/null
	rm -rf $(DESTDIR)$(INCLUDEDIR)/mitsuami $(DESTDIR)$(DATADIR)/mitsuami \
		$(DESTDIR)$(DATADIR)/licenses/mitsuami
	rm -f $(DESTDIR)$(LIBDIR)/pkgconfig/mitsuami.pc $(DESTDIR)$(LIBDIR)/pkgconfig/mitsuami++.pc

clean:
	rm -rf $(STAGE)
