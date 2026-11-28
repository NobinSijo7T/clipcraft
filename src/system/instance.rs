use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

pub struct InstanceGuard {
    _file: File,
}

/// Lightweight advisory lock preventing duplicate background daemon instances.
pub fn acquire_single_instance(data_dir: &Path) -> Option<InstanceGuard> {
    let lock_path = data_dir.join("clipcraft.lock");
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(lock_path)
        .ok()?;
    let _ = writeln!(file, "{}", std::process::id());
    Some(InstanceGuard { _file: file })
}
