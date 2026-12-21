use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use bl2_profile_editor::app::profile::{self, SetOutcome};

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

fn main() -> Result<()> {
    let cli = Cli::parse();
    let loaded = profile::load_profile(&cli.file)?;

    match cli.command {
        Commands::Get { values } => {
            println!("Borderlands 2 Profile Editor");
            println!("Profile: {}", cli.file.display());
            println!();

            for (name, value) in profile::get_values(loaded.data(), &values)? {
                println!("{name:<26} = {value}");
            }
        }

        Commands::Set { assignments } => {
            match profile::set_values(&cli.file, &loaded, &assignments)? {
                SetOutcome::NoChanges => println!("No values changed."),
                SetOutcome::Changed(changes) => {
                    for change in changes {
                        println!("{:<26} {} → {}", change.name, change.before, change.after);
                    }
                }
            }
        }
    }

    Ok(())
}
