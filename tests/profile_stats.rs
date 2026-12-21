use bo2_profile_editor::profile::stats::{ProfileStats, decode, encode};

const MAX_ENCODED: &str =
    "29BKWJB4DDJBEHMN9ES5JP6S5Q8TT4QW29BKWJB4DDJBEHMN9ES5JP6S5Q8TT4QW29BKWJB4DDJBEHMN9ES5JP6S57";

const MIXED_ENCODED: &str =
    "RPMC3DAVJJDMSEBAPH6ZD9S6T4M55V8KJPMC3DJTJJDMS4BAPH6NC9S6TWK55V8K1PMC3DARJJDM93BAPH6QF9S6T4";

fn mixed_stats() -> ProfileStats {
    ProfileStats::new([
        1.0, 2.3, 2.8, 3.8, 5.2, 6.0, 6.8, 8.0, 9.1, 10.2, 10.8, 11.8, 13.1, 14.1,
    ])
}

#[test]
fn encode_max_matches_java() {
    assert_eq!(encode(&ProfileStats::max()).unwrap(), MAX_ENCODED);
}

#[test]
fn decode_max_matches_java() {
    assert_eq!(decode(MAX_ENCODED).unwrap(), ProfileStats::max());
}

#[test]
fn encode_mixed_matches_java() {
    assert_eq!(encode(&mixed_stats()).unwrap(), MIXED_ENCODED);
}

#[test]
fn decode_mixed_matches_java() {
    assert_eq!(decode(MIXED_ENCODED).unwrap(), mixed_stats());
}

#[test]
fn rejects_invalid_characters() {
    assert!(decode("INVALID!").is_err());
}
