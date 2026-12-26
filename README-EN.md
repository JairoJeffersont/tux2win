<div align="center">

# 🐧 Tux2Win

### Create Windows 10 and Windows 11 installation USB drives on Linux — no headaches, no terminal, and with full support for UEFI, Secure Boot and Legacy BIOS.

[![Release](https://img.shields.io/github/v/release/JairoJeffersont/tux2win?style=for-the-badge&color=1c71d8)](https://github.com/JairoJeffersont/tux2win/releases)
[![License](https://img.shields.io/badge/License-MIT-2ea043?style=for-the-badge)](LICENSE)
[![Built with Rust](https://img.shields.io/badge/Rust-GTK4_%2F_libadwaita-orange?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Linux-x86__64-blue?style=for-the-badge&logo=linux)](https://github.com/JairoJeffersont/tux2win)

**🇧🇷 Português** | **🇺🇸 English** *(switch instantly right in the interface)*

</div>

---

## ✨ Why use Tux2Win?

Linux users know that writing a modern Windows 10 or Windows 11 ISO with `dd`, Etcher or generic tools **doesn't work**: the `sources/install.wim` file exceeds FAT32's **4 GiB** limit, and formatting as NTFS breaks native boot on UEFI motherboards with **Secure Boot** enabled.

**Tux2Win** handles this whole process automatically in a modern native interface (**GTK4 + libadwaita**), designed with the same philosophy of simplicity and reliability as Rufus:

- 🛡️ **UEFI + Secure Boot compatible (Modern Mode):** Formats as **GPT + FAT32** and automatically splits `install.wim` into `.swm` parts (`wimlib`), keeping Microsoft's original signature intact — it works without disabling Secure Boot in the BIOS.
- 🖥️ **Legacy BIOS / MBR compatible (Classic Mode):** Full support for older computers without UEFI, creating an **MBR + NTFS** table with chainloading through GRUB (`i386-pc` → `/bootmgr`).
- 🔒 **Protection against accidents on internal disks:** Automatically filters out NVMe SSDs, SATA disks and operating system partitions — only USB flash drives and external removable USB media are shown, with atomic revalidation before writing.
- ✅ **SHA-256 integrity verification:** Checks the checksums of all files written to the USB drive before safely unmounting it, preventing failures in the middle of the Windows installation.
- ⚡ **No `root` in the graphical interface:** The interface runs as a regular user and requests permission only when needed, through Polkit / `UDisks2`, to format and write.
- 🌐 **Bilingual and adaptive:** Interface in **Portuguese** and **English** with real-time switching and automatic **Light and Dark** theme support.

---

## 📥 Quick Install

### Debian, Ubuntu, Linux Mint and derivatives (via APT repository — Recommended)

Add the official signed repository to install **Tux2Win** and receive automatic system updates (`sudo apt update && sudo apt upgrade`):

```bash
sudo mkdir -p /usr/share/keyrings
curl -fsSL https://jairojeffersont.github.io/tux2win/tux2win-archive-keyring.gpg | sudo gpg --dearmor -o /usr/share/keyrings/tux2win.gpg
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/tux2win.gpg] https://jairojeffersont.github.io/tux2win ./" | sudo tee /etc/apt/sources.list.d/tux2win.list
sudo apt update && sudo apt install -y tux2win
```

> **Tip:** If you need to create USB drives for older computers in **Legacy BIOS / MBR** mode, also install the GRUB modules:
> ```bash
> sudo apt install -y grub-pc-bin
> ```

Then simply open **Tux2Win** from your system's application menu or run `tux2win` in the terminal.

### Manual installation (`.deb`)

If you prefer to download the package directly from the [**Releases**](https://github.com/JairoJeffersont/tux2win/releases) page:

```bash
sudo apt install ./tux2win_0.1.1_amd64.deb
```

### Any Linux distribution (`.AppImage`)

Download the `.AppImage` from the [**Releases**](https://github.com/JairoJeffersont/tux2win/releases) page:

```bash
chmod +x Tux2Win-0.1.1-x86_64.AppImage
./Tux2Win-0.1.1-x86_64.AppImage
```

> **Note for AppImage users:** Make sure the required system utilities are installed on your distribution (`udisks2`, `dosfstools`, `ntfs-3g`, `wimtools` and `grub-pc-bin`). On Debian/Ubuntu:
> ```bash
> sudo apt install -y udisks2 dosfstools ntfs-3g wimtools grub2-common grub-pc-bin
> ```

---

## 🚀 How to Use (in 3 steps)

1. **Select the official Windows 10 or Windows 11 ISO** downloaded directly from Microsoft's website.
2. **Choose the USB drive** (8 GB or larger recommended) and the boot mode:
   - **GPT (UEFI / Secure Boot):** Recommended for virtually all PCs and laptops made in the last 10 years.
   - **MBR (BIOS / CSM):** Intended for older machines without UEFI support.
3. Click **START**, confirm that the media will be erased and wait for the progress bar to finish the copy, `.swm` split and SHA-256 verification.

---

## 🛠️ Building from Source

If you want to build it manually on Debian/Ubuntu:

```bash
# 1. Install the development and system dependencies
sudo apt install -y cargo rustc pkg-config libgtk-4-dev libadwaita-1-dev \
  udisks2 dosfstools ntfs-3g wimtools grub2-common grub-pc-bin

# 2. Clone the repository and build in release mode
git clone https://github.com/JairoJeffersont/tux2win.git
cd tux2win
cargo build --release

# 3. Run
./target/release/tux2win
```

---

## 🏗️ Project Architecture

The project is organized as a modular Rust *workspace* that separates low-level logic from the graphical interface:

- **`crates/tux2win-core`**: Safe device discovery via `UDisks2` D-Bus, ISO inspection (`install.wim` / `install.esd`), GPT/MBR partitioning, on-the-fly `.swm` splitting via `wimlib-imagex`, Legacy bootloader installation and SHA-256 verification.
- **`crates/tux2win-gui`**: Native interface built with `gtk4-rs` and `libadwaita`, with reactive progress updates and `PT-BR` / `EN-US` internationalization.

---

## 📄 License

Distributed under the **MIT** license. See the [`LICENSE`](LICENSE) file for more details.
