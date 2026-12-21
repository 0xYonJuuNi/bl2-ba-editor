use bl2_profile_editor::profile::golden_keys::{decode, encode};

#[test]
fn encode_small() {
    assert_eq!(encode(52).unwrap(), vec![0, 52, 0]);
}

#[test]
fn encode_large() {
    assert_eq!(
        encode(800).unwrap(),
        vec![0, 255, 0, 1, 255, 0, 2, 255, 0, 3, 35, 0,]
    );
}

#[test]
fn decode_small() {
    assert_eq!(decode(&[0, 52, 0]).unwrap(), 52);
}

#[test]
fn decode_large() {
    let encoded = [0, 255, 0, 1, 255, 0, 2, 255, 0, 3, 35, 0];

    assert_eq!(decode(&encoded).unwrap(), 800);
}

#[test]
fn rejects_incomplete_records() {
    assert!(decode(&[0, 52]).is_err());
}
