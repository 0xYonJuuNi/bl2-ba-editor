use std::io::Cursor;

use bl2_profile_editor::profile::{reader::read_entries, writer::write_entries};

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

use bl2_profile_editor::profile::customizations::{CUSTOMIZATIONS_ENTRY_ID, ProfileCustomizations};
use bl2_profile_editor::profile::entry::EntryValue;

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
