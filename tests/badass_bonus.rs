use std::io::Cursor;

use bl2_profile_editor::profile::{
    container::decompress_profile,
    converter::ProfileDataConverter,
    data::ProfileData,
    reader::read_entries,
    stats::{ProfileStats, badass_bonus, decode, encode},
};

fn fixture_data() -> ProfileData {
    let uncompressed = decompress_profile(include_bytes!("fixtures/profile1.bin")).unwrap();
    let mut input = Cursor::new(uncompressed);
    let entries = read_entries(&mut input).unwrap();
    ProfileDataConverter::new()
        .decode_entries(&entries)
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
        [1, 2, 1, 2, 2, 0, 0, 1, 1, 0, 0, 0, 0, 2]
    );
    assert_eq!(data.badass_tokens(), 10);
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
    assert_eq!(data.stats().token_count(0), Some(2));
    assert_eq!(data.stats().values()[0], badass_bonus(2));
    assert_eq!(data.badass_tokens(), 9);

    data.remove_bonus_tokens(0, 1).unwrap();
    assert_eq!(data.stats().token_count(0), Some(1));
    assert_eq!(data.stats().values()[0], badass_bonus(1));
    assert_eq!(data.badass_tokens(), 10);
}

#[test]
fn percentage_add_and_remove_use_the_formula_and_restore_tokens() {
    let mut data = fixture_data();
    let increase = badass_bonus(2) - badass_bonus(1);

    data.add_bonus(0, increase).unwrap();
    assert_eq!(data.stats().token_count(0), Some(2));
    assert_eq!(data.stats().values()[0], badass_bonus(2));
    assert_eq!(data.badass_tokens(), 9);

    data.remove_bonus(0, increase).unwrap();
    assert_eq!(data.stats().token_count(0), Some(1));
    assert_eq!(data.stats().values()[0], badass_bonus(1));
    assert_eq!(data.badass_tokens(), 10);
}

#[test]
fn invalid_operations_do_not_mutate_the_profile() {
    let mut data = fixture_data().with_badass_tokens(0);
    let before = data.clone();

    assert!(data.add_bonus_tokens(0, 1).is_err());
    assert_eq!(data, before);
    assert!(data.add_bonus(0, 0.7).is_err());
    assert_eq!(data, before);
    assert!(data.remove_bonus_tokens(5, 1).is_err());
    assert_eq!(data, before);
    assert!(data.remove_bonus(0, 2.0).is_err());
    assert_eq!(data, before);
}
