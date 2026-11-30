# Security Policy

## Scope & Security Model

**ClipCraft** handles sensitive desktop clipboard data, screenshots, file references, and developer snippets locally on Linux (Wayland and X11/XWayland). Security and privacy are foundational design constraints:

- **Local-only storage:** All clipboard history, FTS5 indexes, and deduplicated images stay in local XDG user storage (`clipcraft.db` and local image directory). ClipCraft does not run network listeners or transmit clipboard data externally.
- **Optional update checks:** Disabled by default. When enabled, ClipCraft makes a bounded HTTPS request to the official GitHub Releases API for public stable-release metadata. The request contains no clipboard contents, settings, or credentials; GitHub will receive the user's network address as part of normal HTTPS traffic. Responses are size- and time-limited, parsed as stable semantic versions, and never executed. Updates are not downloaded or installed automatically.
- **Package trust:** Release packages, checksums, and RPM/APT repository metadata are intended to be signed by the maintainer's protected release key. Verify assets and signing keys using the official release instructions. Repository publishing remains unavailable until GitHub Pages and the protected `stable-release` environment are configured; see [RELEASE_PROCESS.md](RELEASE_PROCESS.md).
- **Built-in protections:** Private Mode pauses capture immediately; application exclusions skip configured apps; sensitive content detectors identify private keys, passwords, JWTs, and API tokens; **Terminal Paste Guard** warns before copying multiline or destructive commands; screenshot redaction lets users pixelate, blur, or mask regions locally.
- **Database encryption:** ClipCraft does not encrypt its SQLite database. Protect the device with full-disk encryption (such as LUKS), and use operating-system account permissions to protect the local data directory.

---

## Reporting a Security Issue (Temporary Public Intake)

Until a private reporting channel is available, use the [Security Report issue form](https://github.com/NobinSijo7T/clipcraft/issues/new?template=security_report.md). GitHub Issues are public. Do not include secrets, private clipboard data, personal data, detailed exploit instructions, or proof-of-concept code that could put users at risk.

For a suspected issue that could expose user data or enable an active attack, report only a brief, non-sensitive summary through the form and ask the maintainer there for a private follow-up channel before sharing technical details.

### What to Include

1. ClipCraft version and Linux distribution / desktop session (`Wayland`, `XWayland`, or `X11`).
2. A brief description of the impact, such as unintended clipboard exposure or a privacy-control bypass.
3. Safe reproduction notes using synthetic placeholder data only.
4. Any suggested fix or affected source module, if known.

---

## Handling Security Fixes Internally

- Do not post real credentials, tokens, keys, sensitive clipboard dumps, or actionable exploit details in public issues, tests, screenshots, or commits.
- Security fixes for contributors follow the same strict review and testing expectations as general contributions, **except** maintainers may stage coordinated private patches before merging into `test` and promoting to `main` for release builds.
- Never bypass Wayland compositor isolation, X11 permission boundaries, or OS security controls to implement features or workarounds.
