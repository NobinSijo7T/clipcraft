# Security Policy

## Scope & Security Model

**ClipCraft** handles sensitive desktop clipboard data, screenshots, file references, and developer snippets locally on Linux (Wayland and X11/XWayland). Security and privacy are foundational design constraints:

- **Local-only storage:** All clipboard history, FTS5 indexes, and deduplicated images stay in local XDG user storage (`clipcraft.db` and local image directory). ClipCraft does not run network listeners or transmit clipboard data externally.
- **Optional update checks:** Disabled by default. When enabled, ClipCraft makes a bounded HTTPS request to the official GitHub Releases API for public stable-release metadata. The request contains no clipboard contents, settings, or credentials; GitHub will receive the user's network address as part of normal HTTPS traffic. Responses are size- and time-limited, parsed as stable semantic versions, and never executed. Updates are not downloaded or installed automatically.
- **Package trust:** Release packages, checksums, and RPM/APT repository metadata are intended to be signed by the maintainer's protected release key. Verify assets and signing keys using the official release instructions. Repository publishing remains unavailable until GitHub Pages and the protected `stable-release` environment are configured; see [RELEASE_PROCESS.md](RELEASE_PROCESS.md).
- **Built-in protections:** Private Mode pauses capture immediately; application exclusions skip configured apps; sensitive content detectors identify private keys, passwords, JWTs, and API tokens; **Terminal Paste Guard** warns before copying multiline or destructive commands; screenshot redaction lets users pixelate, blur, or mask regions locally.
- **Encryption note:** Optional SQLCipher database encryption is not enabled by default; users handling sensitive workloads should use full-disk encryption (such as LUKS).

---

## Reporting a Vulnerability (Private Disclosure Only)

**Please do not open a public GitHub issue or publish exploit details for suspected security or privacy vulnerabilities.**

ClipCraft uses private disclosure so vulnerabilities can be verified, patched, and released in `.rpm` and `.deb` packages before public disclosure.

### Primary Private Channel

- **GitHub Private Vulnerability Reporting:** Use **Security → Advisories → Report a vulnerability** on the official repository (`https://github.com/NobinSijo7T/clipcraft/security/advisories/new`) if enabled by the repository owner.
- **Maintainer Notice:** **[CONFIRMATION / SETUP REQUIRED: Repository owner (`NobinSijo7T`) must ensure GitHub Private Vulnerability Reporting is enabled in repository Settings → Code security and analysis, and configure an explicit private security email contact here (`[INSERT PRIVATE SECURITY CONTACT EMAIL]`) if external email reporting is desired.]**

### What to Include in Your Report

To help maintainers reproduce and resolve issues quickly without exposing real secrets:

1. ClipCraft version (`clipcraft --help` / `Cargo.toml` version) and Linux distribution / desktop session (`Wayland`, `XWayland`, or `X11`).
2. Clear description of the vulnerability and security impact (e.g., private-mode bypass, exclusion bypass, path traversal, shell/command injection, HTML sanitization bypass, or unintended clipboard exposure).
3. Minimal reproduction steps using **synthetic placeholder data**—never attach real passwords, keys, tokens, or personal clipboard contents.
4. Any suggested fix or affected source module (`src/app/`, `src/clipboard/`, `src/storage/`, `src/system/`, `src/ui/`).

---

## Handling Security Fixes Internally

- Do not commit real credentials, tokens, keys, or sensitive clipboard dumps into tests, issues, screenshots, or commits.
- Security fixes for contributors follow the same strict review and testing expectations as general contributions, **except** maintainers may stage coordinated private patches before merging into `test` and promoting to `main` for release builds.
- Never bypass Wayland compositor isolation, X11 permission boundaries, or OS security controls to implement features or workarounds.
