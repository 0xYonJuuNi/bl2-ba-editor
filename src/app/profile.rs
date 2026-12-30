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

use anyhow::{Context, Result, bail, ensure};

use crate::profile::{
    container::{compress_profile, decompress_profile},
    converter::ProfileDataConverter,
    data::ProfileData,
    entry::ProfileEntry,
    reader::read_entries,
    stats::{MAXIMUM_STAT_VALUE, STAT_COUNT},
    writer::write_entries,
};

const STAT_NAMES: [&str; STAT_COUNT] = [
    "MAXIMUM_HEALTH",
    "SHIELD_CAPACITY",
    "SHIELD_RECHARGE_DELAY",
    "SHIELD_RECHARGE_RATE",
    "MELEE_DAMAGE",
    "GRENADE_DAMAGE",
    "GUN_ACCURACY",
    "GUN_DAMAGE",
    "FIRE_RATE",
    "RECOIL_REDUCTION",
    "RELOAD_SPEED",
    "ELEMENTAL_EFFECT_CHANCE",
    "ELEMENTAL_EFFECT_DAMAGE",
    "CRITICAL_HIT_DAMAGE",
];

const VALUE_NAMES: &[&str] = &[
    "GOLDEN_KEYS",
    "BADASS_RANK",
    "BADASS_TOKENS",
    "MAXIMUM_HEALTH",
    "SHIELD_CAPACITY",
    "SHIELD_RECHARGE_DELAY",
    "SHIELD_RECHARGE_RATE",
    "MELEE_DAMAGE",
    "GRENADE_DAMAGE",
    "GUN_ACCURACY",
    "GUN_DAMAGE",
    "FIRE_RATE",
    "RECOIL_REDUCTION",
    "RELOAD_SPEED",
    "ELEMENTAL_EFFECT_CHANCE",
    "ELEMENTAL_EFFECT_DAMAGE",
    "CRITICAL_HIT_DAMAGE",
    "ALL_CUSTOMIZATIONS",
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

/// A value change suitable for presentation by a CLI or another front end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueChange {
    pub name: String,
    pub before: String,
    pub after: String,
}

/// Result of applying a set operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetOutcome {
    NoChanges,
    Changed(Vec<ValueChange>),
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

/// Return requested profile values. An empty request returns every known value.
pub fn get_values(data: &ProfileData, requested: &[String]) -> Result<Vec<(String, String)>> {
    let names: Vec<String> = if requested.is_empty() {
        VALUE_NAMES.iter().map(|name| (*name).to_string()).collect()
    } else {
        requested
            .iter()
            .map(|name| name.to_ascii_uppercase())
            .collect()
    };

    names
        .iter()
        .map(|name| Ok((name.clone(), get_value(data, name)?)))
        .collect()
}

/// Apply assignments, validate the complete change set, and persist it.
///
/// All requested values are validated before the profile is written. If any
/// assignment is invalid, the original file remains untouched.
pub fn set_values(
    path: &Path,
    loaded: &LoadedProfile,
    assignments: &[String],
) -> Result<SetOutcome> {
    ensure!(
        assignments.len().is_multiple_of(2),
        "Assignments must be TYPE VALUE pairs"
    );

    let mut expanded = Vec::new();

    if assignments.len() == 2 && assignments[0].eq_ignore_ascii_case("all") {
        ensure!(
            assignments[1].eq_ignore_ascii_case("max"),
            "Only 'set all max' is supported"
        );

        for name in VALUE_NAMES {
            expanded.push((*name).to_string());
            expanded.push("max".to_string());
        }
    } else {
        expanded = assignments.to_vec();
    }

    let original = &loaded.data;
    let mut updated = original.clone();

    for pair in expanded.as_chunks::<2>().0 {
        let name = pair[0].to_ascii_uppercase();
        updated =
            apply_value(updated, &name, &pair[1]).with_context(|| format!("Cannot set {name}"))?;
    }

    let mut changes = Vec::new();

    for name in VALUE_NAMES {
        let before = get_value(original, name)?;
        let after = get_value(&updated, name)?;

        if before != after {
            changes.push(ValueChange {
                name: (*name).to_string(),
                before,
                after,
            });
        }
    }

    if changes.is_empty() {
        return Ok(SetOutcome::NoChanges);
    }

    // Write only after every requested change has passed validation.
    save_profile(path, &updated, &loaded.entries)?;

    Ok(SetOutcome::Changed(changes))
}

fn save_profile(path: &Path, data: &ProfileData, entries: &[ProfileEntry]) -> Result<()> {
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

fn stat_index(name: &str) -> Option<usize> {
    STAT_NAMES.iter().position(|stat_name| *stat_name == name)
}

fn get_value(data: &ProfileData, name: &str) -> Result<String> {
    match name {
        "GOLDEN_KEYS" => Ok(data.golden_keys().to_string()),
        "BADASS_RANK" => Ok(data.badass_rank().to_string()),
        "BADASS_TOKENS" => Ok(data.badass_tokens().to_string()),
        "ALL_CUSTOMIZATIONS" => Ok(data.is_all_customizations_unlocked().to_string()),
        _ => {
            let index = stat_index(name).ok_or_else(|| anyhow::anyhow!("Unknown value: {name}"))?;
            Ok(data.stats().values()[index].to_string())
        }
    }
}

fn apply_value(mut data: ProfileData, name: &str, input: &str) -> Result<ProfileData> {
    let value = input.to_ascii_lowercase();

    match name {
        "GOLDEN_KEYS" => {
            let parsed = if value == "max" {
                255
            } else {
                input
                    .parse::<i32>()
                    .context("GOLDEN_KEYS must be an integer")?
            };

            ensure!(
                (0..=255).contains(&parsed),
                "GOLDEN_KEYS must be between 0 and 255"
            );

            data = data.with_golden_keys(parsed);
        }

        "BADASS_RANK" => {
            let parsed = if value == "max" {
                2_000_000_000
            } else {
                input
                    .parse::<u32>()
                    .context("BADASS_RANK must be an integer")?
            };

            ensure!(parsed <= 2_000_000_000, "BADASS_RANK exceeds maximum");
            data = data.with_badass_rank(parsed);
        }

        "BADASS_TOKENS" => {
            let parsed = if value == "max" {
                500
            } else {
                input
                    .parse::<u32>()
                    .context("BADASS_TOKENS must be an integer")?
            };

            ensure!(parsed <= 500, "BADASS_TOKENS exceeds maximum");
            data = data.with_badass_tokens(parsed);
        }

        "ALL_CUSTOMIZATIONS" => match value.as_str() {
            "true" | "1" | "max" => {
                data = data.with_unlocked_customizations();
            }
            "false" | "0" => {
                data = data.with_locked_customizations();
            }
            _ => bail!("ALL_CUSTOMIZATIONS must be true or false"),
        },

        _ => {
            let index = stat_index(name).ok_or_else(|| anyhow::anyhow!("Unknown value: {name}"))?;

            let parsed = if value == "max" {
                MAXIMUM_STAT_VALUE
            } else {
                input.parse::<f64>().context("Stat value must be numeric")?
            };

            ensure!(
                parsed.is_finite() && (0.0..=MAXIMUM_STAT_VALUE).contains(&parsed),
                "Stat value must be between 0 and {MAXIMUM_STAT_VALUE}"
            );

            data = data.with_stat(index, parsed)?;
        }
    }

    Ok(data)
}

fn badass_token_removal(tokens: u32) -> f64 {
    if tokens == 0 {
        return 0.0;
    }

    (tokens as f64).powf(0.75)
        - ((tokens - 1) as f64).powf(0.75)
}

fn badass_token_addition(tokens: u32) -> f64 {
    ((tokens + 1) as f64).powf(0.75)
        - (tokens as f64).powf(0.75)
}