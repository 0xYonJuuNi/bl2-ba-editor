//! Application-level profile use cases.
//!
//! The binary profile engine remains in `crate::profile`; this module handles
//! loading, domain-value access, validation, and persistence for the CLI and
//! any future front ends.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

use crate::profile::{
    container::{compress_profile, decompress_profile},
    converter::ProfileDataConverter,
    data::ProfileData,
    entry::ProfileEntry,
    reader::read_entries,
    stats::STAT_COUNT,
    writer::write_entries,
};

pub const STAT_NAMES: [&str; STAT_COUNT] = [
    "Maximum Health",
    "Shield Capacity",
    "Shield Recharge Delay",
    "Shield Recharge Rate",
    "Melee Damage",
    "Grenade Damage",
    "Gun Accuracy",
    "Gun Damage",
    "Fire Rate",
    "Recoil Reduction",
    "Reload Speed",
    "Elemental Effect Chance",
    "Elemental Effect Damage",
    "Critical Hit Damage",
];

/// A profile loaded from disk and decoded into its domain representation.
///
/// The original entry records are retained so the profile engine can preserve
/// unrelated and unknown entries when the profile is saved.
#[derive(Debug, Clone)]
pub struct LoadedProfile {
    entries: Vec<ProfileEntry>,
    data: ProfileData,
}

impl LoadedProfile {
    pub fn entries(&self) -> &[ProfileEntry] {
        &self.entries
    }

    pub fn data(&self) -> &ProfileData {
        &self.data
    }
}

/// Read, decompress, parse, and decode a profile.
pub fn load_profile(path: &Path) -> Result<LoadedProfile> {
    let compressed =
        fs::read(path).with_context(|| format!("Cannot read profile: {}", path.display()))?;

    let uncompressed = decompress_profile(&compressed).context("Cannot decompress profile")?;

    let mut cursor = std::io::Cursor::new(&uncompressed);
    let entries = read_entries(&mut cursor).context("Cannot parse profile entries")?;

    let converter = ProfileDataConverter::new();
    let data = converter
        .decode_entries(&entries)
        .context("Cannot decode profile data")?;

    Ok(LoadedProfile { entries, data })
}

pub(crate) fn save_profile(
    path: &Path,
    data: &ProfileData,
    entries: &[ProfileEntry],
) -> Result<()> {
    let converter = ProfileDataConverter::new();

    let updated_entries = converter
        .encode_entries(data, entries)
        .context("Cannot encode profile entries")?;

    let mut uncompressed = Vec::new();
    write_entries(&mut uncompressed, &updated_entries)
        .context("Cannot serialize profile entries")?;

    let compressed = compress_profile(&uncompressed).context("Cannot compress profile")?;

    // Verify the newly generated container before replacing the original.
    let verified = decompress_profile(&compressed)
        .context("Generated profile failed decompression verification")?;

    ensure!(
        verified == uncompressed,
        "Generated profile failed verification"
    );

    let mut temporary_name = path.as_os_str().to_os_string();
    temporary_name.push(".tmp");
    let temporary_path = PathBuf::from(temporary_name);

    let result = (|| -> Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);

        let mut file = options.open(&temporary_path).with_context(|| {
            format!("Cannot create temporary file: {}", temporary_path.display())
        })?;

        file.write_all(&compressed)?;
        file.sync_all()?;

        if let Ok(metadata) = fs::metadata(path) {
            fs::set_permissions(&temporary_path, metadata.permissions())?;
        }

        fs::rename(&temporary_path, path)
            .with_context(|| format!("Cannot replace profile: {}", path.display()))?;

        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }

    result
}
