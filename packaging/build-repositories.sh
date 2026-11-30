#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/gpg-signing.sh"

if [ "$#" -ne 4 ]; then
    echo "Usage: $0 RPM_FILE DEB_FILE OUTPUT_DIR PASSPHRASE_FILE" >&2
    exit 2
fi

RPM_FILE="$(realpath "$1")"
DEB_FILE="$(realpath "$2")"
OUTPUT_DIR="$(realpath -m "$3")"
GPG_PASSPHRASE_FILE="$(realpath "$4")"
REPO_URL="${PACKAGE_REPO_BASE_URL:-}"
SIGNING_KEY_ID="${PACKAGE_SIGNING_KEY_ID:-}"
RUNNER_TEMP_DIR="$(realpath "${RUNNER_TEMP:?RUNNER_TEMP must contain the temporary signing directory}")"

if [ ! -s "${RPM_FILE}" ] || [ ! -s "${DEB_FILE}" ]; then
    echo "ERROR: both package files must exist and be non-empty" >&2
    exit 1
fi
if [ -z "${REPO_URL}" ] || ! [[ "${REPO_URL}" =~ ^https://[A-Za-z0-9.-]+(:[0-9]+)?(/[A-Za-z0-9._~/-]*)?$ ]]; then
    echo "ERROR: PACKAGE_REPO_BASE_URL must be a configured HTTPS base URL" >&2
    exit 1
fi
if [ -z "${SIGNING_KEY_ID}" ] || ! [[ "${SIGNING_KEY_ID}" =~ ^([A-Fa-f0-9]{40}|[A-Fa-f0-9]{64})$ ]]; then
    echo "ERROR: PACKAGE_SIGNING_KEY_ID must be the full GPG key fingerprint" >&2
    exit 1
fi
case "${GPG_PASSPHRASE_FILE}" in
    "${RUNNER_TEMP_DIR}"/*) ;;
    *)
        echo "ERROR: the passphrase file must be stored under RUNNER_TEMP" >&2
        exit 1
        ;;
esac
if [ ! -s "${GPG_PASSPHRASE_FILE}" ] || [ "$(stat -c '%a' "${GPG_PASSPHRASE_FILE}")" != "600" ]; then
    echo "ERROR: the passphrase file must exist with owner-only permissions (0600)" >&2
    exit 1
fi
if [ -z "${GNUPGHOME:-}" ] || [ "$(stat -c '%a' "${GNUPGHOME}")" != "700" ]; then
    echo "ERROR: GNUPGHOME must be a temporary keyring with owner-only permissions (0700)" >&2
    exit 1
fi
if [ -n "$(find "${OUTPUT_DIR}" -mindepth 1 -maxdepth 1 -print -quit 2>/dev/null || true)" ]; then
    echo "ERROR: output directory must be empty" >&2
    exit 1
fi

REPO_URL="${REPO_URL%/}"
DEB_ARCH="$(dpkg-deb -f "${DEB_FILE}" Architecture)"
if [ "${DEB_ARCH}" != "amd64" ]; then
    echo "ERROR: the APT repository currently supports amd64 packages only" >&2
    exit 1
fi
if ! gpg --homedir "${GNUPGHOME}" --batch --list-secret-keys "${SIGNING_KEY_ID}" >/dev/null 2>&1; then
    echo "ERROR: the configured GPG signing key is not available" >&2
    exit 1
fi

mkdir -p \
    "${OUTPUT_DIR}/keys" \
    "${OUTPUT_DIR}/rpm" \
    "${OUTPUT_DIR}/apt/pool/main/c/clipcraft" \
    "${OUTPUT_DIR}/apt/dists/stable/main/binary-${DEB_ARCH}"

cp "${RPM_FILE}" "${OUTPUT_DIR}/rpm/"
cp "${DEB_FILE}" "${OUTPUT_DIR}/apt/pool/main/c/clipcraft/"
gpg --homedir "${GNUPGHOME}" --batch --export "${SIGNING_KEY_ID}" > "${OUTPUT_DIR}/keys/clipcraft-signing-key.gpg"
gpg --homedir "${GNUPGHOME}" --batch --armor --export "${SIGNING_KEY_ID}" > "${OUTPUT_DIR}/keys/clipcraft-signing-key.asc"

cat > "${OUTPUT_DIR}/clipcraft.repo" <<EOF
[clipcraft]
name=ClipCraft stable packages
baseurl=${REPO_URL}/rpm/
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=${REPO_URL}/keys/clipcraft-signing-key.asc
EOF

cat > "${OUTPUT_DIR}/apt/clipcraft.sources" <<EOF
Types: deb
URIs: ${REPO_URL}/apt
Suites: stable
Components: main
Architectures: ${DEB_ARCH}
Signed-By: /usr/share/keyrings/clipcraft-archive-keyring.gpg
EOF

cat > "${OUTPUT_DIR}/apt/apt-ftparchive.conf" <<EOF
APT::FTPArchive::Release {
  Origin "ClipCraft";
  Label "ClipCraft";
  Suite "stable";
  Codename "stable";
  Architectures "${DEB_ARCH}";
  Components "main";
  Description "ClipCraft stable package repository";
};
EOF

createrepo_c "${OUTPUT_DIR}/rpm"
gpg_sign --local-user "${SIGNING_KEY_ID}" --armor --detach-sign \
    --output "${OUTPUT_DIR}/rpm/repodata/repomd.xml.asc" \
    "${OUTPUT_DIR}/rpm/repodata/repomd.xml"

rpm --import "${OUTPUT_DIR}/keys/clipcraft-signing-key.asc"
rpmkeys --checksig --verbose "${OUTPUT_DIR}"/rpm/*.rpm
gpgv --keyring "${OUTPUT_DIR}/keys/clipcraft-signing-key.gpg" \
    "${OUTPUT_DIR}/rpm/repodata/repomd.xml.asc" \
    "${OUTPUT_DIR}/rpm/repodata/repomd.xml"

(
    cd "${OUTPUT_DIR}/apt"
    dpkg-scanpackages --arch "${DEB_ARCH}" pool > "dists/stable/main/binary-${DEB_ARCH}/Packages"
    gzip --no-name --best -c "dists/stable/main/binary-${DEB_ARCH}/Packages" \
        > "dists/stable/main/binary-${DEB_ARCH}/Packages.gz"
    apt-ftparchive -c apt-ftparchive.conf release dists/stable > dists/stable/Release
)

gpg_sign --local-user "${SIGNING_KEY_ID}" \
    --clearsign --output "${OUTPUT_DIR}/apt/dists/stable/InRelease" \
    "${OUTPUT_DIR}/apt/dists/stable/Release"
gpg_sign --local-user "${SIGNING_KEY_ID}" --armor --detach-sign \
    --output "${OUTPUT_DIR}/apt/dists/stable/Release.gpg" \
    "${OUTPUT_DIR}/apt/dists/stable/Release"
gpgv --keyring "${OUTPUT_DIR}/keys/clipcraft-signing-key.gpg" \
    "${OUTPUT_DIR}/apt/dists/stable/InRelease"
gpgv --keyring "${OUTPUT_DIR}/keys/clipcraft-signing-key.gpg" \
    "${OUTPUT_DIR}/apt/dists/stable/Release.gpg" \
    "${OUTPUT_DIR}/apt/dists/stable/Release"

cat > "${OUTPUT_DIR}/index.html" <<EOF
<!doctype html>
<html lang="en">
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>ClipCraft package repositories</title>
  <h1>ClipCraft stable package repositories</h1>
  <p>Packages are signed and repository metadata is verified by DNF or APT.</p>
  <p>Before setup, compare the signing key fingerprint with the one published in the corresponding stable GitHub Release notes.</p>
  <h2>Fedora and DNF</h2>
  <p>Save <a href="clipcraft.repo">clipcraft.repo</a> to <code>/etc/yum.repos.d/clipcraft.repo</code>, then install or update ClipCraft:</p>
  <pre><code>sudo dnf install clipcraft
sudo dnf upgrade --refresh clipcraft</code></pre>
  <h2>Debian and Ubuntu</h2>
  <p>Install the <a href="keys/clipcraft-signing-key.gpg">APT signing key</a> as <code>/usr/share/keyrings/clipcraft-archive-keyring.gpg</code> and save <a href="apt/clipcraft.sources">clipcraft.sources</a> to <code>/etc/apt/sources.list.d/clipcraft.sources</code>, then run:</p>
  <pre><code>sudo apt update
sudo apt install clipcraft
sudo apt install --only-upgrade clipcraft</code></pre>
  <ul>
    <li><a href="clipcraft.repo">DNF repository configuration</a></li>
    <li><a href="apt/clipcraft.sources">APT source configuration</a></li>
    <li><a href="keys/clipcraft-signing-key.asc">RPM signing key</a></li>
    <li><a href="keys/clipcraft-signing-key.gpg">APT keyring</a></li>
  </ul>
</html>
EOF
