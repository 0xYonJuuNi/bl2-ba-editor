use bo2_profile_editor::profile::container::{compress_profile, decompress_profile};

#[test]
fn decompresses_original_java_fixture() {
    let compressed = include_bytes!("fixtures/profile1.bin");

    let expected = include_bytes!("fixtures/profile1.bin.uncompressed");

    let actual = decompress_profile(compressed).unwrap();

    assert_eq!(actual.as_slice(), expected.as_slice());
}

#[test]
fn compressed_profile_roundtrips() {
    let original = include_bytes!("fixtures/profile1.bin.uncompressed");

    let compressed = compress_profile(original).unwrap();
    let decompressed = decompress_profile(&compressed).unwrap();

    assert_eq!(decompressed.as_slice(), original.as_slice());
}

#[test]
fn rejects_corrupted_checksum() {
    let original = include_bytes!("fixtures/profile1.bin.uncompressed");

    let mut compressed = compress_profile(original).unwrap();

    compressed[0] ^= 0xFF;

    assert!(decompress_profile(&compressed).is_err());
}

#[test]
fn rejects_truncated_header() {
    assert!(decompress_profile(&[0u8; 10]).is_err());
}
