use anyhow::{bail, Result};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{proxy, Connection};

pub type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

#[derive(Debug, Clone)]
pub struct UsbDeviceInfo {
    pub block_object_path: String,
    pub drive_object_path: String,
    pub device_node: String,
    pub persistent_id: String,
    pub vendor: String,
    pub model: String,
    pub serial: String,
    pub size_bytes: u64,
    pub partition_table: String,
    pub removable: bool,
    pub connection_bus: String,
    pub hint_system: bool,
    pub mount_points: Vec<String>,
}

impl UsbDeviceInfo {
    pub fn format_size(&self) -> String {
        let gb = self.size_bytes as f64 / 1_000_000_000.0;
        let gib = self.size_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        format!("{:.2} GB ({:.2} GiB)", gb, gib)
    }

    pub fn validate_safe_target(&self) -> Result<(), String> {
        if self.hint_system {
            return Err("BLOQUEADO: O UDisks2 marca este dispositivo como disco de sistema (HintSystem=true).".into());
        }
        if !self.removable && self.connection_bus != "usb" {
            return Err(format!(
                "BLOQUEADO: Dispositivo não removível e barramento '{}' não é USB.",
                self.connection_bus
            ));
        }
        if self.size_bytes == 0 {
            return Err("BLOQUEADO: Dispositivo sem mídia inserida (0 bytes).".into());
        }
        let critical_mounts = ["/", "/boot", "/boot/efi", "/home", "/usr", "/var"];
        for mp in &self.mount_points {
            if critical_mounts.contains(&mp.as_str()) {
                return Err(format!("BLOQUEADO: Ponto de montagem crítico detectado ({}).", mp));
            }
        }
        Ok(())
    }

    pub async fn revalidate_before_destructive_op(&self) -> Result<()> {
        let by_id = Path::new(&self.persistent_id);
        if !by_id.exists() {
            bail!(
                "FALHA DE SEGURANÇA: O dispositivo '{}' não está mais presente em '{}'.",
                self.model,
                self.persistent_id
            );
        }

        let resolved = fs::canonicalize(by_id)?;
        if resolved.to_string_lossy() != self.device_node {
            bail!(
                "FALHA DE SEGURANÇA: O nó do dispositivo mudou de '{}' para '{}'.",
                self.device_node,
                resolved.display()
            );
        }

        let dev_name = Path::new(&self.device_node)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();

        if !dev_name.starts_with("loop") {
            let sys_removable = format!("/sys/block/{}/removable", dev_name);
            let removable_flag = fs::read_to_string(&sys_removable)
                .unwrap_or_default()
                .trim()
                .to_string();

            if removable_flag != "1" && self.connection_bus != "usb" {
                bail!(
                    "BLOQUEADO PELO KERNEL: '{}' não possui flag removable=1 em sysfs.",
                    self.device_node
                );
            }
        }

        let current_devices = list_safe_usb_devices().await?;
        let still_valid = current_devices.iter().any(|d| {
            d.block_object_path == self.block_object_path
                && d.persistent_id == self.persistent_id
                && d.size_bytes == self.size_bytes
        });

        if !still_valid {
            bail!("FALHA DE SEGURANÇA: Os metadados do dispositivo mudaram antes da gravação.");
        }

        Ok(())
    }
}

#[proxy(
    interface = "org.freedesktop.DBus.ObjectManager",
    default_service = "org.freedesktop.UDisks2",
    default_path = "/org/freedesktop/UDisks2"
)]
trait ObjectManager {
    fn get_managed_objects(&self) -> zbus::Result<ManagedObjects>;

    #[zbus(signal)]
    fn interfaces_added(
        &self,
        object_path: OwnedObjectPath,
        interfaces_and_properties: HashMap<String, HashMap<String, OwnedValue>>,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    fn interfaces_removed(
        &self,
        object_path: OwnedObjectPath,
        interfaces: Vec<String>,
    ) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.UDisks2.Filesystem",
    default_service = "org.freedesktop.UDisks2"
)]
trait UDisks2Filesystem {
    fn unmount(&self, options: HashMap<String, Value<'_>>) -> zbus::Result<()>;
}

pub fn bytes_to_string(val: Option<&OwnedValue>) -> String {
    let Some(v) = val else { return String::new() };
    if let Ok(bytes) = <Vec<u8>>::try_from(v.clone()) {
        let trimmed: Vec<u8> = bytes.into_iter().take_while(|&b| b != 0).collect();
        return String::from_utf8_lossy(&trimmed).trim().to_string();
    }
    String::new()
}

pub fn array_of_bytes_to_strings(val: Option<&OwnedValue>) -> Vec<String> {
    let Some(v) = val else { return Vec::new() };
    if let Ok(list) = <Vec<Vec<u8>>>::try_from(v.clone()) {
        return list
            .into_iter()
            .map(|bytes| {
                let trimmed: Vec<u8> = bytes.into_iter().take_while(|&b| b != 0).collect();
                String::from_utf8_lossy(&trimmed).trim().to_string()
            })
            .filter(|s| !s.is_empty())
            .collect();
    }
    Vec::new()
}

pub async fn list_safe_usb_devices() -> Result<Vec<UsbDeviceInfo>> {
    let connection = Connection::system().await?;
    let proxy = ObjectManagerProxy::new(&connection).await?;
    let objects = proxy.get_managed_objects().await?;
    let mut safe_devices = Vec::new();

    let mut drive_mounts: HashMap<String, Vec<String>> = HashMap::new();
    for (_path, ifaces) in &objects {
        if let (Some(block), Some(fs)) = (
            ifaces.get("org.freedesktop.UDisks2.Block"),
            ifaces.get("org.freedesktop.UDisks2.Filesystem"),
        ) {
            if let Some(drive_val) = block.get("Drive") {
                if let Ok(drive_path) = zbus::zvariant::ObjectPath::try_from(drive_val.clone()) {
                    let mounts = array_of_bytes_to_strings(fs.get("MountPoints"));
                    drive_mounts
                        .entry(drive_path.to_string())
                        .or_default()
                        .extend(mounts);
                }
            }
        }
    }

    for (path, ifaces) in &objects {
        if ifaces.contains_key("org.freedesktop.UDisks2.Partition") {
            continue;
        }
        let Some(block) = ifaces.get("org.freedesktop.UDisks2.Block") else {
            continue;
        };

        let device_node = bytes_to_string(block.get("Device"));
        let is_loop = ifaces.contains_key("org.freedesktop.UDisks2.Loop");

        let drive_path_str = block
            .get("Drive")
            .and_then(|v| zbus::zvariant::ObjectPath::try_from(v.clone()).ok())
            .map(|p| p.to_string())
            .unwrap_or_default();

        let (vendor, model, serial, removable, connection_bus) = if is_loop {
            ("Virtual".to_string(), "Loopback Test Device".to_string(), "LOOP".to_string(), true, "usb".to_string())
        } else {
            if drive_path_str == "/" || drive_path_str.is_empty() {
                continue;
            }
            let Some(drive_ifaces) = objects.get(&OwnedObjectPath::try_from(drive_path_str.clone())?) else {
                continue;
            };
            let Some(drive) = drive_ifaces.get("org.freedesktop.UDisks2.Drive") else {
                continue;
            };
            (
                drive.get("Vendor").and_then(|v| String::try_from(v.clone()).ok()).unwrap_or_default(),
                drive.get("Model").and_then(|v| String::try_from(v.clone()).ok()).unwrap_or_default(),
                drive.get("Serial").and_then(|v| String::try_from(v.clone()).ok()).unwrap_or_default(),
                drive.get("Removable").and_then(|v| bool::try_from(v.clone()).ok()).unwrap_or(false),
                drive.get("ConnectionBus").and_then(|v| String::try_from(v.clone()).ok()).unwrap_or_default(),
            )
        };

        let symlinks = array_of_bytes_to_strings(block.get("Symlinks"));
        let persistent_id = symlinks
            .iter()
            .find(|s| s.starts_with("/dev/disk/by-id/"))
            .cloned()
            .unwrap_or_else(|| device_node.clone());

        let size_bytes = block
            .get("Size")
            .and_then(|v| u64::try_from(v.clone()).ok())
            .unwrap_or(0);

        let hint_system = if is_loop {
            false
        } else {
            block
                .get("HintSystem")
                .and_then(|v| bool::try_from(v.clone()).ok())
                .unwrap_or(true)
        };

        let partition_table = ifaces
            .get("org.freedesktop.UDisks2.PartitionTable")
            .and_then(|pt| pt.get("Type"))
            .and_then(|v| String::try_from(v.clone()).ok())
            .unwrap_or_else(|| "nenhuma".to_string());

        let mount_points = drive_mounts.get(&drive_path_str).cloned().unwrap_or_default();

        let info = UsbDeviceInfo {
            block_object_path: path.to_string(),
            drive_object_path: drive_path_str,
            device_node,
            persistent_id,
            vendor: vendor.trim().to_string(),
            model: model.trim().to_string(),
            serial: serial.trim().to_string(),
            size_bytes,
            partition_table,
            removable,
            connection_bus,
            hint_system,
            mount_points,
        };

        if info.validate_safe_target().is_ok() {
            safe_devices.push(info);
        }
    }

    Ok(safe_devices)
}

pub async fn unmount_all_partitions(conn: &Connection, table_block_path: &str) -> Result<()> {
    let proxy = ObjectManagerProxy::new(conn).await?;
    let objects = proxy.get_managed_objects().await?;

    for (path, ifaces) in &objects {
        if let Some(part) = ifaces.get("org.freedesktop.UDisks2.Partition") {
            let parent = part
                .get("Table")
                .and_then(|v| zbus::zvariant::ObjectPath::try_from(v.clone()).ok())
                .map(|p| p.to_string())
                .unwrap_or_default();

            if parent == table_block_path && ifaces.contains_key("org.freedesktop.UDisks2.Filesystem") {
                if let Ok(fs_proxy) = UDisks2FilesystemProxy::builder(conn).path(path)?.build().await {
                    let _ = fs_proxy.unmount(HashMap::new()).await;
                }
            }
        }
    }
    Ok(())
}

pub async fn watch_usb_hotplug<F>(on_update: F) -> Result<()>
where
    F: Fn(Vec<UsbDeviceInfo>) + Send + 'static,
{
    let connection = Connection::system().await?;
    let proxy = ObjectManagerProxy::new(&connection).await?;
    let mut added_stream = proxy.receive_interfaces_added().await?;
    let mut removed_stream = proxy.receive_interfaces_removed().await?;

    loop {
        tokio::select! {
            Some(sig) = added_stream.next() => {
                if let Ok(args) = sig.args() {
                    if args.interfaces_and_properties.contains_key("org.freedesktop.UDisks2.Block") {
                        if let Ok(list) = list_safe_usb_devices().await {
                            on_update(list);
                        }
                    }
                }
            }
            Some(sig) = removed_stream.next() => {
                if let Ok(args) = sig.args() {
                    if args.interfaces.iter().any(|i| i == "org.freedesktop.UDisks2.Block") {
                        if let Ok(list) = list_safe_usb_devices().await {
                            on_update(list);
                        }
                    }
                }
            }
        }
    }
}
