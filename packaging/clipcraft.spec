Name:           clipcraft
Version:        %{?pkg_version}%{!?pkg_version:1.0.1}
Release:        %{?pkg_release}%{!?pkg_release:1}%{?dist}
Summary:        Rust-based Linux clipboard manager

License:        LicenseRef-ClipCraft-SourceAvailable-1.0
URL:            https://github.com/NobinSijo7T/clipcraft
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  make
BuildRequires:  pkgconf-pkg-config
BuildRequires:  gtk3-devel
BuildRequires:  webkit2gtk4.1-devel
BuildRequires:  libsoup3-devel
BuildRequires:  javascriptcoregtk4.1-devel
BuildRequires:  libxdo-devel
BuildRequires:  desktop-file-utils

Requires:       gtk3
Requires:       webkit2gtk4.1
Requires:       libxdo
Requires:       wl-clipboard
Requires:       libnotify
Requires:       hicolor-icon-theme
Requires:       xprop
Requires:       curl
Requires:       xdg-utils

%description
ClipCraft is a native Rust desktop clipboard manager for Fedora Linux
supporting Wayland and X11, SQLite FTS5 full-text search, image and
screenshot management, pinning, favorites, and privacy controls.

%prep
%autosetup -n %{name}-%{version}

%build
export PATH="${HOME}/.cargo/bin:${PATH}"
# AUD-009: removed: unset CFLAGS CXXFLAGS LDFLAGS — allow distro hardening flags
cargo build --release --locked --offline

%install
rm -rf %{buildroot}
install -Dm755 target/release/clipcraft %{buildroot}%{_bindir}/clipcraft
install -Dm644 packaging/clipcraft.desktop %{buildroot}%{_datadir}/applications/clipcraft.desktop
install -Dm644 packaging/icons/clipcraft-128.png %{buildroot}%{_datadir}/icons/hicolor/128x128/apps/clipcraft.png

if [ -f packaging/icons/clipcraft-256.png ]; then
    install -Dm644 packaging/icons/clipcraft-256.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/clipcraft.png
fi

desktop-file-validate %{buildroot}%{_datadir}/applications/clipcraft.desktop

MODEL_DIR="assets/models"
test -s "${MODEL_DIR}/semantic/all-minilm-l6-v2/onnx/model_quantized.onnx" || { echo "Missing Smart Search ONNX model" >&2; exit 1; }
test -s "${MODEL_DIR}/semantic/all-minilm-l6-v2/LICENSE" || { echo "Missing Smart Search model licence" >&2; exit 1; }
test -s "${MODEL_DIR}/ocr/pp-ocrv5/detection/PP-OCRv5_mobile_det_infer/inference.pdiparams" || { echo "Missing OCR detection model" >&2; exit 1; }
test -s "${MODEL_DIR}/ocr/pp-ocrv5/recognition/en_PP-OCRv5_mobile_rec_infer/inference.pdiparams" || { echo "Missing OCR recognition model" >&2; exit 1; }
install -d %{buildroot}%{_datadir}/clipcraft/models
cp -a "${MODEL_DIR}/." %{buildroot}%{_datadir}/clipcraft/models/
install -Dm644 THIRD_PARTY_NOTICES.md %{buildroot}%{_datadir}/doc/clipcraft/THIRD_PARTY_NOTICES.md

%files
%license LICENSE
%{_bindir}/clipcraft
%{_datadir}/applications/clipcraft.desktop
%{_datadir}/icons/hicolor/*/apps/clipcraft.png
%{_datadir}/clipcraft/models/
%{_datadir}/doc/clipcraft/THIRD_PARTY_NOTICES.md

%changelog
* Mon Nov 30 2026 ClipCraft Contributors - 1.0.1-1
- Fix Quick Paste selection, keyboard navigation, and window dragging
- Add support and security issue intake documentation

* Sat Nov 28 2026 ClipCraft Contributors - 1.0.0-1
- Initial Fedora RPM release of ClipCraft
