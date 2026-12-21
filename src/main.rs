use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};

use bl2_profile_editor::profile::{
    container::{compress_profile, decompress_profile},
    converter::ProfileDataConverter,
    data::ProfileData,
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

#[derive(Parser)]
#[command(name = "bl2", version, about = "Borderlands 2 Profile Editor")]
struct Cli {
    #[arg(short, long, global = true)]
    file: PathBuf,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Display profile values.
    Get {
        /// Values to display. Displays everything if omitted.
        values: Vec<String>,
    },

    /// Change profile values.
    Set {
        /// TYPE VALUE pairs, or "all max".
        #[arg(required = true, num_args = 1..)]
        assignments: Vec<String>,
    },
}

fn load_profile(
    path: &Path,
) -> Result<(
    Vec<u8>,
    Vec<bl2_profile_editor::profile::entry::ProfileEntry>,
    ProfileData,
)> {
    let compressed =
        fs::read(path).with_context(|| format!("Cannot read profile: {}", path.display()))?;

    let uncompressed = decompress_profile(&compressed).context("Cannot decompress profile")?;

    let mut cursor = std::io::Cursor::new(&uncompressed);
    let entries = read_entries(&mut cursor).context("Cannot parse profile entries")?;

    let converter = ProfileDataConverter::new();
    let data = converter
        .decode_entries(&entries)
        .context("Cannot decode profile data")?;

    Ok((compressed, entries, data))
}

fn save_profile(
    path: &Path,
    data: &ProfileData,
    entries: &[bl2_profile_editor::profile::entry::ProfileEntry],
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

fn stat_index(name: &str) -> Option<usize> {
    STAT_NAMES.iter().position(|n| *n == name)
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

fn display_value(name: &str, value: &str) {
    println!("{name:<26} = {value}");
}

fn get_command(data: &ProfileData, requested: &[String]) -> Result<()> {
    let names: Vec<String> = if requested.is_empty() {
        VALUE_NAMES.iter().map(|s| s.to_string()).collect()
    } else {
        requested.iter().map(|s| s.to_ascii_uppercase()).collect()
    };

    for name in &names {
        let value = get_value(data, name)?;
        display_value(name, &value);
    }

    Ok(())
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

fn set_command(
    path: &Path,
    entries: &[bl2_profile_editor::profile::entry::ProfileEntry],
    original: ProfileData,
    assignments: &[String],
) -> Result<()> {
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

    let mut updated = original.clone();

    for pair in expanded.as_chunks::<2>().0 {
        let name = pair[0].to_ascii_uppercase();
        updated =
            apply_value(updated, &name, &pair[1]).with_context(|| format!("Cannot set {name}"))?;
    }

    let mut changes = Vec::new();

    for name in VALUE_NAMES {
        let before = get_value(&original, name)?;
        let after = get_value(&updated, name)?;

        if before != after {
            changes.push((name, before, after));
        }
    }

    if changes.is_empty() {
        println!("No values changed.");
        return Ok(());
    }

    // Write only after every requested change has passed validation.
    save_profile(path, &updated, entries)?;

    for (name, before, after) in changes {
        println!("{name:<26} {before} → {after}");
    }

    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let (compressed, entries, data) = load_profile(&cli.file)?;

    // Keep the original file untouched until a successful set operation.
    let _original_size = compressed.len();

    match cli.command {
        Commands::Get { values } => {
            println!("Borderlands 2 Profile Editor");
            println!("Profile: {}", cli.file.display());
            println!();
            get_command(&data, &values)?;
        }

        Commands::Set { assignments } => {
            set_command(&cli.file, &entries, data, &assignments)?;
        }
    }

    Ok(())
}
