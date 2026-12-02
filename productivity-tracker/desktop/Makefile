# Build, test and install the desktop app.
#
#   make              build the optimised app
#   make test         run the tests
#   make install      install it (see below)
#   make uninstall    remove what install added (your data stays)
#   make mcp-config   print the lines that connect an assistant to the installed app
#   make fonts        remake fonts/*.ttf from the web app's ../fonts/*.woff2 (needs Python 3)
#
# install, macOS: "Productivity Tracker.app" in ~/Applications (open it from Launchpad, Spotlight
#   or Finder), plus a `productivity-tracker` command in ~/.local/bin.
# install, Linux: the command in ~/.local/bin, a menu entry and an icon under ~/.local/share.
#
# Nothing needs sudo. Change the places with, for example:
#   make install PREFIX=/usr/local APPDIR=/Applications

BIN      := productivity-tracker
APP_NAME := Productivity Tracker
APP_ID   := io.github.daspoi.productivity-tracker
VERSION  := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
UNAME    := $(shell uname -s)

PREFIX   ?= $(HOME)/.local
BINDIR   ?= $(PREFIX)/bin
DATADIR  ?= $(PREFIX)/share
APPDIR   ?= $(HOME)/Applications

RELEASE  := target/release/$(BIN)
BUNDLE   := target/bundle/$(APP_NAME).app
ICON_PNG := ../icon-512.png

.PHONY: all build test bundle install uninstall mcp-config fonts clean

all: build

build:
	cargo build --release

test:
	cargo test

# A macOS application bundle around the release binary, with the web app's icon.
bundle: build
	@rm -rf "$(BUNDLE)"
	@mkdir -p "$(BUNDLE)/Contents/MacOS" "$(BUNDLE)/Contents/Resources"
	@cp "$(RELEASE)" "$(BUNDLE)/Contents/MacOS/$(BIN)"
	@rm -rf target/bundle/AppIcon.iconset && mkdir -p target/bundle/AppIcon.iconset
	@for s in 16 32 128 256 512; do \
		sips -z $$s $$s "$(ICON_PNG)" --out target/bundle/AppIcon.iconset/icon_$${s}x$${s}.png >/dev/null; \
		d=$$((s * 2)); sips -z $$d $$d "$(ICON_PNG)" --out target/bundle/AppIcon.iconset/icon_$${s}x$${s}@2x.png >/dev/null; \
	done
	@iconutil -c icns target/bundle/AppIcon.iconset -o "$(BUNDLE)/Contents/Resources/AppIcon.icns" || echo "No icon made; the app works without it."
	@printf '%s\n' \
		'<?xml version="1.0" encoding="UTF-8"?>' \
		'<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">' \
		'<plist version="1.0"><dict>' \
		'<key>CFBundleName</key><string>$(APP_NAME)</string>' \
		'<key>CFBundleDisplayName</key><string>$(APP_NAME)</string>' \
		'<key>CFBundleIdentifier</key><string>$(APP_ID)</string>' \
		'<key>CFBundleExecutable</key><string>$(BIN)</string>' \
		'<key>CFBundleIconFile</key><string>AppIcon</string>' \
		'<key>CFBundlePackageType</key><string>APPL</string>' \
		'<key>CFBundleShortVersionString</key><string>$(VERSION)</string>' \
		'<key>CFBundleVersion</key><string>$(VERSION)</string>' \
		'<key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>' \
		'<key>NSHighResolutionCapable</key><true/>' \
		'</dict></plist>' > "$(BUNDLE)/Contents/Info.plist"
	@codesign --force --deep -s - "$(BUNDLE)" 2>/dev/null || true
	@echo "Made $(BUNDLE)"

ifeq ($(UNAME),Darwin)
install: bundle
	@mkdir -p "$(APPDIR)" "$(BINDIR)"
	@rm -rf "$(APPDIR)/$(APP_NAME).app"
	@cp -R "$(BUNDLE)" "$(APPDIR)/"
	@ln -sf "$(APPDIR)/$(APP_NAME).app/Contents/MacOS/$(BIN)" "$(BINDIR)/$(BIN)"
	@echo "Installed $(APPDIR)/$(APP_NAME).app"
	@echo "Command: $(BINDIR)/$(BIN)"
	@echo "Open it from Launchpad or Spotlight: $(APP_NAME)"

uninstall:
	rm -rf "$(APPDIR)/$(APP_NAME).app"
	rm -f "$(BINDIR)/$(BIN)"

INSTALLED := $(APPDIR)/$(APP_NAME).app/Contents/MacOS/$(BIN)
else
install: build
	@mkdir -p "$(BINDIR)" "$(DATADIR)/applications" "$(DATADIR)/icons/hicolor/512x512/apps"
	@install -m 755 "$(RELEASE)" "$(BINDIR)/$(BIN)"
	@install -m 644 "$(ICON_PNG)" "$(DATADIR)/icons/hicolor/512x512/apps/$(BIN).png"
	@printf '%s\n' \
		'[Desktop Entry]' \
		'Type=Application' \
		'Name=$(APP_NAME)' \
		'Comment=Projects, timers, reports and calendar' \
		'Exec=$(BINDIR)/$(BIN)' \
		'Icon=$(BIN)' \
		'Categories=Office;Utility;' \
		'Terminal=false' > "$(DATADIR)/applications/$(APP_ID).desktop"
	@echo "Installed $(BINDIR)/$(BIN) and a menu entry: $(APP_NAME)"

uninstall:
	rm -f "$(BINDIR)/$(BIN)" "$(DATADIR)/applications/$(APP_ID).desktop" "$(DATADIR)/icons/hicolor/512x512/apps/$(BIN).png"

INSTALLED := $(BINDIR)/$(BIN)
endif

mcp-config:
	@echo "Claude Code:"
	@echo "  claude mcp add productivity-tracker -- \"$(INSTALLED)\" --mcp"
	@echo
	@echo "Other assistants (MCP settings file):"
	@printf '%s\n' '{' '  "mcpServers": {' '    "productivity-tracker": {' '      "command": "$(INSTALLED)",' '      "args": ["--mcp"]' '    }' '  }' '}'

# The desktop app embeds TTF copies of the web fonts (egui cannot read WOFF2). fontTools and
# brotli are installed into target/fontvenv, not into the system Python.
fonts:
	@test -x target/fontvenv/bin/python || python3 -m venv target/fontvenv
	@target/fontvenv/bin/python -c "import fontTools, brotli" 2>/dev/null || target/fontvenv/bin/pip install -q fonttools brotli
	target/fontvenv/bin/python tools/make_fonts.py
	cp ../fonts/OFL.txt fonts/OFL.txt

clean:
	cargo clean
