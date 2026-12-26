#!/usr/bin/env bash
set -euo pipefail

APP_NAME="Tux2Win"
VERSION="0.1.0"
ARCH="x86_64"
APPDIR="target/appimage/${APP_NAME}.AppDir"

echo "1. Compilando binário release..."
cargo build --release --bin tux2win
strip target/release/tux2win

echo "2. Preparando estrutura AppDir..."
rm -rf "${APPDIR}"
mkdir -p "${APPDIR}/usr/bin"
mkdir -p "${APPDIR}/usr/lib"
mkdir -p "${APPDIR}/usr/share/applications"
mkdir -p "${APPDIR}/usr/share/icons/hicolor/scalable/apps"

install -m 0755 target/release/tux2win "${APPDIR}/usr/bin/tux2win"
install -m 0644 data/io.github.tux2win.App.desktop "${APPDIR}/io.github.tux2win.App.desktop"
install -m 0644 data/io.github.tux2win.App.desktop "${APPDIR}/usr/share/applications/"
install -m 0644 data/icons/hicolor/scalable/apps/io.github.tux2win.App.svg "${APPDIR}/io.github.tux2win.App.svg"
install -m 0644 data/icons/hicolor/scalable/apps/io.github.tux2win.App.svg "${APPDIR}/usr/share/icons/hicolor/scalable/apps/"

if command -v wimlib-imagex >/dev/null 2>&1; then
    install -m 0755 "$(command -v wimlib-imagex)" "${APPDIR}/usr/bin/wimlib-imagex"
fi

cat > "${APPDIR}/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "${0}")")"
export PATH="${HERE}/usr/bin:${PATH}"
export LD_LIBRARY_PATH="${HERE}/usr/lib:${LD_LIBRARY_PATH:-}"
export XDG_DATA_DIRS="${HERE}/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "${HERE}/usr/bin/tux2win" "$@"
EOF
chmod +x "${APPDIR}/AppRun"

echo "3. Gerando AppImage (requer appimagetool no PATH)..."
if command -v appimagetool >/dev/null 2>&1; then
    ARCH="${ARCH}" appimagetool "${APPDIR}" "target/appimage/tux2win_${VERSION}_amd64.AppImage"
    echo "[OK] AppImage gerado em: target/appimage/tux2win_${VERSION}_amd64.AppImage"
else
    echo "[AVISO] AppDir montado com sucesso em ${APPDIR}. Instale 'appimagetool' para empacotar o binário final."
fi
