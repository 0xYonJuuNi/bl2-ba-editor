use bl2_profile_editor::profile::{
    converter::ProfileDataConverter,
    customizations::{DEFAULT_CUSTOMIZATION_LENGTH, ProfileCustomizations},
    entry::{EntryValue, ProfileEntry},
    stats::ProfileStats,
};

fn test_data() -> bl2_profile_editor::profile::data::ProfileData {
    ProfileData::new(
        52,
        ProfileStats::min(),
        1315,
        10,
        ProfileCustomizations::all_locked(),
    )
}

use bl2_profile_editor::profile::data::ProfileData;

#[test]
fn encode_and_decode_customizations() {
    let converter = ProfileDataConverter::new();
    let data = test_data();

    let entries = converter.encode_new_entries(&data).unwrap();
    let decoded = converter.decode_entries(&entries).unwrap();

    assert_eq!(decoded, data);
}

#[test]
fn unlock_all_customizations() {
    let data = test_data().with_unlocked_customizations();

    assert!(data.is_all_customizations_unlocked());
    assert_eq!(
        data.customizations().values().len(),
        DEFAULT_CUSTOMIZATION_LENGTH
    );
}

#[test]
fn existing_customization_data_is_preserved() {
    let converter = ProfileDataConverter::new();

    let mut entries = converter.encode_new_entries(&test_data()).unwrap();

    let original = vec![0, 1, 64, 4, 16, 21, 81, 1, 2, 1];

    let customization = entries.iter_mut().find(|entry| entry.id == 300).unwrap();

    customization.value = EntryValue::Binary(original.clone());

    let decoded = converter.decode_entries(&entries).unwrap();

    assert_eq!(decoded.customizations().values(), original.as_slice());
}

#[test]
fn encoding_preserves_unrelated_entries() {
    let converter = ProfileDataConverter::new();

    let mut entries = converter.encode_new_entries(&test_data()).unwrap();

    entries.push(ProfileEntry::new(9999, EntryValue::Binary(vec![1, 2, 3])));

    let encoded = converter.encode_entries(&test_data(), &entries).unwrap();

    assert!(
        encoded
            .iter()
            .any(|entry| { entry.id == 9999 && entry.value == EntryValue::Binary(vec![1, 2, 3]) })
    );
}
