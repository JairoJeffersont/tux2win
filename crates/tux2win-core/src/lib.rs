pub mod device;
pub mod iso_inspector;
pub mod mbr_boot;
pub mod verifier;
pub mod writer;

use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::fs::File;
use std::os::unix::io::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;
use zbus::zvariant::{OwnedObjectPath, Value};
use zbus::{proxy, Connection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionScheme {
    Gpt,
    Mbr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetSystem {
    UefiNonCsm,
    BiosOrUefiCsm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileSystemType {
    Fat32,
    Ntfs,
}

#[derive(Debug, Clone)]
pub struct WriteJobConfig {
    pub iso_path: PathBuf,
    pub target_device: device::UsbDeviceInfo,
    pub partition_scheme: PartitionScheme,
    pub target_system: TargetSystem,
    pub file_system: FileSystemType,
    pub volume_label: String,
    pub verify_after_write: bool,
}

pub fn sanitize_volume_label(raw: &str, fs: FileSystemType) -> String {
    match fs {
        FileSystemType::Fat32 => {
            let forbidden = ['*', '?', '.', ',', ';', ':', '/', '\\', '|', '+', '=', '<', '>', '[', ']', '"'];
            let cleaned: String = raw
                .trim()
                .to_uppercase()
                .chars()
                .filter(|c| {
                    (c.is_ascii_alphanumeric() || *c == '_' || *c == '-' || *c == ' ')
                        && !forbidden.contains(c)
                })
                .take(11)
                .collect();
            let trimmed = cleaned.trim().to_string();
            if trimmed.is_empty() {
                "WIN_INSTALL".to_string()
            } else {
                trimmed
            }
        }
        FileSystemType::Ntfs => {
            let cleaned: String = raw
                .trim()
                .chars()
                .filter(|&c| c != '/' && c != '\\' && c != '\0')
                .take(32)
                .collect();
            if cleaned.is_empty() {
                "Windows Install".to_string()
            } else {
                cleaned
            }
        }
    }
}

impl WriteJobConfig {
    pub fn validate(&self) -> Result<(), String> {
        match (self.partition_scheme, self.target_system, self.file_system) {
            (PartitionScheme::Gpt, TargetSystem::BiosOrUefiCsm, _) => {
                return Err("Combinação inválida: GPT no Windows exige inicialização UEFI.".into());
            }
            (PartitionScheme::Gpt, TargetSystem::UefiNonCsm, FileSystemType::Ntfs) => {
                return Err(
                    "NTFS puro em GPT não garante boot nativo UEFI/Secure Boot. Utilize FAT32 (com divisão automática de WIM).".into(),
                );
            }
            _ => {}
        }

        if self.volume_label.trim().is_empty() {
            return Err("O nome do volume não pode estar vazio.".into());
        }

        if self.file_system == FileSystemType::Fat32 && self.volume_label.len() > 11 {
            return Err("Rótulos FAT32 suportam no máximo 11 caracteres ASCII.".into());
        }

        self.target_device.validate_safe_target()
    }
}

#[derive(Debug, Clone)]
pub enum ProgressEvent {
    StageChanged(String),
    Progress { fraction: f64, current_file: String },
    Log(String),
    Completed { verified: bool },
    Failed(String),
}

#[proxy(
    interface = "org.freedesktop.UDisks2.Manager",
    default_service = "org.freedesktop.UDisks2",
    default_path = "/org/freedesktop/UDisks2/Manager"
)]
trait UDisks2Manager {
    fn loop_setup(
        &self,
        fd: zbus::zvariant::Fd<'_>,
        options: HashMap<String, Value<'_>>,
    ) -> zbus::Result<OwnedObjectPath>;
}

#[proxy(
    interface = "org.freedesktop.UDisks2.Block",
    default_service = "org.freedesktop.UDisks2"
)]
trait UDisks2Block {
    fn format(&self, type_: &str, options: HashMap<String, Value<'_>>) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.UDisks2.PartitionTable",
    default_service = "org.freedesktop.UDisks2"
)]
trait UDisks2PartitionTable {
    fn create_partition_and_format(
        &self,
        offset: u64,
        size: u64,
        type_: &str,
        name: &str,
        options: HashMap<String, Value<'_>>,
        format_type: &str,
        format_options: HashMap<String, Value<'_>>,
    ) -> zbus::Result<OwnedObjectPath>;
}

#[proxy(
    interface = "org.freedesktop.UDisks2.Partition",
    default_service = "org.freedesktop.UDisks2"
)]
trait UDisks2Partition {
    fn set_flags(&self, flags: u64, options: HashMap<String, Value<'_>>) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.UDisks2.Filesystem",
    default_service = "org.freedesktop.UDisks2"
)]
trait UDisks2Filesystem {
    fn mount(&self, options: HashMap<String, Value<'_>>) -> zbus::Result<String>;
    fn unmount(&self, options: HashMap<String, Value<'_>>) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.UDisks2.Loop",
    default_service = "org.freedesktop.UDisks2"
)]
trait UDisks2Loop {
    fn delete(&self, options: HashMap<String, Value<'_>>) -> zbus::Result<()>;
}

/// Orquestra o fluxo completo de criação da mídia Windows via UDisks2 D-Bus
pub async fn execute_windows_usb_job(
    mut config: WriteJobConfig,
    cancel_flag: Arc<AtomicBool>,
    tx: UnboundedSender<ProgressEvent>,
) -> Result<()> {
    config.volume_label = sanitize_volume_label(&config.volume_label, config.file_system);
    config.validate().map_err(|e| anyhow::anyhow!(e))?;

    let _ = tx.send(ProgressEvent::StageChanged(
        "Revalidando segurança do dispositivo alvo...".into(),
    ));
    config.target_device.revalidate_before_destructive_op().await?;

    if !config.iso_path.exists() {
        bail!("Arquivo ISO não encontrado: {:?}", config.iso_path);
    }

    let conn = Connection::system().await?;
    let manager = UDisks2ManagerProxy::new(&conn).await?;

    let _ = tx.send(ProgressEvent::StageChanged(
        "Preparando imagem ISO do Windows (somente leitura)...".into(),
    ));

    let in_flatpak = Path::new("/.flatpak-info").exists();
    let mut loop_cleanup_info: Option<(UDisks2FilesystemProxy<'_>, OwnedObjectPath)> = None;
    let mut temp_iso_dir: Option<PathBuf> = None;

    let iso_mount_point: String = if !in_flatpak {
        let iso_file = File::open(&config.iso_path)?;
        let mut loop_opts = HashMap::new();
        loop_opts.insert("read-only".to_string(), Value::from(true));

        let loop_obj_path = manager
            .loop_setup(zbus::zvariant::Fd::from(OwnedFd::from(iso_file)), loop_opts)
            .await
            .context("Falha ao montar ISO via UDisks2 Loop")?;

        let iso_fs = UDisks2FilesystemProxy::builder(&conn)
            .path(&loop_obj_path)?
            .build()
            .await?;

        let mut mount_opts = HashMap::new();
        mount_opts.insert("options".to_string(), Value::from("ro"));
        let mnt = iso_fs.mount(mount_opts).await?;
        let _ = tx.send(ProgressEvent::Log(format!("ISO montada em {}", mnt)));
        loop_cleanup_info = Some((iso_fs, loop_obj_path));
        mnt
    } else {
        let extract_dir = std::env::temp_dir().join(format!("tux2win-iso-{}", std::process::id()));
        if extract_dir.exists() {
            let _ = std::fs::remove_dir_all(&extract_dir);
        }
        std::fs::create_dir_all(&extract_dir)
            .context("Falha ao criar diretório temporário para extrair a ISO")?;

        let _ = tx.send(ProgressEvent::Log(
            "Extraindo conteúdo da ISO via 7z (modo sandbox Flatpak)...".into(),
        ));

        let iso_path_clone = config.iso_path.clone();
        let extract_dir_clone = extract_dir.clone();
        let output = tokio::task::spawn_blocking(move || {
            std::process::Command::new("7z")
                .arg("x")
                .arg("-y")
                .arg(format!("-o{}", extract_dir_clone.display()))
                .arg(&iso_path_clone)
                .output()
        })
        .await?
        .context("Falha ao executar 7z para ler a imagem ISO")?;

        if !output.status.success() {
            let _ = std::fs::remove_dir_all(&extract_dir);
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("Falha ao extrair ISO com 7z: {}", stderr.trim());
        }

        let mnt = extract_dir.to_string_lossy().to_string();
        temp_iso_dir = Some(extract_dir);
        mnt
    };

    let cleanup_loop = async {
        if let Some((iso_fs, loop_obj_path)) = loop_cleanup_info {
            let _ = iso_fs.unmount(HashMap::new()).await;
            if let Ok(loop_proxy) = UDisks2LoopProxy::builder(&conn).path(&loop_obj_path)?.build().await {
                let _ = loop_proxy.delete(HashMap::new()).await;
            }
        }
        if let Some(dir) = temp_iso_dir {
            let _ = std::fs::remove_dir_all(dir);
        }
        Ok::<(), anyhow::Error>(())
    };

    let job_result: Result<()> = async {
        let iso_root = Path::new(&iso_mount_point);
        let report = iso_inspector::inspect_mounted_windows_iso(iso_root)?;

        let required_space = report.total_size_bytes + (64 * 1024 * 1024);
        if config.target_device.size_bytes < required_space {
            bail!(
                "Espaço insuficiente no pendrive: necessário {:.2} GiB, disponível {:.2} GiB.",
                required_space as f64 / (1024.0 * 1024.0 * 1024.0),
                config.target_device.size_bytes as f64 / (1024.0 * 1024.0 * 1024.0)
            );
        }

        let _ = tx.send(ProgressEvent::StageChanged(
            "Desmontando partições existentes do dispositivo...".into(),
        ));
        device::unmount_all_partitions(&conn, &config.target_device.block_object_path).await?;

        let target_block_path = OwnedObjectPath::try_from(config.target_device.block_object_path.as_str())?;
        let table_type = match config.partition_scheme {
            PartitionScheme::Gpt => "gpt",
            PartitionScheme::Mbr => "dos",
        };

        let _ = tx.send(ProgressEvent::StageChanged(format!(
            "Criando tabela de partições {}...",
            table_type.to_uppercase()
        )));
        let target_block = UDisks2BlockProxy::builder(&conn)
            .path(&target_block_path)?
            .build()
            .await?;
        target_block.format(table_type, HashMap::new()).await?;

        let pt_proxy = UDisks2PartitionTableProxy::builder(&conn)
            .path(&target_block_path)?
            .build()
            .await?;

        let (part_type, fs_str) = match (config.partition_scheme, config.file_system) {
            (PartitionScheme::Gpt, FileSystemType::Fat32) => ("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7", "vfat"),
            (PartitionScheme::Mbr, FileSystemType::Fat32) => ("0x0c", "vfat"),
            (PartitionScheme::Mbr, FileSystemType::Ntfs) => ("0x07", "ntfs"),
            (PartitionScheme::Gpt, FileSystemType::Ntfs) => ("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7", "ntfs"),
        };

        let part_name = match config.partition_scheme {
            PartitionScheme::Gpt => "Windows USB",
            PartitionScheme::Mbr => "",
        };

        let _ = tx.send(ProgressEvent::StageChanged(format!(
            "Formatando partição em {} ({})...",
            fs_str.to_uppercase(),
            config.volume_label
        )));
        let mut fmt_opts = HashMap::new();
        fmt_opts.insert("label".to_string(), Value::from(config.volume_label.clone()));

        let part_obj_path = pt_proxy
            .create_partition_and_format(
                0,
                0,
                part_type,
                part_name,
                HashMap::new(),
                fs_str,
                fmt_opts,
            )
            .await?;



        let usb_fs = UDisks2FilesystemProxy::builder(&conn)
            .path(&part_obj_path)?
            .build()
            .await?;
        let usb_mount_point = usb_fs.mount(HashMap::new()).await?;
        let _ = tx.send(ProgressEvent::Log(format!("Partição alvo montada em {}", usb_mount_point)));

        if config.partition_scheme == PartitionScheme::Mbr {
            let _ = tx.send(ProgressEvent::StageChanged(
                "Instalando bootloader BIOS/Legacy (GRUB -> bootmgr)...".into(),
            ));
            let dev_node = config.target_device.device_node.clone();
            let mnt_point = usb_mount_point.clone();
            tokio::task::spawn_blocking(move || {
                mbr_boot::install_legacy_bios_bootloader(&dev_node, &mnt_point)
            })
            .await??;
            let _ = tx.send(ProgressEvent::Log(
                "Bootloader BIOS/Legacy configurado com sucesso.".into(),
            ));
        }

        let _ = tx.send(ProgressEvent::StageChanged(
            "Copiando arquivos de instalação do Windows...".into(),
        ));

        let iso_root_buf = iso_root.to_path_buf();
        let usb_mount_buf = PathBuf::from(&usb_mount_point);
        let report_clone = report.clone();
        let config_clone = config.clone();
        let cancel_clone = cancel_flag.clone();
        let tx_clone = tx.clone();

        let records = tokio::task::spawn_blocking(move || {
            writer::extract_windows_files(
                &iso_root_buf,
                &usb_mount_buf,
                &report_clone,
                &config_clone,
                cancel_clone,
                &tx_clone,
            )
        })
        .await??;

        let _ = tx.send(ProgressEvent::StageChanged(
            "Sincronizando buffers de escrita (syncfs)...".into(),
        ));
        {
            let dir = File::open(&usb_mount_point)?;
            nix::unistd::syncfs(dir.as_raw_fd())?;
        }

        if config.verify_after_write {
            verifier::verify_written_files(
                Path::new(&usb_mount_point),
                &records,
                &cancel_flag,
                &tx,
            )?;
        }

        let _ = tx.send(ProgressEvent::StageChanged(
            "Desmontando pendrive com segurança...".into(),
        ));

        let mut unmount_ok = false;
        for attempt in 1..=5 {
            match usb_fs.unmount(HashMap::new()).await {
                Ok(()) => {
                    unmount_ok = true;
                    break;
                }
                Err(_) if attempt < 5 => {
                    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                }
                Err(e) => return Err(e.into()),
            }
        }
        if !unmount_ok {
            bail!("Não foi possível desmontar o pendrive após 5 tentativas.");
        }

        Ok(())
    }
    .await;

    cleanup_loop.await?;
    job_result?;

    let _ = tx.send(ProgressEvent::Completed {
        verified: config.verify_after_write,
    });
    Ok(())
}
