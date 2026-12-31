//! Timestamped profile backups and exact-byte restoration.
//!
//! Backups are sibling files named `<profile>.<milliseconds-since-epoch>`.
//! They can be listed newest-first with UTC date labels, deleted individually,
//! or used to replace the profile through an atomic rename while preserving the
//! profile's permissions. Restoring an existing profile first preserves its
//! current bytes in a new backup.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};

/// Return the path for a new timestamped backup beside `file`.
pub fn backup_path(file: &Path) -> Result<PathBuf> {
    let name = file
        .file_name()
        .context("Profile path has no filename")?
        .to_string_lossy();
    let mut stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    loop {
        let candidate = file.with_file_name(format!("{name}.{stamp}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
        stamp = stamp.checked_add(1).context("Backup timestamp overflow")?;
    }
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

/// Return a backup filename prefixed with its bracketed UTC creation date and time.
///
/// The timestamp is the numeric suffix used by [`list_backups`]. Invalid or
/// non-timestamped paths retain their original filename.
pub fn backup_display_name(backup: &Path) -> String {
    let name = backup
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| backup.display().to_string());
    let timestamp = backup
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.rsplit_once('.'))
        .and_then(|(_, timestamp)| timestamp.parse::<u128>().ok());
    match timestamp {
        Some(timestamp) => format!("[{}]  {name}", format_timestamp(timestamp)),
        None => name,
    }
}

fn format_timestamp(timestamp: u128) -> String {
    let seconds = timestamp / 1_000;
    let days = seconds / 86_400;
    let seconds_of_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
}

// Convert days since 1970-01-01 to a Gregorian calendar date. This is the
// civil-from-days algorithm, expressed with unsigned arithmetic because backup
// timestamps are non-negative.
fn civil_from_days(days: u128) -> (u128, u128, u128) {
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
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
/// If `file` exists, its current bytes are first copied to a new backup. The
/// returned path identifies the backup that was restored.
pub fn restore_backup(file: &Path, backup: &Path) -> Result<PathBuf> {
    let bytes =
        fs::read(backup).with_context(|| format!("Cannot read backup {}", backup.display()))?;
    if file.exists() {
        create_backup(file)
            .with_context(|| format!("Cannot create backup before restoring {}", file.display()))?;
    }
    atomic_write(file, &bytes)
        .with_context(|| format!("Cannot restore profile: {}", file.display()))?;
    Ok(backup.to_path_buf())
}

/// Delete a timestamped backup belonging to `file`.
///
/// The profile itself is not changed. The returned path identifies the deleted
/// backup.
pub fn delete_backup(file: &Path, backup: &Path) -> Result<PathBuf> {
    ensure!(
        list_backups(file)?
            .into_iter()
            .any(|candidate| candidate == backup),
        "Backup {} does not belong to profile {}",
        backup.display(),
        file.display()
    );
    fs::remove_file(backup)
        .with_context(|| format!("Cannot delete backup {}", backup.display()))?;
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
