# Stable release and package repository process

Stable releases are produced by [`.github/workflows/build.yml`](.github/workflows/build.yml). A `vMAJOR.MINOR.PATCH` tag must match the Cargo version and point to a commit reachable from `main`. The workflow validates source, builds RPM and DEB packages, tests installation/upgrades, signs the packages and repository metadata, deploys the repositories, and only then publishes the GitHub Release.

Every successful `main` build also publishes a rolling, unsigned `main` prerelease with RPM/DEB packages and checksums for development testing. The workflow retains only the newest such preview release; its Git tag remains. These previews are clearly marked, are not signed, and are excluded from stable update checks.

## One-time maintainer configuration

Before creating a stable release, configure all of the following:

1. Enable GitHub Pages for the repository with GitHub Actions as the publishing source and HTTPS enabled.
2. Create the protected GitHub Actions environment named `stable-release`. Require maintainer approval for deployments and restrict its deployment branches/tags to approved stable release tags. Signing secrets are referenced only by this tag-gated job, not by pull-request workflows.
3. Add the environment secret `PACKAGE_SIGNING_KEY` containing the ASCII-armored, passphrase-protected private key used for RPM packages, APT metadata, and checksums. Keep it private and do not commit it.
4. Add the environment secret `PACKAGE_SIGNING_KEY_PASSPHRASE` containing that dedicated key's passphrase. The workflow writes it to a mode-0600 file under `RUNNER_TEMP`, uses loopback pinentry for signing, and removes the file and temporary keyring on exit.
5. Add the environment variable `PACKAGE_SIGNING_KEY_ID` containing the key's full 40- or 64-character hexadecimal fingerprint. The workflow verifies it against the imported key and publishes this fingerprint in release notes.
6. Add the environment variable `PACKAGE_REPO_BASE_URL` containing the exact HTTPS GitHub Pages URL. The workflow compares it with the deployed Pages URL and fails before publishing the stable release if they differ.
7. Configure repository rules to protect `main` and restrict creation or update of `v*` tags to authorized maintainers. Require the validation, package-build, upgrade-test, and release-tag checks before accepting a stable release.
8. Verify that GitHub Actions has permission to upload Pages artifacts and deploy Pages. The workflow requests `contents: write`, `pages: write`, and `id-token: write` only for the protected release job.

Signing credentials, the actual Pages URL, environment protection, and tag rules are repository-owner configuration; they cannot be supplied by code in this repository. The protected release job validates detached signing, RPM signing, APT metadata signatures, key fingerprint, and generated signature verification before deployment. Do not create a release until each item has been configured and verified.

## Release checklist

1. Update `Cargo.toml` to the intended stable version and ensure package metadata and release notes are current.
2. Merge the reviewed release commit into `main`; confirm required CI and package checks pass.
3. Create and push the matching annotated tag, for example `v1.2.3`.
4. Approve the `stable-release` environment deployment only after reviewing the workflow run, commit, and tag.
5. Confirm the GitHub Release is published with RPM/DEB assets, SHA-256 checksums and signature, SBOM, and changelog. Confirm GitHub Pages deployment contains signed repository metadata.
6. Verify fresh install and upgrade instructions from a clean supported Fedora and Debian/Ubuntu system.

The workflow keeps the three most recently published stable GitHub Releases and deletes older release records and assets. It retains Git tags. The Pages repository is rebuilt with the current stable package; previous package files remain available only while their GitHub Releases are retained.

## Recovery

If validation, signing, or deployment fails, the workflow does not publish the stable GitHub Release. Fix the underlying cause and rerun from an authorized tag/commit after checking whether Pages or a draft release was partially updated. For rollback, install the desired retained package from its stable GitHub Release and verify the resulting version. Never replace or move a published stable tag.
