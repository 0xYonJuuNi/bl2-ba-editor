//! Platform-specific profile discovery and persisted profile selection.
//!
//! Explicit profile paths are handled by the binary. This module is used when
//! no path was supplied, matching the reference application's saved-profile
//! precedence and platform-specific save-data candidates.

use std::{
    env, fs,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};

const PROFILE_FILE_NAME: &str = "profile.bin";
const CONFIG_DIRECTORY: &str = "bl2-profile-editor";
const CONFIG_FILE_NAME: &str = "bl2.config";
const PROFILE_PATH_KEY: &str = "profile.path";

/// Operating-system family used for save-data discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        match env::consts::OS {
            "macos" => Self::MacOs,
            "windows" => Self::Windows,
            _ => Self::Linux,
        }
    }
}

/// Finds profiles using the current platform and environment.
#[derive(Debug, Clone)]
pub struct ProfileDetector {
    platform: Platform,
    home: Option<PathBuf>,
    user_profile: Option<PathBuf>,
    one_drive: Option<PathBuf>,
    app_data: Option<PathBuf>,
    xdg_config_home: Option<PathBuf>,
}

impl ProfileDetector {
    /// Build a detector from the process environment.
    pub fn current() -> Self {
        let platform = Platform::current();
        let home = match platform {
            Platform::Windows => env_path("USERPROFILE").or_else(|| env_path("HOME")),
            _ => env_path("HOME").or_else(|| env_path("USERPROFILE")),
        };

        Self {
            platform,
            home,
            user_profile: env_path("USERPROFILE"),
            one_drive: env_path("OneDrive"),
            app_data: env_path("APPDATA"),
            xdg_config_home: env_path("XDG_CONFIG_HOME"),
        }
    }

    /// Build a detector with an explicit platform and home directory.
    ///
    /// This is useful for embedding and for deterministic platform tests.
    pub fn new(platform: Platform, home: impl Into<PathBuf>) -> Self {
        Self {
            platform,
            home: Some(home.into()),
            user_profile: None,
            one_drive: None,
            app_data: None,
            xdg_config_home: None,
        }
    }

    /// Return all candidate `SaveData` directories for this platform.
    pub fn save_data_bases(&self) -> Vec<PathBuf> {
        match self.platform {
            Platform::MacOs => {
                let Some(home) = self.home.as_deref() else {
                    return Vec::new();
                };
                let base = home.join("Library").join("Application Support");
                vec![willow_save_data_base(&base)]
            }
            Platform::Windows => {
                let mut bases = Vec::new();
                if let Some(base) =
                    non_empty_path(self.user_profile.as_deref()).or(self.home.as_deref())
                {
                    bases.push(documents_save_data_base(base));
                }
                if let Some(one_drive) = non_empty_path(self.one_drive.as_deref()) {
                    bases.push(documents_save_data_base(one_drive));
                }
                bases
            }
            Platform::Linux => {
                let Some(home) = self.home.as_deref() else {
                    return Vec::new();
                };
                let steam_roots = [
                    home.join(".local").join("share").join("Steam"),
                    home.join(".var")
                        .join("app")
                        .join("com.valvesoftware.Steam")
                        .join(".local")
                        .join("share")
                        .join("Steam"),
                    home.join("snap")
                        .join("steam")
                        .join("common")
                        .join(".local")
                        .join("share")
                        .join("Steam"),
                ];
                steam_roots
                    .into_iter()
                    .map(|root| proton_save_data_base(&root))
                    .collect()
            }
        }
    }

    /// Return the file used to persist the selected profile path.
    pub fn config_file(&self) -> Option<PathBuf> {
        let directory = match self.platform {
            Platform::MacOs => self
                .home
                .as_deref()?
                .join("Library")
                .join("Application Support")
                .join(CONFIG_DIRECTORY),
            Platform::Windows => non_empty_path(self.app_data.as_deref())
                .or(self.home.as_deref())?
                .join(CONFIG_DIRECTORY),
            Platform::Linux => {
                let base = match non_empty_path(self.xdg_config_home.as_deref()) {
                    Some(base) => base.to_path_buf(),
                    None => self.home.as_deref()?.join(".config"),
                };
                base.join(CONFIG_DIRECTORY)
            }
        };
        Some(directory.join(CONFIG_FILE_NAME))
    }

    /// Find profile files in immediate child directories of every candidate
    /// `SaveData` directory. Missing or unreadable directories are ignored.
    pub fn find_all_profiles(&self) -> Vec<PathBuf> {
        let mut profiles = Vec::new();
        for base in self.save_data_bases() {
            profiles.extend(find_profiles_in(&base, self.platform));
        }
        profiles
    }

    /// Return the saved profile path when it still exists.
    pub fn saved_profile_path(&self) -> Option<PathBuf> {
        let config = self.config_file()?;
        let bytes = fs::read(config).ok()?;
        // java.util.Properties.load(InputStream) uses ISO-8859-1.
        let contents = bytes
            .iter()
            .map(|byte| char::from(*byte))
            .collect::<String>();
        let value = property_value(&contents, PROFILE_PATH_KEY)?;
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        let path = PathBuf::from(value);
        path.exists().then_some(path)
    }

    /// Persist an absolute profile path in the reference-compatible
    /// `profile.path` properties format.
    pub fn save_profile_path(&self, path: &Path) -> Result<()> {
        let config = self.config_file().context(
            "Cannot determine the profile configuration path; set HOME, APPDATA, or XDG_CONFIG_HOME",
        )?;
        let parent = config
            .parent()
            .context("Profile configuration path has no parent")?;
        fs::create_dir_all(parent).with_context(|| {
            format!(
                "Cannot create profile configuration directory: {}",
                parent.display()
            )
        })?;

        let absolute = absolute_path(path)?;
        let value = absolute
            .to_str()
            .context("Profile path is not valid UTF-8")?;
        let contents = format!("{PROFILE_PATH_KEY}={}\n", escape_property(value));
        fs::write(&config, contents)
            .with_context(|| format!("Cannot write profile configuration: {}", config.display()))?;
        Ok(())
    }

    /// Detect a profile using saved configuration first, then platform paths.
    /// If multiple profiles are found, prompt for a selection.
    pub fn detect_profile_path(&self) -> Result<Option<PathBuf>> {
        let stdin = io::stdin();
        let stdout = io::stdout();
        self.detect_profile_path_with_io(stdin.lock(), stdout)
    }

    /// Detect a profile or return an error listing the searched locations.
    pub fn detect_profile_path_or_error(&self) -> Result<PathBuf> {
        let searched_paths = self.save_data_bases();
        match self.detect_profile_path()? {
            Some(path) => Ok(path),
            None => Err(profile_not_found_error(&searched_paths)),
        }
    }

    /// I/O-injectable form of [`Self::detect_profile_path`].
    pub fn detect_profile_path_with_io<R: BufRead, W: Write>(
        &self,
        mut input: R,
        mut output: W,
    ) -> Result<Option<PathBuf>> {
        if let Some(path) = self.saved_profile_path() {
            return Ok(Some(path));
        }

        let profiles = self.find_all_profiles();
        let selected = match profiles.len() {
            0 => return Ok(None),
            1 => profiles[0].clone(),
            _ => prompt_selection(&profiles, &mut input, &mut output)?,
        };

        // The reference application treats failure to persist the selection
        // as non-fatal; detection can still proceed for this run.
        let _ = self.save_profile_path(&selected);
        Ok(Some(selected))
    }
}

/// Detect a profile using the process environment.
pub fn detect_profile_path() -> Result<Option<PathBuf>> {
    ProfileDetector::current().detect_profile_path()
}

/// Detect a profile using the process environment or return a detailed error.
pub fn detect_profile_path_or_error() -> Result<PathBuf> {
    ProfileDetector::current().detect_profile_path_or_error()
}

fn profile_not_found_error(searched_paths: &[PathBuf]) -> anyhow::Error {
    let mut message = String::from("Could not auto-detect profile.bin.");
    if searched_paths.is_empty() {
        message.push_str(" No search locations are available.");
    } else {
        message.push_str(" Searched the following locations:");
        for path in searched_paths {
            message.push_str(&format!("\n  {}", path.display()));
        }
    }
    message.push_str("\nProvide a custom profile file location with -f <file> or --file <file>.");
    anyhow::anyhow!(message)
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn non_empty_path(path: Option<&Path>) -> Option<&Path> {
    path.filter(|path| !path.as_os_str().is_empty())
}

fn willow_save_data_base(base: &Path) -> PathBuf {
    base.join("Borderlands 2")
        .join("WillowGame")
        .join("SaveData")
}

fn documents_save_data_base(base: &Path) -> PathBuf {
    willow_save_data_base(&base.join("Documents").join("My Games"))
}

fn proton_save_data_base(steam_root: &Path) -> PathBuf {
    let proton_documents = steam_root
        .join("steamapps")
        .join("compatdata")
        .join("49520")
        .join("pfx")
        .join("drive_c")
        .join("users")
        .join("steamuser")
        .join("Documents")
        .join("My Games");
    willow_save_data_base(&proton_documents)
}

fn find_profiles_in(base: &Path, platform: Platform) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(base) else {
        return Vec::new();
    };
    let mut profiles = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let directory = entry.path();
            if !directory.is_dir() {
                return None;
            }
            let profile = directory.join(PROFILE_FILE_NAME);
            profile.exists().then_some(profile)
        })
        .collect::<Vec<_>>();
    profiles.sort_by(|left, right| compare_profile_paths(left, right, platform));
    profiles
}

fn compare_profile_paths(left: &Path, right: &Path, platform: Platform) -> std::cmp::Ordering {
    if platform == Platform::Windows {
        left.to_string_lossy()
            .to_lowercase()
            .cmp(&right.to_string_lossy().to_lowercase())
            .then_with(|| left.cmp(right))
    } else {
        left.cmp(right)
    }
}

fn prompt_selection<R: BufRead, W: Write>(
    profiles: &[PathBuf],
    input: &mut R,
    output: &mut W,
) -> Result<PathBuf> {
    writeln!(output, "Multiple Borderlands 2 profiles found. Select one:")?;
    for (index, profile) in profiles.iter().enumerate() {
        let label = profile
            .parent()
            .and_then(|parent| parent.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| profile.display().to_string());
        writeln!(
            output,
            "  [{}] {} ({})",
            index + 1,
            label,
            profile.display()
        )?;
    }

    loop {
        write!(output, "Enter choice [1-{}]: ", profiles.len())?;
        output.flush()?;
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            bail!("No profile selection provided");
        }
        if let Ok(choice) = line.trim().parse::<usize>()
            && choice > 0
            && choice <= profiles.len()
        {
            return Ok(profiles[choice - 1].clone());
        }
        writeln!(output, "Invalid selection, please try again.")?;
    }
}

fn absolute_path(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(env::current_dir()?.join(path))
    }
}

fn property_value(contents: &str, key: &str) -> Option<String> {
    let mut result = None;
    for line in logical_property_lines(contents) {
        let line = line.trim_start_matches([' ', '\t', '\u{000c}']);
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }

        let (candidate, value) = split_property(line);
        if unescape_property(candidate.trim())? == key {
            // Properties.load keeps the last value for duplicate keys.
            result = Some(unescape_property(value)?);
        }
    }
    result
}

fn logical_property_lines(contents: &str) -> Vec<String> {
    let normalized = contents.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut continuing = false;

    for physical_line in normalized.split('\n') {
        let part = if continuing {
            physical_line.trim_start_matches([' ', '\t', '\u{000c}'])
        } else {
            physical_line
        };
        current.push_str(part);

        if has_odd_trailing_backslashes(part) {
            current.pop();
            continuing = true;
        } else {
            lines.push(std::mem::take(&mut current));
            continuing = false;
        }
    }
    if continuing || !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn has_odd_trailing_backslashes(value: &str) -> bool {
    value
        .chars()
        .rev()
        .take_while(|character| *character == '\\')
        .count()
        % 2
        == 1
}

fn split_property(line: &str) -> (&str, &str) {
    let mut escaped = false;
    for (index, character) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if character != '=' && character != ':' && !character.is_whitespace() {
            continue;
        }

        let mut value_start = skip_property_whitespace(line, index + character.len_utf8());
        if character.is_whitespace()
            && let Some(next) = line[value_start..].chars().next()
            && (next == '=' || next == ':')
        {
            value_start = skip_property_whitespace(line, value_start + next.len_utf8());
        }
        return (&line[..index], &line[value_start..]);
    }
    (line, "")
}

fn skip_property_whitespace(value: &str, mut index: usize) -> usize {
    while let Some(character) = value[index..].chars().next() {
        if !matches!(character, ' ' | '\t' | '\u{000c}') {
            break;
        }
        index += character.len_utf8();
    }
    index
}

fn escape_property(value: &str) -> String {
    let mut escaped = String::new();
    for (index, character) in value.chars().enumerate() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '\t' => escaped.push_str("\\t"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\u{000c}' => escaped.push_str("\\f"),
            ' ' if index == 0 => escaped.push_str("\\ "),
            character if character as u32 > 0x7e => {
                let code = character as u32;
                if code <= 0xffff {
                    escaped.push_str(&format!("\\u{code:04X}"));
                } else {
                    let code = code - 0x1_0000;
                    let high = 0xd800 + (code >> 10);
                    let low = 0xdc00 + (code & 0x3ff);
                    escaped.push_str(&format!("\\u{high:04X}\\u{low:04X}"));
                }
            }
            _ => escaped.push(character),
        }
    }
    escaped
}

fn unescape_property(value: &str) -> Option<String> {
    let characters = value.chars().collect::<Vec<_>>();
    let mut unescaped = String::new();
    let mut index = 0;

    while index < characters.len() {
        if characters[index] != '\\' {
            unescaped.push(characters[index]);
            index += 1;
            continue;
        }

        index += 1;
        let Some(&escape) = characters.get(index) else {
            unescaped.push('\\');
            break;
        };
        match escape {
            't' => {
                unescaped.push('\t');
                index += 1;
            }
            'n' => {
                unescaped.push('\n');
                index += 1;
            }
            'r' => {
                unescaped.push('\r');
                index += 1;
            }
            'f' => {
                unescaped.push('\u{000c}');
                index += 1;
            }
            'u' => {
                let first = unicode_code_unit(&characters, index)?;
                index += 5;
                if (0xd800..=0xdbff).contains(&first) {
                    if characters.get(index) == Some(&'\\')
                        && characters.get(index + 1) == Some(&'u')
                    {
                        let second = unicode_code_unit(&characters, index + 1)?;
                        if (0xdc00..=0xdfff).contains(&second) {
                            let combined = 0x1_0000
                                + (((first as u32 - 0xd800) << 10) | (second as u32 - 0xdc00));
                            unescaped.push(char::from_u32(combined)?);
                            index += 6;
                            continue;
                        }
                    }
                    return None;
                }
                if (0xdc00..=0xdfff).contains(&first) {
                    return None;
                }
                unescaped.push(char::from_u32(first as u32)?);
            }
            other => {
                unescaped.push(other);
                index += 1;
            }
        }
    }
    Some(unescaped)
}

fn unicode_code_unit(characters: &[char], u_index: usize) -> Option<u16> {
    let digits = characters.get(u_index + 1..u_index + 5)?;
    let mut value = 0u32;
    for digit in digits {
        value = value * 16 + digit.to_digit(16)?;
    }
    Some(value as u16)
}

#[cfg(test)]
mod tests {
    use super::{
        Platform, ProfileDetector, escape_property, find_profiles_in, property_value,
        unescape_property,
    };
    use std::{
        fs,
        io::Cursor,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "bl2-ba-editor-discovery-{}-{nonce}-{counter}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn write_profile(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"profile").unwrap();
    }

    #[test]
    fn platform_bases_match_reference_locations() {
        let home = PathBuf::from("home");
        let mac = ProfileDetector::new(Platform::MacOs, &home);
        assert_eq!(
            mac.save_data_bases(),
            vec![
                home.join("Library")
                    .join("Application Support")
                    .join("Borderlands 2")
                    .join("WillowGame")
                    .join("SaveData")
            ]
        );

        let mut windows = ProfileDetector::new(Platform::Windows, &home);
        windows.user_profile = Some(PathBuf::from("profile-home"));
        windows.one_drive = Some(PathBuf::from("one-drive"));
        let expected_windows = ["profile-home", "one-drive"]
            .into_iter()
            .map(|base| {
                PathBuf::from(base)
                    .join("Documents")
                    .join("My Games")
                    .join("Borderlands 2")
                    .join("WillowGame")
                    .join("SaveData")
            })
            .collect::<Vec<_>>();
        assert_eq!(windows.save_data_bases(), expected_windows);

        let linux = ProfileDetector::new(Platform::Linux, &home);
        let steam_roots = [
            home.join(".local").join("share").join("Steam"),
            home.join(".var")
                .join("app")
                .join("com.valvesoftware.Steam")
                .join(".local")
                .join("share")
                .join("Steam"),
            home.join("snap")
                .join("steam")
                .join("common")
                .join(".local")
                .join("share")
                .join("Steam"),
        ];
        let expected_linux = steam_roots
            .into_iter()
            .map(|root| {
                root.join("steamapps")
                    .join("compatdata")
                    .join("49520")
                    .join("pfx")
                    .join("drive_c")
                    .join("users")
                    .join("steamuser")
                    .join("Documents")
                    .join("My Games")
                    .join("Borderlands 2")
                    .join("WillowGame")
                    .join("SaveData")
            })
            .collect::<Vec<_>>();
        assert_eq!(linux.save_data_bases(), expected_linux);
    }

    #[test]
    fn config_paths_follow_platform_conventions() {
        let home = PathBuf::from("home");
        let mut linux = ProfileDetector::new(Platform::Linux, &home);
        assert_eq!(
            linux.config_file(),
            Some(
                home.join(".config")
                    .join("bl2-profile-editor")
                    .join("bl2.config")
            )
        );
        linux.xdg_config_home = Some(PathBuf::from("xdg"));
        assert_eq!(
            linux.config_file(),
            Some(
                PathBuf::from("xdg")
                    .join("bl2-profile-editor")
                    .join("bl2.config")
            )
        );

        let mut windows = ProfileDetector::new(Platform::Windows, &home);
        windows.app_data = Some(PathBuf::from("appdata"));
        assert_eq!(
            windows.config_file(),
            Some(
                PathBuf::from("appdata")
                    .join("bl2-profile-editor")
                    .join("bl2.config")
            )
        );

        let mac = ProfileDetector::new(Platform::MacOs, &home);
        assert_eq!(
            mac.config_file(),
            Some(
                home.join("Library")
                    .join("Application Support")
                    .join("bl2-profile-editor")
                    .join("bl2.config")
            )
        );

        let mut without_home = ProfileDetector::new(Platform::Linux, "unused");
        without_home.home = None;
        assert_eq!(without_home.config_file(), None);
        without_home.xdg_config_home = Some(PathBuf::from("xdg"));
        assert_eq!(
            without_home.config_file(),
            Some(
                PathBuf::from("xdg")
                    .join("bl2-profile-editor")
                    .join("bl2.config")
            )
        );
    }

    #[test]
    fn scanning_only_accepts_immediate_profile_children() {
        let root = temp_dir();
        let base = root.join("SaveData");
        let first = base.join("100").join("profile.bin");
        let second = base.join("200").join("profile.bin");
        write_profile(&second);
        write_profile(&first);
        write_profile(&base.join("profile.bin"));
        write_profile(&base.join("300").join("nested").join("profile.bin"));
        fs::write(base.join("not-a-directory"), b"ignored").unwrap();

        assert_eq!(
            find_profiles_in(&base, Platform::Linux),
            vec![first, second]
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn single_profile_is_selected_and_saved_with_priority() {
        let root = temp_dir();
        let home = root.join("home");
        let detector = ProfileDetector::new(Platform::Linux, &home);
        let bases = detector.save_data_bases();
        let profile = bases[0].join("123").join("profile.bin");
        write_profile(&profile);

        let selected = detector
            .detect_profile_path_with_io(Cursor::new(Vec::<u8>::new()), Vec::new())
            .unwrap();
        assert_eq!(selected.as_deref(), Some(profile.as_path()));
        assert_eq!(
            detector.saved_profile_path().as_deref(),
            Some(profile.as_path())
        );

        // A second discovered profile must not override the saved selection.
        write_profile(&bases[0].join("456").join("profile.bin"));
        let selected = detector
            .detect_profile_path_with_io(Cursor::new(Vec::<u8>::new()), Vec::new())
            .unwrap();
        assert_eq!(selected.as_deref(), Some(profile.as_path()));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn multiple_profiles_prompt_and_persist_the_choice() {
        let root = temp_dir();
        let home = root.join("home");
        let detector = ProfileDetector::new(Platform::Linux, &home);
        let bases = detector.save_data_bases();
        let first = bases[0].join("100").join("profile.bin");
        let second = bases[0].join("200").join("profile.bin");
        write_profile(&first);
        write_profile(&second);

        let mut output = Vec::new();
        let selected = detector
            .detect_profile_path_with_io(Cursor::new(b"invalid\n2\n".to_vec()), &mut output)
            .unwrap();
        assert_eq!(selected.as_deref(), Some(second.as_path()));
        assert_eq!(
            detector.saved_profile_path().as_deref(),
            Some(second.as_path())
        );
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("Multiple Borderlands 2 profiles found"));
        assert!(output.contains("Invalid selection"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_profile_error_lists_search_paths_and_custom_hint() {
        let root = temp_dir();
        let detector = ProfileDetector::new(Platform::Linux, root.join("home"));
        let error = detector.detect_profile_path_or_error().unwrap_err();
        let message = format!("{error:#}");

        for path in detector.save_data_bases() {
            assert!(
                message.contains(&path.display().to_string()),
                "missing searched path {} in: {message}",
                path.display()
            );
        }
        assert!(message.contains("custom profile file location"));
        assert!(message.contains("-f <file>"));
        assert!(message.contains("--file <file>"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn no_profiles_returns_none_without_creating_config() {
        let root = temp_dir();
        let detector = ProfileDetector::new(Platform::Linux, root.join("home"));
        let selected = detector
            .detect_profile_path_with_io(Cursor::new(Vec::<u8>::new()), Vec::new())
            .unwrap();
        assert_eq!(selected, None);
        assert!(!detector.config_file().unwrap().exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn properties_roundtrip_escaped_paths() {
        let value = r"C:\Users\Test User\profile.bin";
        assert_eq!(
            unescape_property(&escape_property(value)).as_deref(),
            Some(value)
        );
        let contents = format!("profile.path = {}\n", escape_property(value));
        assert_eq!(
            property_value(&contents, "profile.path"),
            Some(value.to_string())
        );
    }

    #[test]
    fn properties_handle_duplicates_unicode_and_continuations() {
        let duplicates = "profile.path=/tmp/first.bin\nprofile.path=/tmp/second.bin\n";
        assert_eq!(
            property_value(duplicates, "profile.path").as_deref(),
            Some("/tmp/second.bin")
        );

        let unicode = "profile.path=/tmp/\\u00E9.bin\n";
        assert_eq!(
            property_value(unicode, "profile.path").as_deref(),
            Some("/tmp/é.bin")
        );

        let continued = format!("profile.path=/tmp/foo{}\n   bar.bin\n", "\\");
        assert_eq!(
            property_value(&continued, "profile.path").as_deref(),
            Some("/tmp/foobar.bin")
        );

        let emoji = format!("profile.path={}\n", escape_property("/tmp/😀.bin"));
        assert_eq!(
            property_value(&emoji, "profile.path").as_deref(),
            Some("/tmp/😀.bin")
        );
    }

    #[test]
    fn saved_config_is_trimmed_and_does_not_require_home() {
        let root = temp_dir();
        let profile = root.join("profile.bin");
        write_profile(&profile);
        let mut detector = ProfileDetector::new(Platform::Linux, "unused");
        detector.home = None;
        detector.xdg_config_home = Some(root.join("config"));
        let config = detector.config_file().unwrap();
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(&config, format!("profile.path={}   \n", profile.display())).unwrap();

        let selected = detector
            .detect_profile_path_with_io(Cursor::new(Vec::<u8>::new()), Vec::new())
            .unwrap();
        assert_eq!(selected.as_deref(), Some(profile.as_path()));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn saved_config_reads_latin1_paths() {
        let root = temp_dir();
        let profile = root.join("é.bin");
        write_profile(&profile);
        let detector = ProfileDetector::new(Platform::Linux, root.join("home"));
        let config = detector.config_file().unwrap();
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        let prefix = root.to_string_lossy().replace('\\', "\\\\");
        let mut contents = format!("profile.path={prefix}/").into_bytes();
        contents.push(0xe9);
        contents.extend_from_slice(b".bin\n");
        fs::write(&config, contents).unwrap();

        assert_eq!(
            detector.saved_profile_path().as_deref(),
            Some(profile.as_path())
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn windows_profile_order_is_case_insensitive() {
        let root = temp_dir();
        let base = root.join("SaveData");
        let alpha = base.join("alpha").join("profile.bin");
        let alpha2 = base.join("ALPHA2").join("profile.bin");
        let beta = base.join("Beta").join("profile.bin");
        write_profile(&beta);
        write_profile(&alpha2);
        write_profile(&alpha);

        assert_eq!(
            find_profiles_in(&base, Platform::Windows),
            vec![alpha, alpha2, beta]
        );
        fs::remove_dir_all(root).unwrap();
    }
}
