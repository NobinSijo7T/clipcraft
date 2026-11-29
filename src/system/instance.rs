// AUD-010: use kernel flock(2) for a real advisory lock preventing duplicate daemons
use nix::fcntl::{Flock, FlockArg};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

pub struct InstanceGuard {
    _lock: Flock<File>,
}

/// Acquire an exclusive advisory flock on `clipcraft.lock`.
/// Returns `None` if another instance already holds the lock.
pub fn acquire_single_instance(data_dir: &Path) -> Option<InstanceGuard> {
    let lock_path = data_dir.join("clipcraft.lock");
    // Open (or create) lock file; do NOT truncate before we hold the lock.
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .ok()?;
    // AUD-010: non-blocking exclusive flock — returns None if another PID holds it.
    let lock = Flock::lock(file, FlockArg::LockExclusiveNonblock).ok()?;
    // After acquiring, write our PID for diagnostics.
    {
        let mut f: &File = &lock;
        let _ = f.set_len(0);
        let _ = writeln!(f, "{}", std::process::id());
    }
    Some(InstanceGuard { _lock: lock })
}
