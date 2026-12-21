use std::io::Cursor;

use bl2_profile_editor::profile::{reader::read_entries, writer::write_entries};

#[test]
fn untouched_records_are_written_byte_for_byte() {
    // Count=2, followed by a normal Int32 entry and a seven-byte broken record.
    let original = vec![
        0, 0, 0, 2, 2, 0, 0, 0, 7, 1, 0, 0, 0, 42, 0, 0, 9, 8, 7, 6, 5, 4,
    ];

    let mut input = Cursor::new(original.clone());
    let entries = read_entries(&mut input).expect("read entries");
    assert_eq!(entries.len(), 2);

    let mut output = Vec::new();
    write_entries(&mut output, &entries).expect("write entries");
    assert_eq!(output, original);
}

#[test]
fn modifying_one_entry_preserves_other_original_records() {
    let first = vec![2, 0, 0, 0, 7, 1, 0, 0, 0, 42, 0];
    let second = vec![2, 0, 0, 0, 8, 6, 0, 0, 0, 3, 1, 2, 3, 0];
    let mut original = vec![0, 0, 0, 2];
    original.extend_from_slice(&first);
    original.extend_from_slice(&second);

    let mut input = Cursor::new(original);
    let mut entries = read_entries(&mut input).expect("read entries");
    entries[0].set_value(bl2_profile_editor::profile::entry::EntryValue::Int32(99));

    let mut output = Vec::new();
    write_entries(&mut output, &entries).expect("write entries");

    // The second record must remain byte-identical, including its header and separator.
    assert!(output.windows(second.len()).any(|window| window == second));
}
