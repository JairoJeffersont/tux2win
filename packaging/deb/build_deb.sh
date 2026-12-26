#!/usr/bin/env bash
set -euo pipefail

APP_NAME="tux2win"
VERSION="0.1.0"
ARCH="amd64"
PKG_DIR="target/debian/${APP_NAME}_${VERSION}_${ARCH}"

echo "1. Compilando binário release otimizado..."
cargo build --release --bin tux2win
strip target/release/tux2win

echo "2. Estruturando diretório do pacote .deb..."
rm -rf "${PKG_DIR}"
mkdir -p "${PKG_DIR}/DEBIAN"
mkdir -p "${PKG_DIR}/usr/bin"
mkdir -p "${PKG_DIR}/usr/share/applications"
mkdir -p "${PKG_DIR}/usr/share/metainfo"
mkdir -p "${PKG_DIR}/usr/share/icons/hicolor/scalable/apps"

install -m 0755 target/release/tux2win "${PKG_DIR}/usr/bin/tux2win"
install -m 0644 data/io.github.tux2win.App.desktop "${PKG_DIR}/usr/share/applications/"
install -m 0644 data/io.github.tux2win.App.metainfo.xml "${PKG_DIR}/usr/share/metainfo/"
install -m 0644 data/icons/hicolor/scalable/apps/io.github.tux2win.App.svg "${PKG_DIR}/usr/share/icons/hicolor/scalable/apps/"

cat > "${PKG_DIR}/DEBIAN/control" <<EOF
Package: ${APP_NAME}
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Depends: libc6, libgtk-4-1, libadwaita-1-0, udisks2, dosfstools, ntfs-3g, wimtools, grub2-common, grub-pc-bin, grub2-common, grub-pc-bin
Maintainer: Jairo <jairo@tux2win.local>
Description: Criador nativo de pendrives inicializáveis do Windows 10 e 11
 Utilitário nativo para Linux desenvolvido em Rust e GTK4/Libadwaita para
 preparar mídias de instalação do Windows 10 e Windows 11 com suporte a
 GPT/UEFI, Secure Boot, divisão automática de install.wim (>4GB) e MBR/Legacy.
EOF

chmod 0755 "${PKG_DIR}/DEBIAN"
dpkg-deb --build --root-owner-group "${PKG_DIR}"

echo "[OK] Pacote gerado em: target/debian/${APP_NAME}_${VERSION}_${ARCH}.deb"
