# libmitsuami with plain make, on Linux, the BSDs and macOS:
#   make [EXTRAS=1] [KDE=1]
#   make install [PREFIX=/usr/local] [DESTDIR=...]
# Cargo builds the library; this names it for C and installs it with its
# headers and a pkg-config file. Needs GNU make.

PREFIX ?= /usr/local
LIBDIR ?= $(PREFIX)/lib
INCLUDEDIR ?= $(PREFIX)/include
CARGO ?= cargo
PROFILE ?= release
INSTALL ?= install

VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
SOVERSION := 0

FEATURES :=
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

ifeq ($(shell uname -s),Darwin)
LIB := libmitsuami.dylib
CARGO_LIB := libmitsuami_c.dylib
LINKS :=
else
LIB := libmitsuami.so.$(VERSION)
CARGO_LIB := libmitsuami_c.so
LINKS := libmitsuami.so.$(SOVERSION) libmitsuami.so
endif

HEADERS := mitsuami.h $(if $(filter 1,$(EXTRAS)),mitsuami_extras.h)

.PHONY: all cargo install uninstall clean FORCE

all: cargo $(STAGE)/mitsuami.pc

# Cargo decides what's stale, so it runs every time.
cargo:
	CARGO_TARGET_DIR=$(CARGO_DIR) $(CARGO) build --profile $(PROFILE) \
		--features "$(subst $(space),$(comma),$(strip $(FEATURES)))"
	@mkdir -p $(STAGE)/lib $(STAGE)/include/mitsuami
	cp -p $(BUILT)/$(CARGO_LIB) $(STAGE)/lib/$(LIB)
ifneq ($(LINKS),)
	ln -sf $(LIB) $(STAGE)/lib/libmitsuami.so.$(SOVERSION)
	ln -sf libmitsuami.so.$(SOVERSION) $(STAGE)/lib/libmitsuami.so
endif
	rm -f $(STAGE)/include/mitsuami/*.h
	cp -p $(addprefix $(BUILT)/include/mitsuami/,$(HEADERS)) $(STAGE)/include/mitsuami/

# Written every time, so it has the PREFIX this run was given.
$(STAGE)/mitsuami.pc: mitsuami.pc.in FORCE
	@mkdir -p $(STAGE)
	sed -e 's|@prefix@|$(PREFIX)|' -e 's|@libdir@|$(LIBDIR)|' \
	    -e 's|@includedir@|$(INCLUDEDIR)|' -e 's|@version@|$(VERSION)|' $< > $@

install: all
	$(INSTALL) -d $(DESTDIR)$(LIBDIR)/pkgconfig $(DESTDIR)$(INCLUDEDIR)/mitsuami
	$(INSTALL) -m 755 $(STAGE)/lib/$(LIB) $(DESTDIR)$(LIBDIR)/$(LIB)
ifneq ($(LINKS),)
	ln -sf $(LIB) $(DESTDIR)$(LIBDIR)/libmitsuami.so.$(SOVERSION)
	ln -sf libmitsuami.so.$(SOVERSION) $(DESTDIR)$(LIBDIR)/libmitsuami.so
endif
	$(INSTALL) -m 644 $(addprefix $(STAGE)/include/mitsuami/,$(HEADERS)) $(DESTDIR)$(INCLUDEDIR)/mitsuami/
	$(INSTALL) -m 644 $(STAGE)/mitsuami.pc $(DESTDIR)$(LIBDIR)/pkgconfig/mitsuami.pc

uninstall:
	rm -f $(DESTDIR)$(LIBDIR)/$(LIB) $(addprefix $(DESTDIR)$(LIBDIR)/,$(LINKS))
	rm -f $(DESTDIR)$(INCLUDEDIR)/mitsuami/mitsuami.h $(DESTDIR)$(INCLUDEDIR)/mitsuami/mitsuami_extras.h
	-rmdir $(DESTDIR)$(INCLUDEDIR)/mitsuami
	rm -f $(DESTDIR)$(LIBDIR)/pkgconfig/mitsuami.pc

clean:
	rm -rf $(STAGE)
