use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use bl2_ba_editor::app::backup;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "bl2-ba-editor-backup-test-{}-{nonce}-{counter}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn lists_all_timestamped_backups_newest_first() {
    let dir = temp_dir();
    let profile = dir.join("profile.bin");
    fs::write(&profile, b"current").unwrap();
    assert!(backup::list_backups(&profile).unwrap().is_empty());

    for timestamp in [50, 100, 200] {
        fs::write(dir.join(format!("profile.bin.{timestamp}")), b"backup").unwrap();
    }
    fs::write(dir.join("profile.bin.not-a-timestamp"), b"ignored").unwrap();
    fs::write(dir.join("other.300"), b"ignored").unwrap();
    fs::create_dir(dir.join("profile.bin.400")).unwrap();

    assert_eq!(
        backup::list_backups(&profile).unwrap(),
        vec![
            dir.join("profile.bin.200"),
            dir.join("profile.bin.100"),
            dir.join("profile.bin.50"),
        ]
    );
    assert_eq!(
        backup::newest_backup(&profile).unwrap(),
        dir.join("profile.bin.200")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn backup_paths_do_not_overwrite_existing_files() {
    let dir = temp_dir();
    let profile = dir.join("profile.bin");
    fs::write(&profile, b"current").unwrap();
    let first = backup::backup_path(&profile).unwrap();
    fs::write(&first, b"first").unwrap();

    let second = backup::backup_path(&profile).unwrap();
    assert_ne!(first, second);
    assert!(!second.exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn restores_the_selected_backup_and_newest_backup_exactly() {
    let dir = temp_dir();
    let profile = dir.join("profile.bin");
    let older = dir.join("profile.bin.100");
    let newer = dir.join("profile.bin.200");
    fs::write(&profile, b"current").unwrap();
    fs::write(&older, b"older profile").unwrap();
    fs::write(&newer, b"newer profile").unwrap();

    let restored = backup::restore_backup(&profile, &older).unwrap();
    assert_eq!(restored, older);
    assert_eq!(fs::read(&profile).unwrap(), b"older profile");
    let automatic = backup::list_backups(&profile)
        .unwrap()
        .into_iter()
        .find(|path| path != &older && path != &newer)
        .unwrap();
    assert_eq!(fs::read(&automatic).unwrap(), b"current");

    // Use a separate profile so the automatic backup from the selected restore
    // does not become the newest backup for this assertion.
    let newest_profile = dir.join("newest.bin");
    let newest_older = dir.join("newest.bin.100");
    let newest_newer = dir.join("newest.bin.200");
    fs::write(&newest_profile, b"current").unwrap();
    fs::write(&newest_older, b"older profile").unwrap();
    fs::write(&newest_newer, b"newer profile").unwrap();

    let restored = backup::restore_newest(&newest_profile).unwrap();
    assert_eq!(restored, newest_newer);
    assert_eq!(fs::read(&newest_profile).unwrap(), b"newer profile");
    let automatic = backup::list_backups(&newest_profile)
        .unwrap()
        .into_iter()
        .find(|path| path != &newest_older && path != &newest_newer)
        .unwrap();
    assert_eq!(fs::read(&automatic).unwrap(), b"current");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn backup_display_name_prepends_utc_date() {
    assert_eq!(
        backup::backup_display_name(Path::new("profile.bin.0")),
        "[1970-01-01 00:00]  profile.bin.0"
    );
    assert_eq!(
        backup::backup_display_name(Path::new("profile.bin.1704067200000")),
        "[2024-01-01 00:00]  profile.bin.1704067200000"
    );
    assert_eq!(
        backup::backup_display_name(Path::new("profile.bin.1699999980000")),
        "[2023-11-14 22:13]  profile.bin.1699999980000"
    );
    assert_eq!(
        backup::backup_display_name(Path::new("profile.bin.1709210040000")),
        "[2024-02-29 12:34]  profile.bin.1709210040000"
    );
    assert_eq!(
        backup::backup_display_name(Path::new("profile.bin.not-a-timestamp")),
        "profile.bin.not-a-timestamp"
    );
}

#[test]
fn deletes_only_a_listed_backup() {
    let dir = temp_dir();
    let profile = dir.join("profile.bin");
    let older = dir.join("profile.bin.100");
    let newer = dir.join("profile.bin.200");
    fs::write(&profile, b"current").unwrap();
    fs::write(&older, b"older profile").unwrap();
    fs::write(&newer, b"newer profile").unwrap();

    let deleted = backup::delete_backup(&profile, &older).unwrap();
    assert_eq!(deleted, older);
    assert!(!older.exists());
    assert!(newer.exists());
    assert_eq!(fs::read(&profile).unwrap(), b"current");
    assert_eq!(backup::list_backups(&profile).unwrap(), vec![newer.clone()]);

    assert!(backup::delete_backup(&profile, &profile).is_err());
    assert!(profile.exists());
    fs::remove_dir_all(dir).unwrap();
}
