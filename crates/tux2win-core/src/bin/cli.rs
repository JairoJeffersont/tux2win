use anyhow::{bail, Result};
use std::env;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::sync::mpsc;
use tux2win_core::device::list_safe_usb_devices;
use tux2win_core::{
    execute_windows_usb_job, FileSystemType, PartitionScheme, ProgressEvent, TargetSystem,
    WriteJobConfig,
};

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let mut iso_path: Option<PathBuf> = None;
    let mut target_obj: Option<String> = None;
    let mut scheme = PartitionScheme::Gpt;
    let mut fs = FileSystemType::Fat32;
    let mut label = "WIN_INSTALL".to_string();
    let mut verify = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--iso" => {
                i += 1;
                iso_path = args.get(i).map(PathBuf::from);
            }
            "--target" => {
                i += 1;
                target_obj = args.get(i).cloned();
            }
            "--scheme" => {
                i += 1;
                if args.get(i).map(|s| s.to_lowercase()) == Some("mbr".into()) {
                    scheme = PartitionScheme::Mbr;
                }
            }
            "--fs" => {
                i += 1;
                if args.get(i).map(|s| s.to_lowercase()) == Some("ntfs".into()) {
                    fs = FileSystemType::Ntfs;
                }
            }
            "--label" => {
                i += 1;
                if let Some(l) = args.get(i) {
                    label = l.clone();
                }
            }
            "--verify" => {
                verify = true;
            }
            _ => {}
        }
        i += 1;
    }

    let (Some(iso), Some(target)) = (iso_path, target_obj) else {
        eprintln!("Uso: tux2win-cli --iso <arquivo.iso> --target <udisks2_path> [--scheme gpt|mbr] [--fs fat32|ntfs] [--label NOME] [--verify]");
        std::process::exit(1);
    };

    let devices = list_safe_usb_devices().await?;
    let Some(dev) = devices.into_iter().find(|d| d.block_object_path == target) else {
        bail!("Dispositivo alvo '{}' não encontrado ou bloqueado pelas regras de segurança.", target);
    };

    let target_system = if scheme == PartitionScheme::Gpt {
        TargetSystem::UefiNonCsm
    } else {
        TargetSystem::BiosOrUefiCsm
    };

    let config = WriteJobConfig {
        iso_path: iso,
        target_device: dev,
        partition_scheme: scheme,
        target_system,
        file_system: fs,
        volume_label: label,
        verify_after_write: verify,
    };

    let (tx, mut rx) = mpsc::unbounded_channel();
    let cancel = Arc::new(AtomicBool::new(false));

    let printer = tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            match ev {
                ProgressEvent::StageChanged(s) => println!("[ETAPA] {}", s),
                ProgressEvent::Log(l) => println!("[LOG] {}", l),
                ProgressEvent::Progress { fraction, current_file } => {
                    println!("[{:.0}%] {}", fraction * 100.0, current_file);
                }
                ProgressEvent::Completed { verified } => {
                    println!("[CONCLUÍDO] Mídia pronta (verificada: {}).", verified);
                }
                ProgressEvent::Failed(e) => eprintln!("[ERRO] {}", e),
            }
        }
    });

    execute_windows_usb_job(config, cancel, tx).await?;
    let _ = printer.await;
    Ok(())
}
