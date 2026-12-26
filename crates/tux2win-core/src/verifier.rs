use crate::writer::FileChecksumRecord;
use crate::ProgressEvent;
use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc::UnboundedSender;

pub fn verify_written_files(
    usb_root: &Path,
    records: &[FileChecksumRecord],
    cancel_flag: &AtomicBool,
    tx: &UnboundedSender<ProgressEvent>,
) -> Result<()> {
    let _ = tx.send(ProgressEvent::StageChanged(
        "Verificando integridade dos arquivos gravados (SHA-256)...".into(),
    ));

    let total_files = records.len().max(1);
    let mut buf = vec![0u8; 1024 * 1024];

    for (idx, rec) in records.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            bail!("Verificação cancelada pelo usuário.");
        }

        let target_file = usb_root.join(&rec.relative_path);
        if !target_file.exists() {
            bail!("Arquivo ausente após gravação: {:?}", rec.relative_path);
        }

        let mut file = File::open(&target_file)
            .with_context(|| format!("Erro ao abrir {:?} para verificação", target_file))?;
        let mut hasher = Sha256::new();
        let mut read_bytes = 0u64;

        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            read_bytes += n as u64;
        }

        if read_bytes != rec.size_bytes {
            bail!(
                "Tamanho divergente em {:?}: esperado {} bytes, gravado {} bytes.",
                rec.relative_path,
                rec.size_bytes,
                read_bytes
            );
        }

        let actual_hash = format!("{:x}", hasher.finalize());
        if actual_hash != rec.sha256_hex {
            bail!(
                "Falha de checksum SHA-256 em {:?}! Possível mídia defeituosa.",
                rec.relative_path
            );
        }

        let frac = 0.95 + (0.05 * ((idx + 1) as f64 / total_files as f64));
        let _ = tx.send(ProgressEvent::Progress {
            fraction: frac,
            current_file: rec.relative_path.to_string_lossy().to_string(),
        });
    }

    Ok(())
}
