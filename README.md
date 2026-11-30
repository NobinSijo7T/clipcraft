<p align="center">
  <img src="assets/banner.png" alt="ClipCraft — A modern Linux clipboard manager built with Rust" width="100%" />
</p>

<p align="center">
  <img src="assets/readme-wordmark.svg" alt="ClipCraft — Local Clipboard Workspace" width="680" />
</p>

<p align="center">
  <a href="https://github.com/NobinSijo7T/clipcraft/releases"><img src="https://img.shields.io/badge/version-1.0.1-0081c0?style=flat-square&logo=rust" alt="Version 1.0.1" /></a>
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
  <a href="#tech-stack">Tech Stack</a> |
  <a href="#keyboard-shortcuts-widget">Shortcuts</a> |
  <a href="#cli-cheat-sheet-widget">CLI</a> |
  <a href="#packaging--installation">Install (RPM / DEB)</a> |
  <a href="#contributing">Contributing</a> |
  <a href="#architecture">Architecture</a>
</p>

---

## Download

<p align="center">
  <a href="https://github.com/NobinSijo7T/clipcraft/releases">
    <img src="https://img.shields.io/badge/Download-GitHub%20Releases-0081c0?style=for-the-badge&logo=github&logoColor=white" alt="Download ClipCraft from GitHub Releases" />
  </a>
</p>

<p align="center">Stable Linux packages are published on the <a href="https://github.com/NobinSijo7T/clipcraft/releases">GitHub Releases</a> page.</p>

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
| **Clipboard Library** | Keep searchable local history for text, links, images, and files. Preview, copy, pin, favorite, and organize clips with folders and tags. Optional **Smart Search** combines FTS5 with local All-MiniLM-L6-v2 semantic ranking; it stays off until selected. |
| **Quick Paste** | Open the compact `clipcraft --popup` window, search recent clips, and paste using the keyboard or on-screen actions. |
| **Workspaces & Snippets** | Separate clipboard contexts with switching, archiving, and retention options. Manage single-text snippets (with shortcuts and tags) and step-by-step paste sequences with a guided **Copy & Next** workflow in one unified **Snippets** view. |
| **Version History** | Find previous versions of copied text, inspect line-by-line changes side by side or inline, and restore older revisions when needed. |
| **Statistics & Insights** | Explore interactive charts for daily clipboard activity (`7d` / `14d` / `30d` / `all history`), content-type breakdown, local hourly and weekday patterns, top source apps, and on-disk storage usage. |
| **Developer Tools** | Inspect JSON, XML, SQL, Markdown, HTML, CSV, and HEX; use Base64, URL, and JWT helpers; automate workflows with rules; and trigger actions through the Command Palette (`Ctrl+K`) or CLI. |
| **Privacy & Safety** | Keep data local. Private Mode and app exclusions pause or limit capture; sensitive-content detection and Terminal Paste Guard help prevent accidental exposure. |
| **Image Handling** | Preview supported image formats, deduplicate image storage, set storage limits, and redact screenshots with pixelation, blur, or solid boxes. |
| **Appearance & Shortcuts** | Choose light, dark, or system theme, adjust layout density and card size, and customize keyboard shortcuts and startup behavior. |
| **Backup & Updates** | Export or import data, create local database backups, and optionally check for stable releases without uploading clipboard contents. |
| **Linux Desktop Support** | Integrate with Wayland and X11/XWayland clipboard environments, with package options for Fedora/RPM and Debian/Ubuntu DEB systems. |

## Memory & CPU Usage

Resource use depends on the Linux distribution, desktop session, clipboard history, and whether Smart Search has loaded its model. Approximate RAM figures:

| Mode | Approximate RAM | CPU usage |
| --- | ---: | --- |
| Idle | ~10 MB | Minimal; clipboard monitoring is mostly idle between checks. |
| Regular use | ~45 MB | Brief activity while capturing clips, updating the database, or rendering the interface. |
| Smart Search active | ~125–150 MB | Short bursts during local embedding and indexing; inference is limited to one CPU thread. |

Smart Search loads its model on demand and releases it after a period of inactivity. Actual measurements vary by system and workload; these figures are estimates, not minimum or guaranteed limits.

## Smart Search & Model Credits

Smart Search adds meaning-based retrieval to ClipCraft's existing SQLite FTS5 search. When enabled, ClipCraft uses a local, quantized **All-MiniLM-L6-v2** model to compare your query with eligible text and URL clips. The model runs on your device; queries and clipboard text are not sent to a search service. Smart Search is off by default, so the model is loaded only when the feature is enabled and used.

Thanks to the model authors and maintainers whose work makes these local features possible:

- **Semantic search:** [Xenova/all-MiniLM-L6-v2 on Hugging Face](https://huggingface.co/Xenova/all-MiniLM-L6-v2), based on [sentence-transformers/all-MiniLM-L6-v2](https://huggingface.co/sentence-transformers/all-MiniLM-L6-v2).
- **OCR model assets:** [PP-OCRv5 mobile text detection](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det) and [English text recognition](https://huggingface.co/PaddlePaddle/en_PP-OCRv5_mobile_rec), maintained by PaddlePaddle.

The PP-OCRv5 weights are included as model assets for future OCR integration; image OCR is not yet wired into ClipCraft's capture or search flow. See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and the model cards for license and attribution details.

---

## Tech Stack

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-2021%20Edition-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" /></a>
  <a href="https://dioxuslabs.com/"><img src="https://raw.githubusercontent.com/DioxusLabs/brand/main/logos/dioxus_color.svg" height="28" alt="Dioxus Desktop" /></a>
  <a href="https://www.sqlite.org/"><img src="https://img.shields.io/badge/SQLite-FTS5-003B57?style=for-the-badge&logo=sqlite&logoColor=white" alt="SQLite with FTS5" /></a>
  <a href="https://gtk.org/"><img src="https://img.shields.io/badge/GTK%20%2F%20GDK-Desktop%20integration-4A86CF?style=for-the-badge&logo=gtk&logoColor=white" alt="GTK and GDK" /></a>
  <a href="https://tokio.rs/"><img src="https://img.shields.io/badge/Tokio-Async%20runtime-000000?style=for-the-badge" alt="Tokio async runtime" /></a>
</p>

<p align="center">
  <a href="https://wayland.freedesktop.org/"><img src="https://img.shields.io/badge/Wayland-Clipboard%20backend-FFBC00?style=flat-square&logo=wayland&logoColor=black" alt="Wayland" /></a>
  <a href="https://www.x.org/"><img src="https://img.shields.io/badge/X11%20%2F%20XWayland-Clipboard%20backend-1F1F29?style=flat-square&logo=xorg&logoColor=white" alt="X11 and XWayland" /></a>
</p>

ClipCraft uses **Dioxus Desktop** for its interface, **GTK/GDK** for Linux desktop integration, **SQLite + FTS5** for local storage and search, and **Tokio** for asynchronous tasks. Clipboard backends support Wayland and X11/XWayland.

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
sudo dnf install ./dist/clipcraft-1.0.1-1.x86_64.rpm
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
sudo apt-get install ./dist/clipcraft_1.0.1_amd64.deb
```

</details>

---

## Architecture

- `src/ui/` — Dioxus Desktop UI ([`onboarding.rs`](src/ui/onboarding.rs), `sidebar.rs`, `popup.rs`, `cards.rs`, `preview_modal.rs`, `settings.rs`, `shortcuts_ui.rs`, `command_palette.rs`, `versions.rs`, `paste_kits.rs`, `rules.rs`, `timeline.rs`, `stats.rs`)
- `src/app/` — `AppService`, privacy filtering, retention cleanup, diffs, inspector, rules engine, and image redaction
- `src/clipboard/` — Wayland (`wl-clipboard`) + XWayland/X11 (`x11rb`) adapters and content/sensitive detectors
- `src/storage/` — SQLite database, migrations, FTS5 full-text index, SHA-256 image asset store, and JSON/SQLite backup
- `src/system/` — Live OS theme detection (`theme.rs`), environment diagnostics (`diagnostics.rs`), click-to-paste (`paste.rs`), GNOME shortcuts (`shortcuts.rs`), XDG autostart, notifications, and single-instance lock

## Clipboard & Desktop Support

- **Database & Network Security**: ClipCraft stores 100% of clipboard data locally in SQLite under your XDG user directory without remote sync or plaintext network listeners (full-disk LUKS encryption is recommended if storing sensitive work snippets). See [`SECURITY.md`](SECURITY.md) for responsible vulnerability reporting.
- **License**: Governed by the **ClipCraft Project-Only Source-Available License, Version 1.0** — see [`LICENSE`](LICENSE) *(source-available, project-restricted; not an OSI-approved open-source licence)*. Third-party crates and fonts in `assets/fonts/` remain under their respective upstream licences.

---

## Download ClipCraft

<p align="center">
  <a href="https://github.com/NobinSijo7T/clipcraft/releases">
    <img src="https://img.shields.io/badge/Download-Latest%20Release-0081c0?style=for-the-badge&logo=github&logoColor=white" alt="Download the latest ClipCraft release" />
  </a>
</p>

<p align="center">Choose the release package for your Linux distribution from GitHub Releases.</p>

---

## Contributing

<p align="center">ClipCraft grows through community contributions. Whether you want to improve Smart Search, help integrate OCR, polish the desktop experience, or fix a small bug, your ideas and code are welcome. Start with a good first issue, share feedback, or open a pull request—we’re glad to build this together.</p>

<p align="center">
  <a href="CONTRIBUTING.md">Contributing Guide</a> ·
  <a href="CLA.md">Contributor License Agreement</a> ·
  <a href="SECURITY.md">Security Policy</a>
</p>

<p align="center">External pull requests must follow the <code>test</code>-branch workflow; pull requests from external contributors targeting <code>main</code> are not accepted.</p>

<p align="center">
  <a href="https://buymeacoffee.com/nobinsijo3m">
    <img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me a Coffee" height="48" />
  </a>
</p>

<p align="center"><a href="THIRD_PARTY_NOTICES.md">View third-party notices and model attributions</a></p>
