PREFIX ?= /usr/local
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
APPDIR ?= $(DATADIR)/applications
AUTOSTARTDIR ?= /etc/xdg/autostart
ICONDIR ?= $(DATADIR)/icons/hicolor/scalable/apps
METAINFODIR ?= $(DATADIR)/metainfo
LOCALEDIR ?= $(DATADIR)/statusbar/locales
LIBDIR ?= $(PREFIX)/lib/statusbar

APP_ID := io.github.nebugodanesser.StatusBar
BINARY := target/release/statusbar

.PHONY: all build test run install uninstall deb rpm clean

all: build

build:
	cargo build --release

test:
	cargo test

run: build
	./$(BINARY)

deb: build
	cargo deb

rpm: build
	cargo generate-rpm

install:
	@test -x $(BINARY) || { echo "error: $(BINARY) not found; run 'make build' first" >&2; exit 1; }
	install -Dm755 $(BINARY) $(DESTDIR)$(BINDIR)/statusbar
	install -Dm755 packaging/start-session $(DESTDIR)$(LIBDIR)/start-session
	install -Dm644 data/$(APP_ID).desktop $(DESTDIR)$(APPDIR)/$(APP_ID).desktop
	install -Dm644 data/$(APP_ID)-autostart.desktop $(DESTDIR)$(AUTOSTARTDIR)/$(APP_ID)-autostart.desktop
	install -Dm644 data/$(APP_ID).metainfo.xml $(DESTDIR)$(METAINFODIR)/$(APP_ID).metainfo.xml
	install -Dm644 assets/icons/scalable/apps/$(APP_ID).svg $(DESTDIR)$(ICONDIR)/$(APP_ID).svg
	install -Dm644 locales/en.toml $(DESTDIR)$(LOCALEDIR)/en.toml
	install -Dm644 locales/ru.toml $(DESTDIR)$(LOCALEDIR)/ru.toml
	install -Dm644 locales/zh_CN.toml $(DESTDIR)$(LOCALEDIR)/zh_CN.toml
	install -Dm644 locales/es.toml $(DESTDIR)$(LOCALEDIR)/es.toml
	install -Dm644 locales/fr.toml $(DESTDIR)$(LOCALEDIR)/fr.toml
	install -Dm644 locales/de.toml $(DESTDIR)$(LOCALEDIR)/de.toml
	-gtk-update-icon-cache -qtf $(DESTDIR)$(DATADIR)/icons/hicolor 2>/dev/null || true
	-update-desktop-database $(DESTDIR)$(APPDIR) 2>/dev/null || true
	-appstreamcli refresh-cache --force 2>/dev/null || true

uninstall:
	rm -f $(DESTDIR)$(BINDIR)/statusbar
	rm -f $(DESTDIR)$(LIBDIR)/start-session
	-rmdir $(DESTDIR)$(LIBDIR) 2>/dev/null || true
	rm -f $(DESTDIR)$(APPDIR)/$(APP_ID).desktop
	rm -f $(DESTDIR)$(AUTOSTARTDIR)/$(APP_ID)-autostart.desktop
	rm -f $(DESTDIR)$(METAINFODIR)/$(APP_ID).metainfo.xml
	rm -f $(DESTDIR)$(ICONDIR)/$(APP_ID).svg
	rm -rf $(DESTDIR)$(LOCALEDIR)
	-gtk-update-icon-cache -qtf $(DESTDIR)$(DATADIR)/icons/hicolor 2>/dev/null || true
	-update-desktop-database $(DESTDIR)$(APPDIR) 2>/dev/null || true
	-appstreamcli refresh-cache --force 2>/dev/null || true

clean:
	cargo clean
