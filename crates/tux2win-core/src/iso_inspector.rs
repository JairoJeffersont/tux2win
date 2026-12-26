use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

const FAT32_LIMIT: u64 = 4_294_967_295;

#[derive(Debug, Clone)]
pub struct WindowsIsoReport {
    pub total_size_bytes: u64,
    pub has_efi_boot: bool,
    pub has_bios_boot: bool,
    pub wim_or_esd_path: String,
    pub wim_size_bytes: u64,
    pub requires_wim_split_for_fat32: bool,
    pub is_esd: bool,
}

pub fn inspect_mounted_windows_iso(mount_root: &Path) -> Result<WindowsIsoReport> {
    let efi_boot = find_case_insensitive(mount_root, &["efi", "boot", "bootx64.efi"]).is_some()
        || find_case_insensitive(mount_root, &["efi", "boot", "bootaa64.efi"]).is_some();

    let bios_boot = find_case_insensitive(mount_root, &["bootmgr"]).is_some();

    if !efi_boot && !bios_boot {
        bail!("A ISO não contém arquivos de inicialização do Windows (bootmgr ou bootx64.efi).");
    }

    let wim_rel = find_case_insensitive(mount_root, &["sources", "install.wim"]);
    let esd_rel = find_case_insensitive(mount_root, &["sources", "install.esd"]);

    let (wim_path, is_esd) = match (wim_rel, esd_rel) {
        (Some(p), _) => (p, false),
        (None, Some(p)) => (p, true),
        (None, None) => bail!(
            "Arquivo 'sources/install.wim' ou 'sources/install.esd' não encontrado. Esta não é uma ISO de instalação do Windows."
        ),
    };

    let wim_meta = fs::metadata(&wim_path).context("Falha ao ler metadados da imagem WIM/ESD")?;
    let wim_size = wim_meta.len();
    let total_size = calculate_dir_size(mount_root)?;

    Ok(WindowsIsoReport {
        total_size_bytes: total_size,
        has_efi_boot: efi_boot,
        has_bios_boot: bios_boot,
        wim_or_esd_path: wim_path.to_string_lossy().to_string(),
        wim_size_bytes: wim_size,
        requires_wim_split_for_fat32: !is_esd && wim_size > FAT32_LIMIT,
        is_esd,
    })
}

fn calculate_dir_size(dir: &Path) -> Result<u64> {
    let mut total = 0u64;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        if meta.is_dir() {
            total += calculate_dir_size(&entry.path())?;
        } else {
            total += meta.len();
        }
    }
    Ok(total)
}

pub fn find_case_insensitive(base: &Path, components: &[&str]) -> Option<PathBuf> {
    let mut current = base.to_path_buf();
    for comp in components {
        let target = comp.to_lowercase();
        let entries = fs::read_dir(&current).ok()?;
        let mut found = None;
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().to_lowercase() == target {
                found = Some(entry.path());
                break;
            }
        }
        current = found?;
    }
    Some(current)
}
