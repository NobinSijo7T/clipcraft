#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NAME="$(awk -F'"' '/^name = / { print $2; exit }' "${ROOT_DIR}/Cargo.toml")"
RAW_VERSION="$(awk -F'"' '/^version = / { print $2; exit }' "${ROOT_DIR}/Cargo.toml")"
DESCRIPTION="$(awk -F'"' '/^description = / { print $2; exit }' "${ROOT_DIR}/Cargo.toml")"

# Debian versions use '~' instead of '-' for pre-release suffixes
DEB_VERSION="${RAW_VERSION//-/\~}"

if command -v dpkg >/dev/null 2>&1; then
    ARCH="$(dpkg --print-architecture)"
else
    case "$(uname -m)" in
        x86_64)  ARCH="amd64" ;;
        aarch64) ARCH="arm64" ;;
        *)       ARCH="$(uname -m)" ;;
    esac
fi

if [ "${SKIP_CARGO_BUILD:-0}" != "1" ]; then
    cargo build --release --locked --manifest-path "${ROOT_DIR}/Cargo.toml"
fi

BIN_PATH="${ROOT_DIR}/target/release/${NAME}"
if [ ! -s "${BIN_PATH}" ]; then
    echo "ERROR: Release binary not found at ${BIN_PATH}" >&2
    exit 1
fi

MODEL_DIR="${ROOT_DIR}/assets/models"
if [ ! -s "${MODEL_DIR}/semantic/all-minilm-l6-v2/onnx/model_quantized.onnx" ] || [ ! -s "${MODEL_DIR}/semantic/all-minilm-l6-v2/LICENSE" ] || [ ! -s "${MODEL_DIR}/ocr/pp-ocrv5/detection/PP-OCRv5_mobile_det_infer/inference.pdiparams" ] || [ ! -s "${MODEL_DIR}/ocr/pp-ocrv5/recognition/en_PP-OCRv5_mobile_rec_infer/inference.pdiparams" ]; then
    echo "ERROR: Required semantic or OCR model files are missing from ${MODEL_DIR}" >&2
    exit 1
fi

DEB_STAGE="${ROOT_DIR}/target/debbuild/${NAME}_${DEB_VERSION}_${ARCH}"
rm -rf "${DEB_STAGE}"
mkdir -p \
    "${DEB_STAGE}/DEBIAN" \
    "${DEB_STAGE}/usr/bin" \
    "${DEB_STAGE}/usr/share/applications" \
    "${DEB_STAGE}/usr/share/doc/${NAME}" \
    "${DEB_STAGE}/usr/share/${NAME}/models" \
    "${DEB_STAGE}/usr/share/icons/hicolor/128x128/apps" \
    "${ROOT_DIR}/dist"

install -Dm755 "${BIN_PATH}" "${DEB_STAGE}/usr/bin/${NAME}"
install -Dm644 "${ROOT_DIR}/packaging/clipcraft.desktop" "${DEB_STAGE}/usr/share/applications/clipcraft.desktop"
install -Dm644 "${ROOT_DIR}/packaging/icons/clipcraft-128.png" "${DEB_STAGE}/usr/share/icons/hicolor/128x128/apps/clipcraft.png"

if [ -f "${ROOT_DIR}/packaging/icons/clipcraft-256.png" ]; then
    install -Dm644 "${ROOT_DIR}/packaging/icons/clipcraft-256.png" "${DEB_STAGE}/usr/share/icons/hicolor/256x256/apps/clipcraft.png"
fi

if [ -f "${ROOT_DIR}/README.md" ]; then
    install -Dm644 "${ROOT_DIR}/README.md" "${DEB_STAGE}/usr/share/doc/${NAME}/README.md"
fi
cp -a "${MODEL_DIR}/." "${DEB_STAGE}/usr/share/${NAME}/models/"
install -Dm644 "${ROOT_DIR}/THIRD_PARTY_NOTICES.md" "${DEB_STAGE}/usr/share/doc/${NAME}/THIRD_PARTY_NOTICES.md"

if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "${DEB_STAGE}/usr/share/applications/clipcraft.desktop"
fi

INSTALLED_SIZE="$(du -sk "${DEB_STAGE}/usr" | awk '{ print $1 }')"

sed \
    -e "s|@NAME@|${NAME}|g" \
    -e "s|@VERSION@|${DEB_VERSION}|g" \
    -e "s|@ARCH@|${ARCH}|g" \
    -e "s|@INSTALLED_SIZE@|${INSTALLED_SIZE}|g" \
    -e "s|@DESCRIPTION@|${DESCRIPTION}|g" \
    "${ROOT_DIR}/packaging/debian/control.in" > "${DEB_STAGE}/DEBIAN/control"

chmod 0755 "${DEB_STAGE}/DEBIAN"
chmod 0644 "${DEB_STAGE}/DEBIAN/control"

OUT_DEB="${ROOT_DIR}/dist/${NAME}_${DEB_VERSION}_${ARCH}.deb"
dpkg-deb --build --root-owner-group "${DEB_STAGE}" "${OUT_DEB}"

echo "Built DEB: ${OUT_DEB}"
