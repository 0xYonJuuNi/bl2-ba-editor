//! Timestamped profile backups and exact-byte restoration.
//!
//! Backups are sibling files named `<profile>.<milliseconds-since-epoch>`.
//! They can be listed newest-first, and either a selected backup or the newest
//! backup can replace the profile through an atomic rename while preserving
//! the profile's permissions.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};

/// Return the path for a new timestamped backup beside `file`.
pub fn backup_path(file: &Path) -> Result<PathBuf> {
    let name = file
        .file_name()
        .context("Profile path has no filename")?
        .to_string_lossy();
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    Ok(file.with_file_name(format!("{name}.{stamp}")))
}

/// List all timestamped backups for `file`, newest first.
pub fn list_backups(file: &Path) -> Result<Vec<PathBuf>> {
    let parent = file.parent().unwrap_or_else(|| Path::new("."));
    let name = file
        .file_name()
        .context("Profile path has no filename")?
        .to_string_lossy();
    let prefix = format!("{name}.");
    let mut candidates = Vec::new();
    for entry in fs::read_dir(parent)
        .with_context(|| format!("Cannot list backups for {}", file.display()))?
    {
        let path = entry?.path();
        if !path.is_file() {
            continue;
        }
        if let Some(candidate) = path
            .file_name()
            .and_then(|x| x.to_str())
            .and_then(|x| x.strip_prefix(&prefix))
            && let Ok(timestamp) = candidate.parse::<u128>()
        {
            candidates.push((timestamp, path));
        }
    }
    candidates.sort_by(
        |(left_timestamp, left_path), (right_timestamp, right_path)| {
            right_timestamp
                .cmp(left_timestamp)
                .then_with(|| left_path.cmp(right_path))
        },
    );
    Ok(candidates.into_iter().map(|(_, path)| path).collect())
}

/// Find the backup with the highest numeric timestamp for `file`.
pub fn newest_backup(file: &Path) -> Result<PathBuf> {
    list_backups(file)?
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("No timestamped backup found for {}", file.display()))
}

/// Copy the current on-disk profile to a new timestamped backup.
///
/// This does not save or otherwise change the supplied profile.
pub fn create_backup(file: &Path) -> Result<PathBuf> {
    let backup = backup_path(file)?;
    fs::copy(file, &backup)
        .with_context(|| format!("Cannot create backup {}", backup.display()))?;
    Ok(backup)
}

/// Restore a selected timestamped backup to `file` using exact bytes.
///
/// The returned path identifies the backup that was restored.
pub fn restore_backup(file: &Path, backup: &Path) -> Result<PathBuf> {
    let bytes =
        fs::read(backup).with_context(|| format!("Cannot read backup {}", backup.display()))?;
    atomic_write(file, &bytes)
        .with_context(|| format!("Cannot restore profile: {}", file.display()))?;
    Ok(backup.to_path_buf())
}

/// Restore the newest timestamped backup to `file` using exact bytes.
///
/// The returned path identifies the backup that was restored.
pub fn restore_newest(file: &Path) -> Result<PathBuf> {
    let backup = newest_backup(file)?;
    restore_backup(file, &backup)
}

/// Replace `path` with `bytes` through a synchronized sibling temporary file.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut temp = path.as_os_str().to_os_string();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    let result = (|| -> Result<()> {
        use std::io::Write;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        if let Ok(meta) = fs::metadata(path) {
            fs::set_permissions(&temp, meta.permissions())?;
        }
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
