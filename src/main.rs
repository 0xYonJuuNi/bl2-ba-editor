use std::{ffi::OsString, path::PathBuf};

use anyhow::Result;

use bl2_ba_editor::app::interactive;

fn main() -> Result<()> {
    let path = profile_path(std::env::args_os().skip(1))?;
    interactive::run(&path)
}

/// Read the single profile path without pulling in a CLI argument parser.
fn profile_path(args: impl IntoIterator<Item = OsString>) -> Result<PathBuf> {
    let mut args = args.into_iter();
    let first = args.next().ok_or_else(usage_error)?;
    let path = if first == "-f" || first == "--file" {
        args.next().ok_or_else(usage_error)?
    } else {
        first
    };

    if args.next().is_some() {
        return Err(usage_error());
    }
    Ok(PathBuf::from(path))
}

fn usage_error() -> anyhow::Error {
    anyhow::anyhow!("Usage: bl2-ba-editor [--file] <profile>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_path_accepts_positional_and_file_flag_forms() {
        assert_eq!(
            profile_path([OsString::from("profile.bin")]).unwrap(),
            PathBuf::from("profile.bin")
        );
        assert_eq!(
            profile_path([OsString::from("--file"), OsString::from("save.bin")]).unwrap(),
            PathBuf::from("save.bin")
        );
        assert_eq!(
            profile_path([OsString::from("-f"), OsString::from("other.bin")]).unwrap(),
            PathBuf::from("other.bin")
        );
    }

    #[test]
    fn profile_path_rejects_missing_and_extra_arguments() {
        assert!(profile_path(std::iter::empty::<OsString>()).is_err());
        assert!(profile_path([OsString::from("--file")]).is_err());
        assert!(
            profile_path([
                OsString::from("backup"),
                OsString::from("--file"),
                OsString::from("profile.bin"),
            ])
            .is_err()
        );
    }
}
