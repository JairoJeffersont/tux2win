use async_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::runtime::Runtime;
use tux2win_core::device::UsbDeviceInfo;
use tux2win_core::{ProgressEvent, WriteJobConfig};

#[derive(Debug)]
pub enum UiEvent {
    DevicesUpdated(Vec<UsbDeviceInfo>),
    JobProgress(ProgressEvent),
}

pub struct BackendWorker {
    runtime: Runtime,
    ui_tx: Sender<UiEvent>,
    cancel_flag: Arc<AtomicBool>,
}

impl BackendWorker {
    pub fn new(ui_tx: Sender<UiEvent>) -> Self {
        let runtime = Runtime::new().expect("Falha ao iniciar runtime assíncrono Tokio");
        Self {
            runtime,
            ui_tx,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn start_device_monitor(&self) {
        let tx = self.ui_tx.clone();
        self.runtime.spawn(async move {
            if let Ok(devices) = tux2win_core::device::list_safe_usb_devices().await {
                let _ = tx.send(UiEvent::DevicesUpdated(devices)).await;
            }
            let _ = tux2win_core::device::watch_usb_hotplug(move |updated_list| {
                let _ = tx.send_blocking(UiEvent::DevicesUpdated(updated_list));
            })
            .await;
        });
    }

    pub fn start_write_job(&self, config: WriteJobConfig) {
        self.cancel_flag.store(false, Ordering::SeqCst);
        let cancel = self.cancel_flag.clone();
        let ui_tx = self.ui_tx.clone();

        self.runtime.spawn(async move {
            let (core_tx, mut core_rx) = tokio::sync::mpsc::unbounded_channel();

            let forward_tx = ui_tx.clone();
            tokio::spawn(async move {
                while let Some(ev) = core_rx.recv().await {
                    let _ = forward_tx.send(UiEvent::JobProgress(ev)).await;
                }
            });

            if let Err(err) =
                tux2win_core::execute_windows_usb_job(config, cancel, core_tx.clone()).await
            {
                let _ = core_tx.send(ProgressEvent::Failed(err.to_string()));
            }
        });
    }

    pub fn request_cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }
}
