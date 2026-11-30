# Stable release and package repository process

Stable releases are produced by [`.github/workflows/build.yml`](.github/workflows/build.yml). For a successful `main` build, the workflow uses the Cargo version as the stable tag, creates the matching `vMAJOR.MINOR.PATCH` tag, builds and tests RPM and DEB packages, signs the packages and repository metadata, deploys the repositories, and only then publishes the stable GitHub Release. It publishes only when the version tag is unused or already points to that commit for recovery. Later commits with the same Cargo version do not create another release; bump the version in `Cargo.toml` for the next stable release.

The workflow also supports manually pushed `vMAJOR.MINOR.PATCH` tags. Such a tag must match the Cargo version and point to a commit reachable from `main`. Stable releases require the protected signing environment; future main builds no longer publish development prereleases. Previously published previews remain on GitHub as historical releases.

## One-time maintainer configuration

Before creating a stable release, configure all of the following:

1. Enable GitHub Pages for the repository with GitHub Actions as the publishing source and HTTPS enabled.
2. Create the protected GitHub Actions environment named `stable-release`. Require maintainer approval for deployments and allow the protected `main` branch and approved stable release tags. Signing secrets are referenced only by the stable-release job, not by pull-request workflows.
3. Add the environment secret `PACKAGE_SIGNING_KEY` containing the ASCII-armored, passphrase-protected private key used for RPM packages, APT metadata, and checksums. Keep it private and do not commit it.
4. Add the environment secret `PACKAGE_SIGNING_KEY_PASSPHRASE` containing that dedicated key's passphrase. The workflow writes it to a mode-0600 file under `RUNNER_TEMP`, uses loopback pinentry for signing, and removes the file and temporary keyring on exit.
5. Add the environment variable `PACKAGE_SIGNING_KEY_ID` containing the key's full 40- or 64-character hexadecimal fingerprint. The workflow verifies it against the imported key and publishes this fingerprint in release notes.
6. Add the environment variable `PACKAGE_REPO_BASE_URL` containing the exact HTTPS GitHub Pages URL. The workflow compares it with the deployed Pages URL and fails before publishing the stable release if they differ.
7. Configure repository rules to protect `main` and prevent moving published `v*` tags. Allow the stable-release workflow's `GITHUB_TOKEN` to create version tags, either through ruleset bypass permissions or equivalent repository settings. Require the validation and package-build checks before merging to `main`.
8. Verify that GitHub Actions has permission to upload Pages artifacts and deploy Pages. The workflow requests `contents: write`, `pages: write`, and `id-token: write` only for the protected release job.

Signing credentials, the actual Pages URL, environment protection, and tag rules are repository-owner configuration; they cannot be supplied by code in this repository. The protected release job validates detached signing, RPM signing, APT metadata signatures, key fingerprint, and generated signature verification before deployment. Do not create a release until each item has been configured and verified.

## Release checklist

1. Update `Cargo.toml` to the intended stable version and ensure package metadata and release notes are current.
2. Merge the reviewed version bump into `main`; confirm validation, package-build, and upgrade-test jobs pass.
3. Approve the `stable-release` environment deployment only after reviewing the workflow run and commit. The workflow creates the matching version tag, for example `v1.2.3`.
4. Confirm the GitHub Release is published with the ClipCraft product description, changelog, install instructions, RPM/DEB assets, SHA-256 checksums and signature, and SBOM. Confirm GitHub Pages deployment contains signed repository metadata.
5. Verify fresh install and upgrade instructions from a clean supported Fedora and Debian/Ubuntu system.

The workflow keeps the three most recently published stable GitHub Releases and deletes older release records and assets. It retains Git tags. The Pages repository is rebuilt with the current stable package; previous package files remain available only while their GitHub Releases are retained.

## Recovery

If validation, signing, or deployment fails, the workflow does not publish the stable GitHub Release. Fix the underlying cause and rerun the workflow after checking whether a version tag, Pages deployment, or draft release was partially created. For rollback, install the desired retained package from its stable GitHub Release and verify the resulting version. Never replace or move a published stable tag.
