# Installing ClipCraft

ClipCraft currently targets 64-bit Fedora/RPM and Debian/Ubuntu DEB systems. Stable standalone packages are attached to the [GitHub Releases](https://github.com/NobinSijo7T/clipcraft/releases) page. Successful `main` builds also create a rolling prerelease for development testing; those packages are unsigned and are not stable installations.

## Install a release package

Download the package for your distribution from the desired stable release, then install it from the download directory:

```bash
# Fedora and other DNF-based distributions
sudo dnf install ./clipcraft-<version>.<architecture>.rpm

# Debian and Ubuntu
sudo apt install ./clipcraft_<version>_amd64.deb
```

Replace the example filenames with the exact asset name from that release. The package manager resolves the dependencies declared by the package.

## Signed package repositories

The release workflow can publish signed DNF and APT repositories on GitHub Pages. Repository publishing requires maintainer configuration described in [RELEASE_PROCESS.md](RELEASE_PROCESS.md). Until a stable release links to a live repository setup page, the signed repositories are not available; install or update from the standalone release assets instead.

Once available, follow the repository setup instructions linked from the stable release. They provide the current signed repository configuration and public signing key. Do not trust a key or repository configuration obtained from an unofficial source.

## Data and privacy

Installing or updating a package does not remove ClipCraft's user data. Clipboard history and settings stay in the local user data directory. Optional update checks are disabled by default and only request public stable-release metadata from GitHub; see [UPDATING.md](UPDATING.md) and [SECURITY.md](SECURITY.md).
