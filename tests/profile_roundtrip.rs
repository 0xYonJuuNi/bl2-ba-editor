use std::io::Cursor;

use bl2_ba_editor::profile::{
    container::decompress_profile, converter::ProfileDataConverter, reader::read_entries,
    writer::write_entries,
};

#[test]
fn profile_fixture_can_be_parsed() {
    let fixture = include_bytes!("fixtures/profile1.bin.uncompressed");

    let mut input = Cursor::new(fixture.as_slice());
    let entries = read_entries(&mut input).unwrap();

    assert!(!entries.is_empty());
}

#[test]
fn profile_fixture_roundtrips() {
    let fixture = include_bytes!("fixtures/profile1.bin.uncompressed");

    let mut input = Cursor::new(fixture.as_slice());
    let entries = read_entries(&mut input).unwrap();

    let mut output = Vec::new();
    write_entries(&mut output, &entries).unwrap();

    let mut second_input = Cursor::new(output.as_slice());
    let second_entries = read_entries(&mut second_input).unwrap();

    assert_eq!(entries, second_entries);
}

#[test]
fn profile_fixture_is_byte_identical_after_roundtrip() {
    let fixture = include_bytes!("fixtures/profile1.bin.uncompressed");

    let mut input = Cursor::new(fixture.as_slice());
    let entries = read_entries(&mut input).unwrap();

    let mut output = Vec::new();
    write_entries(&mut output, &entries).unwrap();

    assert_eq!(
        output.as_slice(),
        fixture.as_slice(),
        "Rust serialization differs from original Java fixture"
    );
}

use bl2_ba_editor::profile::customizations::{CUSTOMIZATIONS_ENTRY_ID, ProfileCustomizations};
use bl2_ba_editor::profile::entry::EntryValue;

#[test]
fn profile_fixture_contains_customizations() {
    let fixture = include_bytes!("fixtures/profile1.bin.uncompressed");

    let mut input = Cursor::new(fixture.as_slice());
    let entries = read_entries(&mut input).unwrap();

    let entry = entries
        .iter()
        .find(|entry| entry.id == CUSTOMIZATIONS_ENTRY_ID)
        .expect("Customization entry missing from fixture");

    let EntryValue::Binary(data) = &entry.value else {
        panic!("Customization entry must be binary");
    };

    assert!(!data.is_empty());
}

#[test]
fn customization_data_roundtrips() {
    let fixture = include_bytes!("fixtures/profile1.bin.uncompressed");

    let mut input = Cursor::new(fixture.as_slice());
    let entries = read_entries(&mut input).unwrap();

    let entry = entries
        .iter()
        .find(|entry| entry.id == CUSTOMIZATIONS_ENTRY_ID)
        .expect("Customization entry missing");

    let EntryValue::Binary(original) = &entry.value else {
        panic!("Expected binary customization data");
    };

    let customizations = ProfileCustomizations::new(original.clone());

    assert_eq!(customizations.values(), original.as_slice());
}

#[test]
fn transfers_maximum_health_to_badass_tokens() {
    // MAXIMUM_HEALTH is the first of the 14 profile stats.
    const MAXIMUM_HEALTH_INDEX: usize = 0;

    let compressed = include_bytes!("fixtures/profile1.bin");
    let uncompressed = decompress_profile(compressed).unwrap();
    let mut input = Cursor::new(uncompressed.as_slice());
    let entries = read_entries(&mut input).unwrap();

    let converter = ProfileDataConverter::new();
    // The fixture starts with a zero allocation; give the first category a
    // 1.0% bonus so this test can transfer one percentage point.
    let data = converter
        .decode_entries(&entries)
        .unwrap()
        .with_stat(MAXIMUM_HEALTH_INDEX, 1.0)
        .unwrap();
    let maximum_health = data.stats().values()[MAXIMUM_HEALTH_INDEX];
    let badass_tokens = data.badass_tokens();

    assert_eq!(maximum_health, 1.0);
    assert_eq!(badass_tokens, 999_990);

    let updated = data
        .with_stat(MAXIMUM_HEALTH_INDEX, maximum_health - 1.0)
        .unwrap()
        .with_badass_tokens(badass_tokens + 1);
    let updated_entries = converter.encode_entries(&updated, &entries).unwrap();

    let mut output = Vec::new();
    write_entries(&mut output, &updated_entries).unwrap();

    let mut second_input = Cursor::new(output.as_slice());
    let second_entries = read_entries(&mut second_input).unwrap();
    let second_data = converter.decode_entries(&second_entries).unwrap();

    assert_eq!(second_data.stats().values()[MAXIMUM_HEALTH_INDEX], 0.0);
    assert_eq!(second_data.badass_tokens(), 999_991);
}
