# Updating ClipCraft

ClipCraft does not download or install application updates automatically. Update checks only identify a newer stable release and link to its official GitHub release page; development prereleases from `main` are not offered by the checker. Install the matching RPM or DEB yourself, or use the signed package repository once it is configured and linked from the release.

## Optional update checks

- Checks are disabled by default and can be enabled during onboarding or under **Settings → General → Updates**.
- Automatic checks run at app startup, no more than once every 24 hours. A manual check is available in the same settings section and does not require the automatic-check preference.
- Only published stable `vMAJOR.MINOR.PATCH` releases are considered. Drafts and prereleases are ignored.
- A notification is shown for a newly discovered version only when app notifications are enabled. The Updates settings section also displays the installed version, latest known stable version, release notes, and the last check time.
- Disabling automatic checks invalidates an in-flight result. It does not remove cached release information or affect manual checks.

The check requests public release metadata from `api.github.com` over HTTPS. It has a 10-second total timeout and a 1 MiB response limit; it does not send clipboard contents, settings, or credentials. Network failures are shown in the Updates settings section and do not prevent normal use.

## Install an update

For a standalone installation, download the matching package from the official [GitHub Releases](https://github.com/NobinSijo7T/clipcraft/releases) page and install it with DNF or APT:

```bash
sudo dnf install ./clipcraft-<version>.<architecture>.rpm
sudo apt install ./clipcraft_<version>_amd64.deb
```

Use the command appropriate for your distribution and the exact asset filename. For a signed repository installation, follow the setup and update commands linked from the current stable release. The repository must be configured before commands such as `sudo dnf upgrade clipcraft` or `sudo apt install --only-upgrade clipcraft` can work.

Updates preserve user data. Back up important data before changing package sources or installing packages from an untrusted source.
