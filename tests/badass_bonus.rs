use std::io::Cursor;

use bl2_ba_editor::profile::{
    container::decompress_profile,
    converter::ProfileDataConverter,
    data::{MAX_BADASS_TOKENS, ProfileData},
    entry::{EntryValue, ProfileEntry},
    reader::read_entries,
    stats::{ProfileStats, badass_bonus, decode, encode},
};

fn fixture_entries() -> Vec<ProfileEntry> {
    let uncompressed = decompress_profile(include_bytes!("fixtures/profile1.bin")).unwrap();
    let mut input = Cursor::new(uncompressed);
    read_entries(&mut input).unwrap()
}

fn fixture_data() -> ProfileData {
    ProfileDataConverter::new()
        .decode_entries(&fixture_entries())
        .unwrap()
}

#[test]
fn bonus_formula_rounds_to_one_decimal() {
    assert_eq!(badass_bonus(0), 0.0);
    assert_eq!(badass_bonus(1), 1.0);
    assert_eq!(badass_bonus(2), 1.7);
    assert_eq!(badass_bonus(10), 5.6);
    assert_eq!(badass_bonus(500), 105.7);
}

#[test]
fn decoded_stats_keep_exact_category_allocations() {
    let data = fixture_data();

    assert_eq!(
        data.stats().token_counts(),
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]
    );
    assert_eq!(data.badass_tokens(), 999_990);
}

#[test]
fn exact_token_allocations_survive_encoding() {
    let counts = [
        0,
        1,
        2,
        10,
        100,
        1_000,
        3_233,
        10_000,
        100_000,
        1_000_000,
        10_000_000,
        100_000_000,
        1_000_000_000,
        i32::MAX as u32,
    ];
    let stats = ProfileStats::from_token_counts(counts).unwrap();
    let decoded = decode(&encode(&stats).unwrap()).unwrap();

    assert_eq!(decoded.token_counts(), counts);
    assert_eq!(decoded, stats);
}

#[test]
fn adding_and_removing_tokens_spends_and_refunds_the_balance() {
    let mut data = fixture_data();

    data.add_bonus_tokens(0, 1).unwrap();
    assert_eq!(data.stats().token_count(0), Some(1));
    assert_eq!(data.stats().values()[0], badass_bonus(1));
    assert_eq!(data.badass_tokens(), 999_989);

    data.remove_bonus_tokens(0, 1).unwrap();
    assert_eq!(data.stats().token_count(0), Some(0));
    assert_eq!(data.stats().values()[0], badass_bonus(0));
    assert_eq!(data.badass_tokens(), 999_990);
}

#[test]
fn percentage_add_and_remove_use_the_formula_and_restore_tokens() {
    let mut data = fixture_data();
    let increase = badass_bonus(1) - badass_bonus(0);

    data.add_bonus(0, increase).unwrap();
    assert_eq!(data.stats().token_count(0), Some(1));
    assert_eq!(data.stats().values()[0], badass_bonus(1));
    assert_eq!(data.badass_tokens(), 999_989);

    data.remove_bonus(0, increase).unwrap();
    assert_eq!(data.stats().token_count(0), Some(0));
    assert_eq!(data.stats().values()[0], badass_bonus(0));
    assert_eq!(data.badass_tokens(), 999_990);
}

#[test]
fn invalid_operations_do_not_mutate_the_profile() {
    let mut data = fixture_data().with_badass_tokens(0);
    let before = data.clone();

    assert!(data.add_bonus_tokens(0, 1).is_err());
    assert_eq!(data, before);
    assert!(data.add_bonus(0, 0.7).is_err());
    assert_eq!(data, before);
    assert!(data.remove_bonus_tokens(0, 1).is_err());
    assert_eq!(data, before);
    assert!(data.remove_bonus(0, 2.0).is_err());
    assert_eq!(data, before);
}

#[test]
fn available_token_balance_is_capped_at_999999() {
    let mut data = fixture_data().with_badass_tokens(MAX_BADASS_TOKENS - 1);

    data.remove_bonus_tokens(1, 1).unwrap();
    assert_eq!(data.badass_tokens(), MAX_BADASS_TOKENS);

    let before = data.clone();
    assert!(data.remove_bonus_tokens(2, 1).is_err());
    assert_eq!(data, before);

    let mut at_maximum = fixture_data().with_badass_tokens(MAX_BADASS_TOKENS);
    let before = at_maximum.clone();
    assert!(at_maximum.remove_bonus(1, 0.5).is_err());
    assert_eq!(at_maximum, before);
}

#[test]
fn profile_codec_rejects_balances_above_999999() {
    let mut entries = fixture_entries();
    let token_entry = entries.iter_mut().find(|entry| entry.id == 138).unwrap();
    token_entry.set_value(EntryValue::Int32(MAX_BADASS_TOKENS + 1));
    assert!(
        ProfileDataConverter::new()
            .decode_entries(&entries)
            .is_err()
    );

    let data = fixture_data().with_badass_tokens(MAX_BADASS_TOKENS + 1);
    assert!(
        ProfileDataConverter::new()
            .encode_entries(&data, &fixture_entries())
            .is_err()
    );
}
