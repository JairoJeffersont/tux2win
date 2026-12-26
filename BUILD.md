# Guia de Compilação e Empacotamento — Tux2Win

## 1. Dependências (Debian 12 / Debian 13 / Ubuntu 22.04+)

```bash
sudo apt update
sudo apt install -y \
    build-essential cargo rustc pkg-config \
    libgtk-4-dev libadwaita-1-dev \
    udisks2 dosfstools ntfs-3g wimtools
```

## 2. Compilar e Rodar Testes Unitários

```bash
cargo test --workspace
cargo build --release
```

## 3. Gerar Pacote Debian (`.deb`)

```bash
chmod +x packaging/deb/build_deb.sh
./packaging/deb/build_deb.sh
# Pacote gerado: target/debian/tux2win_0.1.0_amd64.deb
```

Instalação local:
```bash
sudo apt install ./target/debian/tux2win_0.1.0_amd64.deb
```

## 4. Gerar `.AppImage`

```bash
chmod +x packaging/appimage/build_appimage.sh
./packaging/appimage/build_appimage.sh
# Pacote gerado: target/appimage/tux2win_0.1.0_amd64.AppImage
```
