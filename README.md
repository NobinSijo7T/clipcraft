# ClipCraft — Rust-Based Linux Clipboard Manager

ClipCraft is a native desktop clipboard manager for **Fedora Linux** built with **Rust**, **Dioxus Desktop**, **SQLite + FTS5**, and separate **Wayland** and **X11** clipboard adapters.

## Features

- **Automatic Clipboard History**: Captures text, URLs, file references, and images/screenshots (PNG, JPEG, WebP, BMP, GIF) with SQLite persistence across restarts.
- **Image & Screenshot Management**: Captures screenshots from GNOME Screenshot, Flameshot, and compatible tools; deduplicates with SHA-256; generates thumbnails; supports full-size preview, restore, and configurable storage limits.
- **Instant Full-Text Search**: Powered by SQLite FTS5 with content-type and date filters.
- **Pin & Favorites**: Separate pinned section and favorites filter.
- **Privacy & Security**: Private mode, sensitive content detection (private keys, JWTs, API keys, passwords), application exclusions, and configurable retention periods. Never logs clipboard contents or uploads data externally.
- **Craft-Inspired UI**: Warm off-white (`#FAF8F3`) and dark themes, pastel accents (`#A9C5FF`, `#FFE68A`, `#A6DDB5`, `#F7D6C2`), grid & list views.

## Architecture

- `src/ui/` — Dioxus Desktop UI (Sidebar, SearchBar, Dashboard, Cards, PreviewModal, Settings)
- `src/app/` — Application service, privacy filtering, retention cleanup
- `src/clipboard/` — Wayland (`wl-clipboard`) and X11 (`x11rb`) adapters, content-type & sensitive detector
- `src/storage/` — SQLite database, migrations, FTS5, and SHA-256 image asset store
- `src/system/` — XDG autostart, GNOME global shortcuts, desktop notifications

## Fedora Dependencies

Install build and runtime dependencies on Fedora:

```bash
sudo dnf install -y \
  rust cargo \
  gtk3-devel webkit2gtk4.1-devel libsoup3-devel javascriptcoregtk4.1-devel libxdo-devel \
  rpm-build desktop-file-utils librsvg2-tools \
  wl-clipboard libnotify
```

## Build & Run (Development / Release)

```bash
cargo test
cargo build --release
./target/release/clipcraft
```

For background mode:

```bash
./target/release/clipcraft --background
```

## Building & Installing the Fedora RPM

```bash
chmod +x packaging/build-rpm.sh
./packaging/build-rpm.sh
sudo dnf install ./dist/clipcraft-0.1.0.x86_64.rpm
```

After installation, launch **ClipCraft** from the Fedora application launcher or run `clipcraft`.

## Expanded Features & Performance Architecture

- **Quick Clipboard Popup**: Launch `clipcraft --popup` (or via global shortcut) for a compact `560×440` search-and-paste window with `↑`/`↓`/`Enter`/`Esc` keyboard navigation.
- **Project Workspaces & Paste Kits**: Organize history into isolated workspaces (create, rename, archive, safe delete, custom retention, workspace export) and execute multi-step reusable **Paste Kits** with next/previous/pause/reset controls.
- **Clipboard Version Diffs & Developer Inspector**: Group similar text clips into revision groups with line-by-line diffing, plus inspect JSON/XML/SQL/Markdown/HTML (sanitized)/CSV/HEX colors, URL/Base64/escape tools, file metadata, and `Ctrl+K` Command Palette.
- **Terminal Paste Guard, Automation Rules & Text Expansion**: Multiline/destructive shell warning modal, priority-ordered rule engine (workspace routing, URL tracking cleanup, regex flagging), and snippet abbreviations.
- **Timeline, Expiring Entries & Screenshot Redaction**: Chronological Timeline view, auto-expiring timers, non-destructive SQLite snapshots, and pixelate/blur/solid-box screenshot redaction with Undo/Redo.
- **Native CLI**: `clipcraft status`, `list`, `search`, `copy`, `pin`/`unpin`, `pause`/`resume`, `workspace list|switch`, `kit list|show`, and `export` with `--json` support.
- **Folders, Tags & Snippets**: Organize clips into custom folders (deleting a folder keeps entries intact via `ON DELETE SET NULL`) and multi-tags, plus reusable local snippets/templates with abbreviations.
- **Database & Network Security Note**: Optional SQLCipher encryption is not enabled by default (full-disk LUKS encryption is recommended). Local network clipboard transfer is intentionally disabled until encrypted TLS/AEAD transport and authenticated device pairing are available — ClipCraft keeps 100% of clipboard data local and never exposes plaintext LAN listeners.

## Verification Commands

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
cargo build --release
./packaging/build-rpm.sh
```

## Building & Installing the Debian / Ubuntu Package (.deb)

Install build and packaging dependencies on Debian / Ubuntu:

```bash
sudo apt-get update
sudo apt-get install -y \
  build-essential pkg-config \
  libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev libxdo-dev \
  desktop-file-utils dpkg-dev wl-clipboard libnotify-bin hicolor-icon-theme
```

Build and install the `.deb` package:

```bash
chmod +x packaging/build-deb.sh
./packaging/build-deb.sh
sudo apt-get install ./dist/clipcraft_0.1.0_amd64.deb
```
