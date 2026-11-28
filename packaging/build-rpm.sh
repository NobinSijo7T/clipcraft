#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NAME="$(awk -F'"' '/^name = / { print $2; exit }' "${ROOT_DIR}/Cargo.toml")"
VERSION="$(awk -F'"' '/^version = / { print $2; exit }' "${ROOT_DIR}/Cargo.toml")"
PKG_RELEASE="${PKG_RELEASE:-1}"
RPMBUILD_DIR="${ROOT_DIR}/target/rpmbuild"
TARBALL="${RPMBUILD_DIR}/SOURCES/${NAME}-${VERSION}.tar.gz"

mkdir -p "${RPMBUILD_DIR}"/{BUILD,RPMS,SOURCES,SPECS,SRPMS,tmp} "${ROOT_DIR}/dist"

# Create source tarball including Cargo.lock
TMP_STAGE="$(mktemp -d)"
trap 'rm -rf "${TMP_STAGE}"' EXIT

mkdir -p "${TMP_STAGE}/${NAME}-${VERSION}"
rsync -a \
    --exclude='target' \
    --exclude='dist' \
    --exclude='.git' \
    "${ROOT_DIR}/" "${TMP_STAGE}/${NAME}-${VERSION}/"

tar -C "${TMP_STAGE}" -czf "${TARBALL}" "${NAME}-${VERSION}"

rpmbuild \
    --define "_topdir ${RPMBUILD_DIR}" \
    --define "_tmppath ${RPMBUILD_DIR}/tmp" \
    --define "pkg_version ${VERSION}" \
    --define "pkg_release ${PKG_RELEASE}" \
    -bb "${ROOT_DIR}/packaging/clipcraft.spec"

BUILT_RPM="$(find "${RPMBUILD_DIR}/RPMS" -name "${NAME}-${VERSION}-*.rpm" | head -n 1)"
RPM_FILENAME="$(basename "${BUILT_RPM}")"
cp -f "${BUILT_RPM}" "${ROOT_DIR}/dist/${RPM_FILENAME}"
echo "Built RPM: ${ROOT_DIR}/dist/${RPM_FILENAME}"
