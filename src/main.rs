use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};

use bl2_profile_editor::{
    app::profile::{self, SetOutcome},
    profile::{
        container::{compress_profile, decompress_profile},
        reader::read_entries,
        writer::write_entries,
    },
};

#[derive(Parser)]
#[command(name = "bl2", version, about = "Offline Borderlands 2 profile editor")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Display known profile values.
    Get {
        #[arg(short, long)]
        file: PathBuf,
        values: Vec<String>,
    },
    /// Change known profile values.
    Set {
        #[arg(short, long)]
        file: PathBuf,
        #[arg(required = true, num_args = 1..)]
        assignments: Vec<String>,
    },
    /// Create a timestamped byte-for-byte backup beside the profile.
    Backup {
        #[arg(short, long)]
        file: PathBuf,
    },
    /// Restore the newest timestamped backup beside the profile.
    Undo {
        #[arg(short, long)]
        file: PathBuf,
    },
    /// Convert between the supported binary container representations.
    Convert {
        input: PathBuf,
        #[arg(long, value_enum, default_value_t = Format::Auto)]
        input_format: Format,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, value_enum, default_value_t = Format::Auto)]
        output_format: Format,
    },
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
enum Format {
    Auto,
    CompressedLzo,
    Binary,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Commands::Get { file, values } => {
            let loaded = profile::load_profile(&file)?;
            for (name, value) in profile::get_values(loaded.data(), &values)? {
                println!("{name:<26} = {value}");
            }
        }
        Commands::Set { file, assignments } => {
            let loaded = profile::load_profile(&file)?;
            match profile::set_values(&file, &loaded, &assignments)? {
                SetOutcome::NoChanges => println!("No values changed."),
                SetOutcome::Changed(changes) => {
                    for change in changes {
                        println!("{:<26} {} → {}", change.name, change.before, change.after);
                    }
                }
            }
        }
        Commands::Backup { file } => {
            let backup = backup_path(&file)?;
            std::fs::copy(&file, &backup)
                .with_context(|| format!("Cannot create backup {}", backup.display()))?;
            println!("Backup saved: {}", backup.display());
        }
        Commands::Undo { file } => {
            let backup = newest_backup(&file)?;
            let bytes = std::fs::read(&backup)?;
            atomic_write(&file, &bytes)?;
            println!("Restored from {}", backup.display());
        }
        Commands::Convert {
            input,
            input_format,
            output,
            output_format,
        } => {
            let source_format = resolve_format(&input, input_format)?;
            let destination_format = resolve_output_format(&output, output_format)?;
            let source = std::fs::read(&input)
                .with_context(|| format!("Cannot read {}", input.display()))?;
            let uncompressed = match source_format {
                Format::CompressedLzo => decompress_profile(&source)?,
                Format::Binary => source,
                Format::Auto => unreachable!(),
            };
            // Parse before writing: malformed entry streams are never copied as valid profiles.
            let mut cursor = std::io::Cursor::new(&uncompressed);
            let entries = read_entries(&mut cursor).context("Invalid binary profile entries")?;
            if destination_format == Format::Binary {
                atomic_write(&output, &uncompressed)?;
            } else {
                let mut bytes = Vec::new();
                write_entries(&mut bytes, &entries)?;
                let encoded = compress_profile(&bytes)?;
                atomic_write(&output, &encoded)?;
            }
        }
    }
    Ok(())
}

fn resolve_format(path: &std::path::Path, format: Format) -> Result<Format> {
    if format != Format::Auto {
        return Ok(format);
    }
    let bytes = std::fs::read(path)?;
    if bytes.len() >= 20 && decompress_profile(&bytes).is_ok() {
        Ok(Format::CompressedLzo)
    } else {
        Ok(Format::Binary)
    }
}
fn resolve_output_format(path: &std::path::Path, format: Format) -> Result<Format> {
    if format != Format::Auto {
        return Ok(format);
    }
    match path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "bin" | "profile" => Ok(Format::CompressedLzo),
        _ => Ok(Format::Binary),
    }
}
fn backup_path(file: &std::path::Path) -> Result<PathBuf> {
    let name = file
        .file_name()
        .context("Profile path has no filename")?
        .to_string_lossy();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis();
    Ok(file.with_file_name(format!("{name}.{stamp}")))
}
fn newest_backup(file: &std::path::Path) -> Result<PathBuf> {
    let parent = file.parent().unwrap_or_else(|| std::path::Path::new("."));
    let name = file
        .file_name()
        .context("Profile path has no filename")?
        .to_string_lossy();
    let prefix = format!("{name}.");
    let mut candidates = Vec::new();
    for entry in std::fs::read_dir(parent)? {
        let path = entry?.path();
        if let Some(candidate) = path
            .file_name()
            .and_then(|x| x.to_str())
            .and_then(|x| x.strip_prefix(&prefix))
        {
            if let Ok(timestamp) = candidate.parse::<u128>() {
                candidates.push((timestamp, path));
            }
        }
    }
    candidates.sort_by_key(|(timestamp, _)| *timestamp);
    candidates
        .pop()
        .map(|(_, path)| path)
        .ok_or_else(|| anyhow::anyhow!("No timestamped backup found for {}", file.display()))
}
fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    let mut temp = path.as_os_str().to_os_string();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    let result = (|| -> Result<()> {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        if let Ok(meta) = std::fs::metadata(path) {
            std::fs::set_permissions(&temp, meta.permissions())?;
        }
        std::fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_dir() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("bl2-cli-test-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn undo_selects_highest_numeric_timestamp_and_restores_exact_bytes() {
        let dir = temp_dir();
        let profile = dir.join("profile.bin");
        fs::write(&profile, b"current").unwrap();
        fs::write(dir.join("profile.bin.100"), b"older").unwrap();
        fs::write(dir.join("profile.bin.200"), b"newest").unwrap();
        fs::write(dir.join("profile.bin.not-a-time"), b"ignore").unwrap();

        let backup = newest_backup(&profile).unwrap();
        assert_eq!(backup.file_name().unwrap(), "profile.bin.200");
        atomic_write(&profile, &fs::read(backup).unwrap()).unwrap();
        assert_eq!(fs::read(&profile).unwrap(), b"newest");

        fs::remove_dir_all(dir).unwrap();
    }
}
