<p align="center">
  <img src="assets/banner.png" alt="ClipCraft — A modern Linux clipboard manager built with Rust" width="100%" />
</p>

<p align="center">
  <img src="assets/readme-wordmark.svg" alt="ClipCraft — Local Clipboard Workspace" width="680" />
</p>

<p align="center">
  <a href="https://github.com/NobinSijo7T/clipcraft/releases"><img src="https://img.shields.io/badge/version-0.1.0-0081c0?style=flat-square&logo=rust" alt="Version 0.1.0" /></a>
  <a href="https://github.com/NobinSijo7T/clipcraft/blob/main/Cargo.toml"><img src="https://img.shields.io/badge/rust-2021%20edition-1f1f29?style=flat-square&logo=rust" alt="Rust 2021" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-ClipCraft%20Source--Available%201.0-a0d7d1?style=flat-square" alt="ClipCraft Project-Only Source-Available License 1.0" /></a>
  <a href="#clipboard--desktop-support"><img src="https://img.shields.io/badge/display-Wayland%20%2B%20X11-41a1cf?style=flat-square&logo=wayland" alt="Wayland and X11" /></a>
  <a href="https://github.com/NobinSijo7T/clipcraft/stargazers"><img src="https://img.shields.io/github/stars/NobinSijo7T/clipcraft?style=flat-square&color=1f1f29" alt="GitHub Stars" /></a>
  <a href="https://github.com/NobinSijo7T/clipcraft/issues"><img src="https://img.shields.io/github/issues/NobinSijo7T/clipcraft?style=flat-square&color=0081c0" alt="GitHub Issues" /></a>
  <a href="https://github.com/NobinSijo7T/clipcraft/commits/main"><img src="https://img.shields.io/github/last-commit/NobinSijo7T/clipcraft?style=flat-square&color=334444" alt="Last Commit" /></a>
</p>

<p align="center">
  <a href="#quick-launch-widget">Quick Launch</a> |
  <a href="#features">Features</a> |
  <a href="#onboarding-flow">Onboarding</a> |
  <a href="#keyboard-shortcuts-widget">Shortcuts</a> |
  <a href="#cli-cheat-sheet-widget">CLI</a> |
  <a href="#packaging--installation">Install (RPM / DEB)</a> |
  <a href="#architecture">Architecture</a>
</p>

---

**ClipCraft** is a native, local-first Linux clipboard workspace built with **Rust**, **Dioxus Desktop**, **SQLite + FTS5**, and dedicated **Wayland** (`wl-clipboard`) and **X11/XWayland** (`x11rb`) adapters. All clipboard history, images, workspaces, and rules remain strictly local under your user data directory.

Optional update checks are disabled by default. When enabled, ClipCraft checks GitHub for stable release metadata only; it never uploads clipboard contents. See [installation](INSTALLATION.md) and [updating](UPDATING.md) for package and update details.

---

## Quick Launch Widget

Expand any command drawer below to copy and run ClipCraft directly:

<details open>
<summary><strong>Run UI, Quick Paste Popup, Background Monitor, or Standalone Onboarding</strong></summary>

```bash
# Launch the full ClipCraft desktop workspace
./target/release/clipcraft

# Open only the 8-step interactive Onboarding screens (preview/reconfigure anytime)
./target/release/clipcraft --onboarding

# Open the compact 560x440 Quick Clipboard Popup (click-to-paste & keyboard nav)
./target/release/clipcraft --popup

# Run hidden in the background/tray
./target/release/clipcraft --background

# Toggle privacy or pause capture from a compositor keybinding / script
./target/release/clipcraft --toggle-private
./target/release/clipcraft --toggle-pause
```

</details>

<details>
<summary><strong>Build & Verify Locally via Cargo</strong></summary>

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
cargo build --release
```

</details>

---

## Features

| Area | Capabilities |
| --- | --- |
| **Quick Paste & Auto-Paste** | Compact `560x440` popup (`clipcraft --popup`) with live search, larger `108x70` image previews, per-entry pin buttons, and click/Enter `Ctrl+V` injection (`wtype`, `ydotool`, `xdotool`, `libxdo`). |
| **Workspaces & Paste Kits** | Separate clipboard contexts with workspace switching, renaming, archiving, custom retention policies, and multi-step **Paste Kits** with step/pause/reset controls. |
| **Developer Inspector & Diff** | Line-by-line revision diffs (`Version Diffs`), JSON/XML/SQL/Markdown/HTML (sanitized)/CSV/HEX inspection, Base64/URL/JWT helpers, file metadata inspection, and `Ctrl+K` Command Palette. |
| **Privacy & Paste Guard** | Private Mode switch, **Terminal Paste Guard** for multiline or risky shell scripts, sensitive token detection (keys, JWTs, API tokens), and active-app exclusions (`keepassxc`, `1password`, `bitwarden`, etc.). |
| **Images & Screenshots** | Automatic PNG/JPEG/WebP/BMP/GIF capture, SHA-256 deduplication, cached thumbnails, storage limits, and built-in pixelate/blur/solid-box redaction with Undo/Redo. |
| **Live Appearance** | Instant **Light (Ivory Daylight)**, **Dark**, and **System (Auto)** theme resolution plus floating capsule sidebar and `DESIGN.md` typography (`PPMondwest`, `Jacquard 12`, `Albert Sans`). |

---

## Onboarding Flow

ClipCraft ships an 8-screen guided onboarding experience set over [`assets/onboarding/background.png`](assets/onboarding/background.png) with `PPMondwest-Regular.otf` and `Jacquard12-Regular.ttf` headings:

1. **Welcome** — Pastoral intro stage and quick feature summary.
2. **Feature Introduction** — Overview of Quick Paste, Workspaces, Inspector/Diff, and Privacy.
3. **Clipboard Access & Permissions** — Live diagnostics for session type (`Wayland` / `X11`), `wl-paste`, `wl-copy`, `xclip`, `xprop`, `wtype`, `ydotool`, `xdotool`, `gsettings`, plus an interactive **Test Clipboard Access** probe.
4. **Privacy Settings** — Private Mode default, Terminal Paste Guard, Sensitive Content policy, and Duplicate handling.
5. **Excluded Apps** — One-click secret-manager presets and custom window class rules.
6. **History Retention** — Retention days (`7`, `30`, `90`, `Forever`), max entry count, max image storage, and Login autostart.
7. **Keyboard Shortcuts** — Interactive keycap rebinding directly during setup.
8. **Theme Selection** — Live **Light / Dark / System** and accent switching before entering the workspace.

You can launch onboarding standalone anytime with `clipcraft --onboarding` or from **Settings → Replay Onboarding**.

---

## Keyboard Shortcuts Widget

<details open>
<summary><strong>Default Global & Navigation Shortcuts (customizable in Onboarding or Settings)</strong></summary>

| Action | Default Binding | Notes |
| --- | --- | --- |
| **Open ClipCraft** | `Ctrl` + `Shift` + `V` | Opens/focuses main workspace |
| **Quick Clipboard Popup** | `Ctrl` + `Alt` + `V` | Opens compact click-to-paste popup (`--popup`) |
| **Command Palette** | `Ctrl` + `Alt` + `K` (or `Ctrl` + `K` in app) | Fuzzy actions, snippets, and workspaces |
| **Toggle Private Mode** | `Ctrl` + `Shift` + `P` | Pause/resume capture with privacy isolation |
| **Pause Monitoring** | `Ctrl` + `Shift` + `M` | Temporarily pause clipboard polling |
| **Navigate Popup / Grid** | `↑` / `↓` / `Return` / `Esc` | Move selection, paste/copy, or dismiss |

</details>

---

## CLI Cheat Sheet Widget

<details>
<summary><strong>Scriptable Subcommands (`--json` supported)</strong></summary>

```bash
clipcraft status --json
clipcraft list --limit 20 --json
clipcraft list --workspace Work --limit 10
clipcraft search "docker" --json
clipcraft copy 42
clipcraft pin 42
clipcraft unpin 42
clipcraft pause
clipcraft resume
clipcraft workspace list --json
clipcraft workspace switch Work
clipcraft kit list --json
clipcraft kit show "Onboarding" --json
clipcraft export --output ~/clipcraft-export.json --workspace Work
clipcraft export --output ~/clipcraft-text-only.json --no-images
```

</details>

---

## Packaging & Installation

Successful `main` builds also publish a rolling, unsigned prerelease for testing; stable version-tagged GitHub Releases provide standalone RPM and DEB packages. Signed DNF/APT repositories are published only after the maintainer configures the protected release environment and GitHub Pages; until then, use stable standalone packages. See [INSTALLATION.md](INSTALLATION.md) for installation instructions and repository status.

<details>
<summary><strong>Fedora Linux (.rpm dependencies & build)</strong></summary>

```bash
sudo dnf install -y \
  rust cargo \
  gtk3-devel webkit2gtk4.1-devel libsoup3-devel javascriptcoregtk4.1-devel libxdo-devel \
  rpm-build desktop-file-utils librsvg2-tools \
  wl-clipboard libnotify

chmod +x packaging/build-rpm.sh
./packaging/build-rpm.sh
sudo dnf install ./dist/clipcraft-0.1.0.x86_64.rpm
```

</details>

<details>
<summary><strong>Debian / Ubuntu (.deb dependencies & build)</strong></summary>

```bash
sudo apt-get update
sudo apt-get install -y \
  build-essential pkg-config \
  libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev libxdo-dev \
  desktop-file-utils dpkg-dev wl-clipboard libnotify-bin hicolor-icon-theme

chmod +x packaging/build-deb.sh
./packaging/build-deb.sh
sudo apt-get install ./dist/clipcraft_0.1.0_amd64.deb
```

</details>

---

## Typography & Assets (`assets/fonts/`)

| Asset | Role | Preview / Link |
| --- | --- | --- |
| **App Icon / Logo** | Brand mark across sidebar, `.desktop`, RPM/DEB, and wordmark | [`packaging/icons/clipcraft-128.png`](packaging/icons/clipcraft-128.png) |
| **Hero Banner** | Repository hero artwork | [`assets/banner.png`](assets/banner.png) |
| **Onboarding Backdrop** | Full-bleed pastoral pixel landscape | [`assets/onboarding/background.png`](assets/onboarding/background.png) |
| **Display Serif** | App wordmark, editorial titles, onboarding headlines | [`assets/fonts/PPMondwest-Regular.otf`](assets/fonts/PPMondwest-Regular.otf) |
| **Pixel Display** | Pastoral pixel display accents and step numerals | [`assets/fonts/Jacquard12-Regular.ttf`](assets/fonts/Jacquard12-Regular.ttf) |
| **UI Sans** | Controls, navigation, body text, and metadata | [`assets/fonts/AlbertSans-VariableFont_wght.ttf`](assets/fonts/AlbertSans-VariableFont_wght.ttf) / [`assets/fonts/Inter-VariableFont_opsz,wght.ttf`](assets/fonts/Inter-VariableFont_opsz,wght.ttf) |

> *Note: GitHub strips raw `<style>`/`@font-face` blocks inside Markdown HTML for security, so [`assets/banner.png`](assets/banner.png) renders `PPMondwest` reliably everywhere while [`assets/readme-wordmark.svg`](assets/readme-wordmark.svg) embeds `PPMondwest-Regular.otf`, `Jacquard12-Regular.ttf`, and the ClipCraft logo for SVG-capable viewers.*

---

## Architecture

- `src/ui/` — Dioxus Desktop UI ([`onboarding.rs`](src/ui/onboarding.rs), `sidebar.rs`, `popup.rs`, `cards.rs`, `preview_modal.rs`, `settings.rs`, `shortcuts_ui.rs`, `command_palette.rs`, `versions.rs`, `paste_kits.rs`, `rules.rs`, `timeline.rs`, `stats.rs`)
- `src/app/` — `AppService`, privacy filtering, retention cleanup, diffs, inspector, rules engine, and image redaction
- `src/clipboard/` — Wayland (`wl-clipboard`) + XWayland/X11 (`x11rb`) adapters and content/sensitive detectors
- `src/storage/` — SQLite database, migrations, FTS5 full-text index, SHA-256 image asset store, and JSON/SQLite backup
- `src/system/` — Live OS theme detection (`theme.rs`), environment diagnostics (`diagnostics.rs`), click-to-paste (`paste.rs`), GNOME shortcuts (`shortcuts.rs`), XDG autostart, notifications, and single-instance lock

## Clipboard & Desktop Support

- **Database & Network Security**: ClipCraft stores 100% of clipboard data locally in SQLite under your XDG user directory without remote sync or plaintext network listeners (full-disk LUKS encryption is recommended if storing sensitive work snippets). See [`SECURITY.md`](SECURITY.md) for responsible vulnerability reporting.
- **Contributing**: All external contributions must target the **`test`** branch and follow [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`CLA.md`](CLA.md). Pull requests targeting `main` from external contributors are not accepted.
- **License**: Governed by the **ClipCraft Project-Only Source-Available License, Version 1.0** — see [`LICENSE`](LICENSE) *(source-available, project-restricted; not an OSI-approved open-source licence)*. Third-party crates and fonts in `assets/fonts/` remain under their respective upstream licences.
