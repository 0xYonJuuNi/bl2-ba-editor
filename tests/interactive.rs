use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use bl2_ba_editor::{
    app::{backup, interactive::InteractiveSession, profile},
    profile::{
        container::{compress_profile, decompress_profile},
        data::MAX_BADASS_TOKENS,
        stats::badass_bonus,
    },
};

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/profile1.bin")
}

fn temp_profile() -> (PathBuf, PathBuf) {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "bl2-ba-editor-interactive-test-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("profile.bin");
    fs::write(&path, include_bytes!("fixtures/profile1.bin")).unwrap();
    (dir, path)
}

#[test]
fn selection_navigates_and_wraps_in_both_directions() {
    let path = fixture_path();
    let loaded = profile::load_profile(&path).unwrap();
    let mut session = InteractiveSession::from_loaded(&path, &loaded);

    assert_eq!(session.selected(), 0);
    session.select_previous();
    assert_eq!(session.selected(), 13);
    session.select_next();
    assert_eq!(session.selected(), 0);

    for _ in 0..14 {
        session.select_next();
    }
    assert_eq!(session.selected(), 0);
}

#[test]
fn spending_and_refunding_change_the_selected_category_and_balance() {
    let path = fixture_path();
    let loaded = profile::load_profile(&path).unwrap();
    let mut session = InteractiveSession::from_loaded(&path, &loaded);

    session.spend_token().unwrap();
    assert_eq!(session.data().stats().token_count(0), Some(1));
    assert_eq!(session.data().stats().values()[0], badass_bonus(1));
    assert_eq!(session.data().badass_tokens(), 999_989);
    assert!(session.is_dirty());

    session.refund_token().unwrap();
    assert_eq!(session.data().stats().token_count(0), Some(0));
    assert_eq!(session.data().stats().values()[0], badass_bonus(0));
    assert_eq!(session.data().badass_tokens(), 999_990);
}

#[test]
fn spending_and_refunding_do_not_write_until_save() {
    let (dir, path) = temp_profile();
    let original = fs::read(&path).unwrap();
    let loaded = profile::load_profile(&path).unwrap();
    let mut session = InteractiveSession::from_loaded(&path, &loaded);

    session.spend_token().unwrap();
    assert_eq!(fs::read(&path).unwrap(), original);

    session.save().unwrap();
    assert!(!session.is_dirty());
    let first_save = fs::read(&path).unwrap();
    let backups = backup::list_backups(&path).unwrap();
    assert_eq!(backups.len(), 1);
    assert_eq!(fs::read(&backups[0]).unwrap(), original);
    let saved = profile::load_profile(&path).unwrap();
    assert_eq!(saved.data().stats().token_count(0), Some(1));
    assert_eq!(saved.data().badass_tokens(), 999_989);

    session.refund_token().unwrap();
    let still_saved = profile::load_profile(&path).unwrap();
    assert_eq!(still_saved.data().stats().token_count(0), Some(1));
    assert_eq!(still_saved.data().badass_tokens(), 999_989);

    session.save().unwrap();
    let restored = profile::load_profile(&path).unwrap();
    assert_eq!(restored.data().stats().token_count(0), Some(0));
    assert_eq!(restored.data().badass_tokens(), 999_990);
    let backups = backup::list_backups(&path).unwrap();
    assert_eq!(backups.len(), 2);
    assert_eq!(fs::read(&backups[0]).unwrap(), first_save);

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn interactive_backup_and_restore_preserve_bytes_and_reload_state() {
    let (dir, path) = temp_profile();
    let original = fs::read(&path).unwrap();
    let loaded = profile::load_profile(&path).unwrap();
    let mut session = InteractiveSession::from_loaded(&path, &loaded);

    // Backup copies the file, not unsaved in-memory edits, and does not save.
    session.spend_token().unwrap();
    let backup_path = session.backup().unwrap();
    assert!(session.is_dirty());
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(fs::read(&backup_path).unwrap(), original);

    session.save().unwrap();
    assert_eq!(session.data().stats().token_count(0), Some(1));
    assert_eq!(session.data().badass_tokens(), 999_989);
    let saved_bytes = fs::read(&path).unwrap();
    let backups_before_restore = backup::list_backups(&path).unwrap();
    assert_eq!(backups_before_restore.len(), 2);
    let newest = backups_before_restore[0].clone();

    // This edit is deliberately unsaved when Restore replaces the file.
    session.spend_token().unwrap();
    assert!(session.is_dirty());
    let restored_path = session.restore().unwrap();
    assert_eq!(restored_path, newest);
    assert_eq!(fs::read(&restored_path).unwrap(), original);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(!session.is_dirty());
    assert_eq!(session.data().stats().token_count(0), Some(0));
    assert_eq!(session.data().badass_tokens(), 999_990);

    let backups_after_restore = backup::list_backups(&path).unwrap();
    assert_eq!(backups_after_restore.len(), 3);
    let automatic = backups_after_restore
        .into_iter()
        .find(|path| !backups_before_restore.contains(path))
        .unwrap();
    assert_eq!(fs::read(&automatic).unwrap(), saved_bytes);

    let on_disk = profile::load_profile(&path).unwrap();
    assert_eq!(on_disk.data().stats().token_count(0), Some(0));
    assert_eq!(on_disk.data().badass_tokens(), 999_990);

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn restore_without_a_backup_leaves_the_session_untouched() {
    let (dir, path) = temp_profile();
    let original = fs::read(&path).unwrap();
    let loaded = profile::load_profile(&path).unwrap();
    let mut session = InteractiveSession::from_loaded(&path, &loaded);
    session.spend_token().unwrap();
    let before = session.data().clone();

    assert!(session.restore().is_err());
    assert_eq!(session.data(), &before);
    assert!(session.is_dirty());
    assert_eq!(fs::read(&path).unwrap(), original);

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn opening_profile_with_oversized_token_balance_fails_before_terminal_initialization() {
    let (dir, path) = temp_profile();
    let mut uncompressed = decompress_profile(&fs::read(&path).unwrap()).unwrap();
    uncompressed[602..606].copy_from_slice(&(MAX_BADASS_TOKENS + 1).to_be_bytes());
    fs::write(&path, compress_profile(&uncompressed).unwrap()).unwrap();

    let error = bl2_ba_editor::app::interactive::run(&path).unwrap_err();
    let message = format!("{error:#}");
    let expected = format!("Badass Tokens entry exceeds the maximum of {MAX_BADASS_TOKENS}");
    assert!(message.contains(&expected), "{message}");
    assert!(
        !message.contains("Interactive mode requires a terminal"),
        "{message}"
    );

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_spend_and_refund_do_not_change_the_session() {
    let path = fixture_path();
    let loaded = profile::load_profile(&path).unwrap();
    let mut session = InteractiveSession::from_loaded(&path, &loaded);

    // Spend into category 1 so category 0 remains empty for the refund check.
    session.select_next();
    while session.data().badass_tokens() > 0 {
        session.spend_token().unwrap();
    }
    assert_eq!(session.data().badass_tokens(), 0);
    let before = session.data().clone();
    assert!(session.spend_token().is_err());
    assert_eq!(session.data(), &before);

    session.select_previous();
    assert_eq!(session.selected(), 0);
    assert!(session.refund_token().is_err());
    assert_eq!(session.data(), &before);
}
