# Contributing to ClipCraft

Thank you for your interest in improving **ClipCraft**! Please read this document—together with [`LICENSE`](LICENSE), [`CLA.md`](CLA.md), and [`SECURITY.md`](SECURITY.md)—before starting work.

---

## A. About ClipCraft & Project Priorities

**ClipCraft** is a native, local-first Linux desktop clipboard manager built in **Rust** with **Dioxus Desktop**, **GTK / WebKitGTK**, **SQLite + FTS5**, and dedicated **Wayland** and **X11/XWayland** adapters.

Every contribution must respect ClipCraft's core engineering priorities:

1. **Privacy & Security First:** Clipboard history often contains secrets, tokens, internal URLs, and screenshots. Never log clipboard data, never transmit clipboard contents externally, and never weaken Private Mode or app exclusions.
2. **Low Resource Footprint:** ClipCraft runs as a background desktop utility. Contributors must minimise idle RAM, idle CPU, polling overhead, and startup cost.
3. **Reliability Across Linux Desktops:** Support both Wayland (`wl-clipboard`) and X11/XWayland (`x11rb`) cleanly without hard-coding GNOME-only assumptions unless safely scoped.
4. **Focused Craft:** Improve ClipCraft cleanly without adding bloated dependencies, speculative abstractions, or unnecessary UI complexity.

> **Important Licensing Reminder:** ClipCraft is governed by the **ClipCraft Project-Only Source-Available License, Version 1.0** (`LICENSE`), **not** an OSI-approved open-source licence. You may study, build, modify, and contribute to ClipCraft, but you may not extract or reuse ClipCraft source code in unrelated projects without prior written permission.

---

## B. Mandatory Branch & Fork Policy (`test` vs. `main`)

ClipCraft enforces a strict two-tier branch model:

| Branch | Role | Who Can Target / Merge |
| --- | --- | --- |
| **`test`** | Integration & contributor target branch | **All external contributor PRs must target `test`.** Merged by maintainers after review & CI pass. |
| **`main`** | Stable production & release branch | **Maintainer-only.** Receives tested release promotions from `test`. |

> **WARNING:** **Pull requests targeting `main` from external contributors will not be accepted. Please change the base branch to `test`.**

### Important Note About GitHub Forks & Default Branches

GitHub forks are repository copies, not isolated branch downloads. GitHub's **"Copy the default branch only"** checkbox on the Fork dialog copies **whichever branch is currently configured as the upstream repository's default branch**—it does **not** let a contributor pick an arbitrary non-default branch during forking.

- If the repository owner has set `test` as the repository's default branch, checking **"Copy the default branch only"** forks `test`.
- **Current Repository State:** As inspected (`git branch -a`), only `main` currently exists on the repository. Until the repository owner creates `test` and configures `test` as GitHub's default branch (or if you need to work strictly from `test` today), you should either:
  1. **Uncheck "Copy the default branch only"** when forking on GitHub so `test` is available in your fork, **or**
  2. Use the **`git clone --single-branch --branch test`** procedure below once `test` exists upstream.

### Workflow 1: Using a GitHub Fork (Standard Contributor Flow)

1. Open the official repository: `https://github.com/NobinSijo7T/clipcraft`.
2. Click **Fork** on GitHub.
   - If `test` is already set as the repository's default branch, you may leave **"Copy the default branch only"** checked.
   - Otherwise, uncheck **"Copy the default branch only"** so your fork includes `test`.
3. Clone your fork locally and connect `upstream`:

```bash
# Clone your fork (replace <YOUR_GITHUB_USERNAME> with your username)
git clone https://github.com/<YOUR_GITHUB_USERNAME>/clipcraft.git
cd clipcraft

# Add the official ClipCraft repository as upstream
git remote add upstream https://github.com/NobinSijo7T/clipcraft.git

# Fetch upstream branches
git fetch upstream

# Ensure your local test branch tracks upstream/test
git checkout -B test upstream/test
```

4. Always sync your fork's `test` branch with `upstream/test` before starting new work:

```bash
git checkout test
git pull upstream test
git push origin test
```

5. Create a descriptive branch from `test`, commit your work, and push to your fork:

```bash
git checkout -b fix/wayland-image-dedup
# ... edit, format, clippy, and test ...
git add <changed-files>
git commit -m "fix: avoid re-encoding identical gtk clipboard frames"
git push origin fix/wayland-image-dedup
```

6. Open a **Pull Request** on GitHub against `NobinSijo7T/clipcraft`:
   - **Base repository:** `NobinSijo7T/clipcraft`
   - **Base branch:** **`test`** *(NEVER `main`)*
   - **Head branch:** `<YOUR_GITHUB_USERNAME>/clipcraft:<your-branch>`

### Workflow 2: Single-Branch Clone Alternative (Working Directly From `test`)

If you want only the `test` branch locally without downloading unrelated branch history:

```bash
# Clone only the test branch from upstream (or your fork URL)
git clone --single-branch --branch test https://github.com/NobinSijo7T/clipcraft.git
cd clipcraft

# Verify remotes and active branch
git remote -v
git branch

# Keep test up to date
git checkout test
git pull origin test

# Branch from test for your contribution
git checkout -b feature/your-feature-name

# Stage and commit your changes
git add <changed-files>
git commit -m "feat: describe your change"

# Push to your fork (configure your fork remote if cloned from upstream)
git remote add fork https://github.com/<YOUR_GITHUB_USERNAME>/clipcraft.git
git push fork feature/your-feature-name
```

### Maintainer-Only Promotion (`test` -> `main`)

External contributors **never** open PRs into `main`. Maintainers periodically test `test` end-to-end (including Fedora `.rpm` and Debian/Ubuntu `.deb` packaging verification) and promote `test` into `main` for versioned releases.

---

## C. Pull Request Rules

Every external contributor pull request **must**:

1. **Target `test`** (never `main`).
2. Use a clear, scoped **title** following Conventional Commit style.
3. Explain **what problem is solved** and **why** the approach is appropriate.
4. Describe the **implementation details** across affected modules (`src/ui/`, `src/app/`, `src/clipboard/`, `src/storage/`, `src/system/`, `packaging/`, etc.).
5. Include concrete **testing evidence** (commands run locally and outputs/counts observed).
6. Document **security and privacy implications** (especially clipboard logging, sensitive filters, Private Mode, excluded apps, HTML/shell handling, and disk writes).
7. Quantify **performance impact**, including idle/active **CPU and RAM** implications.
8. Include **screenshots or short recordings** for visible UI/UX changes (ensuring no real personal secrets appear in screenshots).
9. Document **SQLite schema migrations** and upgrade/rollback safety if `src/storage/` changes.
10. Justify **any new crate or system dependency** (see Section H).

---

## D. Contribution Categories & Architecture Discussion

You may contribute to any of the following areas:

- **Bug Fixes:** Clipboard capture edge cases, deduplication, search/FTS5 edge bugs, UI glitches, or resource leaks.
- **UI/UX Improvements:** Dioxus components in `src/ui/` and stylesheet tokens/layout in `assets/style.css` following `DESIGN.md`.
- **New Features:** Developer tools, inspector decoders, Paste Kits, rules, shortcuts, or onboarding enhancements.
- **Performance Improvements:** Reducing idle CPU/RAM, thumbnail caching memory bounds, SQLite query indexing, and avoiding redundant image decoding.
- **Security Fixes:** Coordinate private vulnerability fixes first via [`SECURITY.md`](SECURITY.md).
- **Documentation:** `README.md`, user guides, CLI docs, and inline docstrings.
- **Linux Compatibility & Display Backends:** Wayland compositors (`wl-clipboard`, `wtype`, `ydotool`), XWayland/X11 (`x11rb`, `xclip`, `xdotool`, `xprop`), GNOME/KDE/compositor quirks.
- **RPM & DEB Packaging:** `packaging/clipcraft.spec`, `packaging/build-rpm.sh`, `packaging/build-deb.sh`, `packaging/debian/control.in`, `packaging/clipcraft.desktop`, and `.github/workflows/`.
- **Testing & Automation:** Unit, migration, detector, CLI, privacy, and packaging tests.

> **Discuss Large Architectural Changes First:** Before writing substantial new subsystems, changing SQLite table topology, switching GUI frameworks, altering default data directories, or introducing AI/background daemons, **open a GitHub Issue or Discussion first** so maintainers can align on scope, RAM/CPU budget, and security.

---

## E. Rust Coding Standards

ClipCraft uses Rust Edition `2021` (`Cargo.toml`). Contributors must adhere to:

- **Formatting & Lints:** All code must pass `rustfmt` and strict `clippy` with warnings treated as errors.
- **Clarity & Modularity:** Keep functions small, focused, and easy to audit; avoid duplicated logic across UI or backend modules.
- **Explicit Error Handling:** Handle `Result` / `Option` cleanly with contextual errors (`thiserror` / typed errors). Do not panic (`unwrap`/`expect`) on user input, malformed clipboard payloads, missing external CLI tools, or corrupt files.
- **Minimal Cloning & Allocations:** Reuse borrows, avoid allocating large strings or image buffers repeatedly in polling/UI render loops, and bound caches (`MAX_THUMB_CACHE_ENTRIES`, query limits).
- **Minimal Dependencies:** Avoid adding crates when `std` or existing dependencies (`rusqlite`, `regex`, `serde_json`, `sha2`, `image`, etc.) already cover the need cleanly.
- **`unsafe` Code Policy:** Minimize `unsafe` strictly to vetted FFI boundaries (such as `libxdo` or required X11 interop). Every `unsafe` block requires a clear `// SAFETY:` comment explaining every invariant and receives heightened maintainer scrutiny.
- **No Secrets:** Never commit API tokens, personal data, private keys, or real clipboard dumps.
- **No Unnecessary Background Loops:** Event-driven listeners (`gtk::Clipboard` `owner-change`, user triggers) are preferred over tight polling loops; background tasks must stay strictly bounded and sleep responsibly.
- **Non-Blocking UI Threads:** Never block the Dioxus / GTK main UI thread on slow file IO, external subprocesses, or heavy image/DB batch work.
- **Tests:** Add focused tests alongside every logic or bug-fix PR.

### Required Local Verification Commands

Verified against `Cargo.toml` and `.github/workflows/build-rpm.yml`:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo check --all-targets
```

*(Note: Packaging scripts also support `cargo build --release --locked`. Ensure `Cargo.lock` stays synchronized whenever dependencies change.)*

---

## F. Performance Requirements

ClipCraft is designed to stay lightweight in the background on Linux laptops and workstations. Every non-trivial PR must evaluate:

- **Idle RAM Usage:** No large static caches or retained raw bitmap buffers without strict bounds (`AppService` caps thumbnail cache entries).
- **Idle CPU Usage:** No busy-waiting or sub-100ms high-frequency polling loops when clipboard state has not changed.
- **Clipboard Capture Latency:** Deduplicate via hashes (`SHA-256` / pixel hashes) before performing expensive PNG encoding or disk writes.
- **Database Query Performance:** Ensure queries use indexes / SQLite `FTS5` cleanly and enforce `LIMIT`/`OFFSET` pagination; check `test_scale_search_latency` for regression impact.
- **UI Responsiveness:** Debounce live search inputs, avoid re-encoding base64 images on every render frame, and avoid blocking GTK event loops.
- **Background Task Frequency:** Reuse existing timers/watchers cleanly instead of spawning new detached OS threads per frame or per event.
- **Image & Attachment Memory:** Downscale or bound thumbnails carefully and enforce configurable storage caps (`max_image_storage_mb`).
- **AI Model Loading & Inference Costs:** ClipCraft currently ships **no bundled AI models** (`Cargo.toml` has zero ML runtime dependencies). Any future opt-in AI proposal must **never** load AI models at startup, introduce permanent high-memory daemon workers, or create unbounded background processing queues, and must provide measurable RAM/latency benchmarks.

Substantial performance-sensitive changes must include **before-and-after measurements** (e.g., `cargo test` timing, memory usage via `/usr/bin/time -v` / `ps`, or micro-benchmarks).

---

## G. Security & Privacy Requirements

Contributors must uphold these non-negotiable rules:

- **Never log clipboard contents** (`tracing::info!`, `println!`, `dbg!`, error strings, or telemetry) — log only safe metadata (e.g., backend name, byte lengths, error categories).
- **Never transmit clipboard data externally** or open unauthenticated network listeners.
- **Respect Private Mode and Excluded Apps:** Never capture or index clipboard entries when `private_mode` is enabled, `monitoring_paused` is set, or the focused app matches user exclusions.
- **Respect Platform Security Boundaries:** Never circumvent Wayland compositor security policies or X11 permissions.
- **Safe Subprocess Handling:** Use `Command::new(...).args([...])` with explicit argument arrays (`Stdio::null()` where appropriate) — never pass unsanitized clipboard text or filenames through `sh -c`.
- **Path & Input Validation:** Validate file paths, sanitize rendered HTML previews, and guard against path traversal in import/export/redaction/backup workflows.
- **Protect Local Storage:** Preserve atomic/safe SQLite writes and non-destructive backups (`backup_database`).
- **Clean Public Artifacts:** Never include personal data, tokens, or private paths in bug reports, screenshots, commit diffs, or unit tests.
- **Private Vulnerability Reporting:** Report security bugs via [`SECURITY.md`](SECURITY.md) rather than public issues.

Security-sensitive PRs must include explicit regression/unit tests proving the boundary holds.

---

## H. Dependency Policy

Before adding any crate to `Cargo.toml` (or any system runtime package to `packaging/clipcraft.spec` / `packaging/debian/control.in`), your PR must justify:

1. **Purpose:** Why existing crates (`std`, `rusqlite`, `regex`, `serde`, `image`, `sha2`, `url`, `x11rb`, `tokio`, `gtk`/`gdk`, `dioxus`) cannot solve the problem cleanly.
2. **Functionality:** Exact scope of what the dependency provides.
3. **Maintenance Status:** Active maintainer history, release cadence, and Rust MSRV compatibility.
4. **Licence:** Exact SPDX licence and compatibility with ClipCraft's packaging and [`LICENSE`](LICENSE) notices.
5. **Security History:** Known RustSec advisories or `unsafe` surface area.
6. **Build & Resource Impact:** Impact on compile time, `Cargo.lock` tree size, stripped binary size, RAM, and idle CPU.

Do **not** pull in heavy crates for small utilities (e.g., string helpers, basic parsing, or one-off formatting) that can be written safely in a few lines of Rust.

---

## I. Database & Linux Compatibility Rules

### Database (`src/storage/`)

- All schema changes must include forward-compatible migrations in `src/storage/migrations.rs` (preserving existing entries, workspaces, folders, tags, snippets, Paste Kits, and settings).
- Never drop or destructively rewrite user clipboard tables without a documented, tested migration path.
- Test both **fresh databases** and **upgrades from prior schema versions** (see `test_v2_to_v3_migration_preserves_existing_data`).
- Account for large databases (`1,000`–`50,000+` entries) and safe error recovery on locked/corrupt inputs.

### Linux Desktop & Packaging Compatibility

- Never assume every user runs GNOME or a single display server; support Wayland, XWayland, and native X11 gracefully with clear fallbacks.
- Test Wayland and X11 behavior where relevant and explicitly note compositor-specific limitations (e.g., `wtype` vs `xdotool`, global shortcut bindings on Sway/Hyprland vs GNOME `gsettings`).
- Do **not** break `packaging/build-rpm.sh`, `packaging/clipcraft.spec`, `packaging/build-deb.sh`, `packaging/debian/control.in`, or `packaging/clipcraft.desktop` installation paths (`/usr/bin/clipcraft`, `/usr/share/applications/`, `/usr/share/icons/hicolor/`).

---

## J. Commit Message Policy

Use clear, descriptive Conventional Commit-style messages:

```text
feat: add clipboard search filters
fix: resolve duplicate clipboard entries
perf: reduce image preview memory usage
security: validate stored image paths
docs: improve installation instructions
refactor: simplify clipboard service
test: add database migration tests
build: improve rpm packaging
ci: add release validation
```

Vague commit messages like `update`, `changes`, `wip`, or `fix` will require rebasing/squashing before merge into `test`.

---

## K. Testing Requirements

Every PR must pass existing checks and add relevant automated coverage:

- **Unit Tests:** All new pure logic (`transforms`, `detector`, `rules`, `paste_guard`, `diff`, `inspector`, `cli`, `redaction`).
- **Storage & Service Tests:** `Database` and `AppService` changes, plus migration tests for schema updates.
- **Regression Tests:** Reproduce the fixed bug in a failing-before / passing-after test whenever feasible.
- **Privacy Tests:** Verify Private Mode, sensitive-content detection, and app-exclusion paths stay isolated.
- **Packaging Validation:** When modifying `packaging/`, verify `./packaging/build-rpm.sh` and/or `./packaging/build-deb.sh` (or CI RPM/DEB validation jobs) succeed cleanly.
- **CI Gates:** All formatting, Clippy, test, and target-branch checks must pass before merge. PRs that break existing tests will not be merged without explicit maintainer approval.

---

## L. Documentation Requirements

Keep project documentation synchronized with code changes. Update `README.md`, onboarding diagnostics/screens, or packaging docs whenever changing:

- Installation steps or Fedora/Debian runtime/build dependencies.
- Configuration options or defaults (`UserSettings`).
- Keyboard shortcuts or CLI flags/subcommands.
- Database paths, export/backup formats, or migration behavior.
- Security/privacy protections or exclusion rules.
- Bundled fonts, icons, or dependency notices.

---

## M. Licence & Ownership Acceptance

By submitting a pull request to ClipCraft:

1. You confirm that your submission is original or that you hold all necessary rights and permissions to submit it.
2. You confirm you have **not** copied code from incompatible, proprietary, or unlicensed third-party sources.
3. You agree to preserve all existing copyright, author, and licence notices.
4. You disclose any third-party crates, code, fonts, icons, or media assets included in your PR.
5. You agree that your Contribution is submitted under the terms of [`CLA.md`](CLA.md) for distribution within ClipCraft under [`LICENSE`](LICENSE), while you retain copyright ownership over original code you independently created.

---

## N. Review, Maintainer Discretion & Acceptance

- Opening a pull request is a proposal for review, **not a guarantee of acceptance**.
- Maintainers may request code changes, additional tests, performance measurements, or documentation updates.
- Maintainers reserve full discretion to close or reject pull requests that conflict with ClipCraft's security, privacy, performance (CPU/RAM), compatibility, licensing, or maintenance goals.
- Maintainers hold final authority over all merges into `test` and all release promotions from `test` into `main`.

---

## O. Maintainer Guide: Manual GitHub Repository Settings

GitHub branch protection, rulesets, and default-branch settings **cannot** be enabled purely by committing Markdown or workflow files. The repository owner (`NobinSijo7T`) should manually configure the following in GitHub (`Settings → Branches / Rulesets` and `Settings → General`):

### 1. Create `test` & Set Default Branch (If Using "Copy the default branch only" Forks)

- Create the `test` branch from `main` on GitHub (`git checkout -b test && git push -u origin test`).
- Under **Settings → General → Default branch**, switch the default branch to **`test`** if you want contributors using GitHub's **"Copy the default branch only"** fork option to clone `test` by default.
- **Implications of setting `test` as default branch:**
  - New pull requests on GitHub default to targeting `test` automatically.
  - Contributors browsing the repository homepage or cloning without `--branch` land on `test` (the active integration branch), while `main` remains untouched for stable production releases and `.rpm`/`.deb` GitHub Releases.
  - Ensure `README.md` clearly points end users seeking stable packaged binaries to **GitHub Releases** (built from `main` / version tags).

### 2. Protect `main` (Stable Release Branch)

Configure a **Branch protection rule** or **Repository Ruleset** targeting `main`:

- **Require a pull request before merging** (allowing only maintainer-driven promotion PRs from `test`).
- **Require approvals** from maintainers / code owners (`>= 1` maintainer approval).
- **Require status checks to pass before merging** (require `.github/workflows/build-rpm.yml` and `.github/workflows/validate-contribution-target.yml`).
- **Restrict who can push to matching branches** (maintainers only; **never** permit external contributors to push or merge directly).
- **Block force pushes** and **block branch deletions**.

### 3. Protect `test` (Contributor Integration Branch)

Configure a **Branch protection rule** or **Repository Ruleset** targeting `test`:

- **Require a pull request before merging** for all external contributions.
- **Require status checks to pass before merging**, including:
  - Target validation (`validate-contribution-target.yml`)
  - Formatting (`cargo fmt --all -- --check`), Clippy (`-D warnings`), tests, and packaging checks (`build-rpm.yml`) — note: update `.github/workflows/build-rpm.yml` trigger if you want `pull_request` checks on open/synchronize PRs into `test` rather than only on `closed`/merged PRs!
- **Require conversation resolution before merging**.
- **Require maintainer review/approval before merging**.
- **Block force pushes** and **block branch deletions**.

### 4. Verify Private Vulnerability Reporting

- Under **Settings → Code security and analysis**, enable **Private vulnerability reporting** so reporters can reach maintainers securely via [`SECURITY.md`](SECURITY.md).
