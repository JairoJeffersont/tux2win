use crate::iso_inspector::WindowsIsoReport;
use crate::{FileSystemType, ProgressEvent, WriteJobConfig};
use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;

const BUFFER_SIZE: usize = 1024 * 1024;
const FAT32_LIMIT: u64 = 4_294_967_295;

pub struct FileChecksumRecord {
    pub relative_path: PathBuf,
    pub sha256_hex: String,
    pub size_bytes: u64,
}

pub fn copy_file_with_hash(
    src: &Path,
    dst: &Path,
    copied_so_far: &mut u64,
    total_bytes: u64,
    cancel_flag: &AtomicBool,
    tx: &UnboundedSender<ProgressEvent>,
) -> Result<(String, u64)> {
    let mut reader = File::open(src).with_context(|| format!("Erro ao abrir {:?}", src))?;
    let mut writer = File::create(dst).with_context(|| format!("Erro ao criar {:?}", dst))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; BUFFER_SIZE];
    let mut file_bytes = 0u64;

    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            bail!("Operação cancelada pelo usuário.");
        }

        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }

        hasher.update(&buf[..n]);
        writer.write_all(&buf[..n])?;

        file_bytes += n as u64;
        *copied_so_far += n as u64;

        let fraction = (*copied_so_far as f64 / total_bytes.max(1) as f64).min(0.95);
        let _ = tx.send(ProgressEvent::Progress {
            fraction,
            current_file: src
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default(),
        });
    }

    writer.flush()?;
    let hash_hex = format!("{:x}", hasher.finalize());
    Ok((hash_hex, file_bytes))
}

pub fn extract_windows_files(
    iso_root: &Path,
    usb_root: &Path,
    report: &WindowsIsoReport,
    config: &WriteJobConfig,
    cancel_flag: Arc<AtomicBool>,
    tx: &UnboundedSender<ProgressEvent>,
) -> Result<Vec<FileChecksumRecord>> {
    let mut records = Vec::new();
    let mut copied_so_far = 0u64;

    copy_dir_recursive(
        iso_root,
        iso_root,
        usb_root,
        report,
        config,
        &mut copied_so_far,
        &cancel_flag,
        tx,
        &mut records,
    )?;

    Ok(records)
}

#[allow(clippy::too_many_arguments)]
fn copy_dir_recursive(
    base_iso: &Path,
    current_src: &Path,
    current_dst: &Path,
    report: &WindowsIsoReport,
    config: &WriteJobConfig,
    copied_so_far: &mut u64,
    cancel_flag: &AtomicBool,
    tx: &UnboundedSender<ProgressEvent>,
    records: &mut Vec<FileChecksumRecord>,
) -> Result<()> {
    for entry in fs::read_dir(current_src)? {
        if cancel_flag.load(Ordering::Relaxed) {
            bail!("Operação cancelada pelo usuário.");
        }

        let entry = entry?;
        let meta = entry.metadata()?;
        let src_path = entry.path();
        let file_name = entry.file_name();
        let dst_path = current_dst.join(&file_name);

        if meta.is_dir() {
            fs::create_dir_all(&dst_path)?;
            copy_dir_recursive(
                base_iso,
                &src_path,
                &dst_path,
                report,
                config,
                copied_so_far,
                cancel_flag,
                tx,
                records,
            )?;
        } else if meta.is_file() {
            let name_lower = file_name.to_string_lossy().to_lowercase();
            let needs_split = config.file_system == FileSystemType::Fat32
                && name_lower == "install.wim"
                && meta.len() > FAT32_LIMIT;

            if needs_split {
                let wim_gb = meta.len() as f64 / (1024.0 * 1024.0 * 1024.0);
                let stage_msg = format!("Dividindo install.wim ({:.2} GB) em partes .swm...", wim_gb);
                let _ = tx.send(ProgressEvent::StageChanged(stage_msg));
                let _ = tx.send(ProgressEvent::Progress {
                    fraction: (*copied_so_far as f64 / report.total_size_bytes.max(1) as f64).min(0.95),
                    current_file: "install.wim -> install.swm (iniciando...)".into(),
                });

                let swm_dst = current_dst.join("install.swm");
                let mut child = Command::new("wimlib-imagex")
                    .arg("split")
                    .arg(&src_path)
                    .arg(&swm_dst)
                    .arg("3800")
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .context("Falha ao invocar wimlib-imagex")?;

                // Lê byte a byte para capturar atualizações separadas por '\r' (carriage return)
                if let Some(stdout) = child.stdout.take() {
                    let mut reader = BufReader::new(stdout);
                    let start_offset = *copied_so_far;
                    let wim_size = meta.len();
                    let mut line_buf = Vec::new();
                    let mut byte = [0u8; 1];

                    while let Ok(n) = reader.read(&mut byte) {
                        if n == 0 {
                            break;
                        }
                        if cancel_flag.load(Ordering::Relaxed) {
                            let _ = child.kill();
                            bail!("Operação cancelada pelo usuário.");
                        }

                        if byte[0] == b'\r' || byte[0] == b'\n' {
                            if !line_buf.is_empty() {
                                let line = String::from_utf8_lossy(&line_buf);
                                if let Some(pct_pos) = line.find("%)") {
                                    let prefix = &line[..pct_pos];
                                    if let Some(paren_pos) = prefix.rfind('(') {
                                        if let Ok(pct) = prefix[paren_pos + 1..].trim().parse::<f64>() {
                                            let current_wim_bytes = (wim_size as f64 * (pct / 100.0)) as u64;
                                            let frac = ((start_offset + current_wim_bytes) as f64
                                                / report.total_size_bytes.max(1) as f64)
                                                .min(0.95);
                                            let _ = tx.send(ProgressEvent::Progress {
                                                fraction: frac,
                                                current_file: format!("Dividindo install.wim ({:.0}%)", pct),
                                            });
                                        }
                                    }
                                }
                                line_buf.clear();
                            }
                        } else {
                            line_buf.push(byte[0]);
                        }
                    }
                }

                let status = child.wait()?;
                if !status.success() {
                    bail!("Erro durante a divisão do arquivo install.wim (código: {:?}).", status.code());
                }
                *copied_so_far += meta.len();
                let _ = tx.send(ProgressEvent::Log(
                    "Divisão de install.wim em arquivos .swm concluída.".into(),
                ));
            } else {
                if config.file_system == FileSystemType::Fat32 && meta.len() > FAT32_LIMIT {
                    bail!(
                        "O arquivo {:?} excede 4 GiB (provavelmente install.esd). Utilize uma ISO com install.wim ou formate em NTFS.",
                        file_name
                    );
                }

                let (sha256_hex, size_bytes) = copy_file_with_hash(
                    &src_path,
                    &dst_path,
                    copied_so_far,
                    report.total_size_bytes,
                    cancel_flag,
                    tx,
                )?;

                let rel_path = src_path.strip_prefix(base_iso)?.to_path_buf();
                records.push(FileChecksumRecord {
                    relative_path: rel_path,
                    sha256_hex,
                    size_bytes,
                });
            }
        }
    }
    Ok(())
}
