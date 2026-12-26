use std::fs::{self, File};
use std::io::Write;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tempfile::tempdir;
use tokio::sync::mpsc;
use tux2win_core::device::UsbDeviceInfo;
use tux2win_core::iso_inspector::inspect_mounted_windows_iso;
use tux2win_core::verifier::verify_written_files;
use tux2win_core::writer::extract_windows_files;
use tux2win_core::{
    sanitize_volume_label, FileSystemType, PartitionScheme, TargetSystem, WriteJobConfig,
};

fn mock_usb_device(hint_system: bool, bus: &str) -> UsbDeviceInfo {
    UsbDeviceInfo {
        block_object_path: "/org/freedesktop/UDisks2/block_devices/sdb".into(),
        drive_object_path: "/org/freedesktop/UDisks2/drives/SanDisk_Ultra".into(),
        device_node: "/dev/sdb".into(),
        persistent_id: "/dev/disk/by-id/usb-SanDisk_Ultra_12345".into(),
        vendor: "SanDisk".into(),
        model: "Ultra USB 3.0".into(),
        serial: "12345".into(),
        size_bytes: 16_000_000_000,
        partition_table: "gpt".into(),
        removable: bus == "usb",
        connection_bus: bus.into(),
        hint_system,
        mount_points: vec![],
    }
}

#[test]
fn test_blocks_internal_or_system_disks() {
    let nvme_system = mock_usb_device(true, "nvme");
    assert!(nvme_system.validate_safe_target().is_err());

    let sata_disk = mock_usb_device(false, "sata");
    assert!(sata_disk.validate_safe_target().is_err());

    let valid_usb = mock_usb_device(false, "usb");
    assert!(valid_usb.validate_safe_target().is_ok());
}

#[test]
fn test_sanitize_volume_labels() {
    assert_eq!(
        sanitize_volume_label("Windows 11 Pro x64!", FileSystemType::Fat32),
        "WINDOWS 11"
    );
    assert_eq!(
        sanitize_volume_label("Windows 11 Pro", FileSystemType::Ntfs),
        "Windows 11 Pro"
    );
}

#[test]
fn test_rejects_invalid_partition_and_firmware_combinations() {
    let usb = mock_usb_device(false, "usb");

    let invalid_cfg = WriteJobConfig {
        iso_path: "/tmp/win11.iso".into(),
        target_device: usb,
        partition_scheme: PartitionScheme::Gpt,
        target_system: TargetSystem::BiosOrUefiCsm,
        file_system: FileSystemType::Fat32,
        volume_label: "WIN11".into(),
        verify_after_write: true,
    };
    assert!(invalid_cfg.validate().is_err());
}

#[test]
fn test_iso_inspection_copy_and_sha256_verification() {
    let iso_dir = tempdir().unwrap();
    let usb_dir = tempdir().unwrap();

    fs::create_dir_all(iso_dir.path().join("efi/boot")).unwrap();
    fs::create_dir_all(iso_dir.path().join("sources")).unwrap();
    File::create(iso_dir.path().join("efi/boot/bootx64.efi"))
        .unwrap()
        .write_all(b"MOCK_EFI_BINARY")
        .unwrap();
    File::create(iso_dir.path().join("sources/install.wim"))
        .unwrap()
        .write_all(b"MOCK_WIM_CONTENT_DATA")
        .unwrap();

    let report = inspect_mounted_windows_iso(iso_dir.path()).unwrap();
    assert!(report.has_efi_boot);
    assert!(!report.requires_wim_split_for_fat32);

    let cfg = WriteJobConfig {
        iso_path: "/tmp/mock.iso".into(),
        target_device: mock_usb_device(false, "usb"),
        partition_scheme: PartitionScheme::Gpt,
        target_system: TargetSystem::UefiNonCsm,
        file_system: FileSystemType::Fat32,
        volume_label: "WIN11".into(),
        verify_after_write: true,
    };

    let (tx, _rx) = mpsc::unbounded_channel();
    let cancel = Arc::new(AtomicBool::new(false));

    let records = extract_windows_files(
        iso_dir.path(),
        usb_dir.path(),
        &report,
        &cfg,
        cancel.clone(),
        &tx,
    )
    .unwrap();

    assert_eq!(records.len(), 2);
    assert!(verify_written_files(usb_dir.path(), &records, &cancel, &tx).is_ok());

    File::create(usb_dir.path().join("sources/install.wim"))
        .unwrap()
        .write_all(b"CORRUPTED_DATA")
        .unwrap();
    assert!(verify_written_files(usb_dir.path(), &records, &cancel, &tx).is_err());
}
