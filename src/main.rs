use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

use bl2_profile_editor::app::{backup, interactive};

#[derive(Parser)]
#[command(name = "bl2", version, about = "Offline Borderlands 2 profile editor")]
struct Cli {
    /// Profile to open in interactive mode when no subcommand is given.
    #[arg(short = 'f', long = "file", value_name = "PROFILE")]
    interactive_file: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the interactive badass distribution editor.
    #[command(alias = "interactive")]
    Edit {
        #[arg(short, long)]
        file: PathBuf,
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
}

fn main() -> Result<()> {
    let Cli {
        interactive_file,
        command,
    } = Cli::parse();
    let command = match command {
        Some(command) => command,
        None => Commands::Edit {
            file: interactive_file.context("Interactive mode requires --file <profile>")?,
        },
    };

    match command {
        Commands::Edit { file } => interactive::run(&file)?,
        Commands::Backup { file } => {
            let backup = backup::create_backup(&file)?;
            println!("Backup saved: {}", backup.display());
        }
        Commands::Undo { file } => {
            let backup = backup::restore_newest(&file)?;
            println!("Restored from {}", backup.display());
        }
    }
    Ok(())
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

        let backup = backup::newest_backup(&profile).unwrap();
        assert_eq!(backup.file_name().unwrap(), "profile.bin.200");
        backup::atomic_write(&profile, &fs::read(backup).unwrap()).unwrap();
        assert_eq!(fs::read(&profile).unwrap(), b"newest");

        fs::remove_dir_all(dir).unwrap();
    }
}
