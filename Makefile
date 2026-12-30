# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
#   make                  build
#   make test             unit tests
#   make selftest         does it work on this PC? (nothing leaves it)
#   sudo make install     install (the RPM uses this too)
#   sudo make uninstall
#
# libexec is fixed: the terminal program looks for the window there.

PREFIX  ?= /usr
LIBEXEC := /usr/libexec
ID      := io.github.the_cate_tech.PhosphorShare
OUT     := target/release
SIZES   := 16 24 32 48 64 128 256 512
CARGO_FLAGS ?= --locked

.PHONY: all test selftest licenses install uninstall tarballs clean

all:
	cargo build --release $(CARGO_FLAGS)

test:
	cargo test --workspace $(CARGO_FLAGS)

selftest: all
	$(OUT)/phosphor-share --selftest

licenses:
	bash build-aux/gen-third-party.sh

install:
	install -Dm755 $(OUT)/phosphor-share $(DESTDIR)$(PREFIX)/bin/phosphor-share
	install -Dm755 $(OUT)/phosphor-share-window $(DESTDIR)$(LIBEXEC)/phosphor-share-window
	install -Dm644 data/$(ID).desktop $(DESTDIR)$(PREFIX)/share/applications/$(ID).desktop
	install -Dm644 data/$(ID).metainfo.xml $(DESTDIR)$(PREFIX)/share/metainfo/$(ID).metainfo.xml
	install -Dm644 data/phosphor-share.tools.json $(DESTDIR)/usr/share/phosphor/tools/phosphor-share.json
	install -Dm644 docs/guide.md $(DESTDIR)/usr/share/phosphor/guides/phosphor-share.md
	install -Dm644 docs/phosphor-share.1 $(DESTDIR)$(PREFIX)/share/man/man1/phosphor-share.1
	install -Dm644 data/icons/hicolor/scalable/apps/$(ID).svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(ID).svg
	for z in $(SIZES); do \
		install -Dm644 data/icons/hicolor/$${z}x$${z}/apps/$(ID).png \
			$(DESTDIR)$(PREFIX)/share/icons/hicolor/$${z}x$${z}/apps/$(ID).png; \
	done

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/phosphor-share $(DESTDIR)$(LIBEXEC)/phosphor-share-window \
	      $(DESTDIR)$(PREFIX)/share/applications/$(ID).desktop $(DESTDIR)$(PREFIX)/share/metainfo/$(ID).metainfo.xml \
	      $(DESTDIR)$(PREFIX)/share/man/man1/phosphor-share.1 $(DESTDIR)/usr/share/phosphor/tools/phosphor-share.json \
	      $(DESTDIR)/usr/share/phosphor/guides/phosphor-share.md $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(ID).svg
	for z in $(SIZES); do rm -f $(DESTDIR)$(PREFIX)/share/icons/hicolor/$${z}x$${z}/apps/$(ID).png; done

tarballs:
	bash build-aux/make-tarballs.sh

clean:
	cargo clean
