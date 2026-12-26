use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;
use std::process::Command;

fn in_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// Instala o carregador BIOS/Legacy (i386-pc) no dispositivo MBR via pkexec e configura
/// o encadeamento direto para o /bootmgr do Windows na partição NTFS/FAT32.
pub fn install_legacy_bios_bootloader(device_node: &str, usb_mount_point: &str) -> Result<()> {
    let flatpak = in_flatpak();

    if flatpak {
        let check = Command::new("flatpak-spawn")
            .args(["--host", "test", "-d", "/usr/lib/grub/i386-pc"])
            .status()
            .context("Falha ao verificar módulos GRUB no host via flatpak-spawn")?;
        if !check.success() {
            bail!("Módulos i386-pc não encontrados em /usr/lib/grub/i386-pc no sistema hospedeiro. Instale o pacote 'grub-pc-bin'.");
        }
    } else if !Path::new("/usr/lib/grub/i386-pc").exists() {
        bail!("Módulos i386-pc não encontrados em /usr/lib/grub/i386-pc. Instale o pacote 'grub-pc-bin'.");
    }

    let grub_bin = if flatpak || Path::new("/usr/sbin/grub-install").exists() {
        "/usr/sbin/grub-install"
    } else {
        "grub-install"
    };

    let boot_dir = Path::new(usb_mount_point).join("boot");
    let grub_dir = boot_dir.join("grub");
    fs::create_dir_all(&grub_dir).context("Falha ao criar diretório /boot/grub no pendrive")?;

    let output = if flatpak {
        Command::new("flatpak-spawn")
            .arg("--host")
            .arg("pkexec")
            .arg(grub_bin)
            .arg("--target=i386-pc")
            .arg("--force")
            .arg("--recheck")
            .arg(format!("--boot-directory={}", boot_dir.display()))
            .arg(device_node)
            .output()
            .with_context(|| format!("Falha ao invocar flatpak-spawn --host pkexec {}", grub_bin))?
    } else {
        Command::new("pkexec")
            .arg(grub_bin)
            .arg("--target=i386-pc")
            .arg("--force")
            .arg("--recheck")
            .arg(format!("--boot-directory={}", boot_dir.display()))
            .arg(device_node)
            .output()
            .with_context(|| format!("Falha ao invocar pkexec {}", grub_bin))?
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "grub-install falhou ao gravar o bootloader Legacy em {} (código {:?}): {}",
            device_node,
            output.status.code(),
            stderr.trim()
        );
    }

    let grub_cfg = r#"set timeout=0
set default=0

menuentry "Instalar Windows (BIOS Legacy)" {
    insmod part_msdos
    insmod ntfs
    insmod fat
    insmod ntldr
    search --no-floppy --file --set=root /bootmgr
    ntldr /bootmgr
}
"#;

    fs::write(grub_dir.join("grub.cfg"), grub_cfg)
        .context("Falha ao gravar grub.cfg no pendrive")?;

    Ok(())
}
