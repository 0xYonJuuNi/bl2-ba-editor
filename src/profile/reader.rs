use std::io::{self, Cursor, Read};

use super::entry::{EntryValue, ProfileEntry, ProfileEntryDataType};

const MAX_FIELD_SIZE: usize = 64 * 1024 * 1024;
const MAX_ENTRIES: u32 = 1_000_000;

fn read_u32<R: Read>(r: &mut R) -> io::Result<u32> {
    let mut bytes = [0u8; 4];
    r.read_exact(&mut bytes)?;
    Ok(u32::from_be_bytes(bytes))
}

pub fn read_entries<R: Read>(reader: &mut R) -> io::Result<Vec<ProfileEntry>> {
    let mut data = Vec::new();
    reader.read_to_end(&mut data)?;

    let mut cursor = Cursor::new(data.as_slice());
    let count = read_u32(&mut cursor)?;

    if count > MAX_ENTRIES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Too many profile entries",
        ));
    }

    let mut entries = Vec::new();

    for _ in 0..count {
        let record_start = cursor.position() as usize;
        let mut marker = [0u8; 1];
        cursor.read_exact(&mut marker)?;

        if marker[0] == 0 {
            // The Java reader counts this as a broken entry and consumes exactly
            // six additional bytes. Preserve the complete seven-byte record.
            let mut skipped = [0u8; 6];
            cursor.read_exact(&mut skipped)?;
            let record_end = cursor.position() as usize;
            entries.push(ProfileEntry {
                entry_type: 0,
                id: 0,
                offset: record_start as u64,
                length: 6,
                value: EntryValue::Binary(Vec::new()),
                original_record: Some(data[record_start..record_end].to_vec()),
                modified: false,
            });
            continue;
        }

        let entry_type = marker[0];
        let id = read_u32(&mut cursor)? as i32;

        let mut type_byte = [0u8; 1];
        cursor.read_exact(&mut type_byte)?;

        let data_type = ProfileEntryDataType::from_byte(type_byte[0]).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unknown data type {}", type_byte[0]),
            )
        })?;

        let offset = cursor.position();
        let (value, length) = match data_type {
            ProfileEntryDataType::Int32 => {
                let value = read_u32(&mut cursor)?;
                (EntryValue::Int32(value), (4))
            }

            ProfileEntryDataType::String => {
                let size = read_u32(&mut cursor)? as usize;
                if size > MAX_FIELD_SIZE {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "String too large",
                    ));
                }

                let mut bytes = vec![0; size];
                cursor.read_exact(&mut bytes)?;

                // Java uses US_ASCII, replacing non-ASCII bytes.
                let value = bytes
                    .iter()
                    .map(|&b| if b.is_ascii() { b } else { b'?' })
                    .collect::<Vec<_>>();

                let value = String::from_utf8(value).expect("ASCII conversion is valid UTF-8");

                (EntryValue::String(value), (size as u64))
            }

            ProfileEntryDataType::Float => {
                let bits = read_u32(&mut cursor)?;
                (EntryValue::Float(f32::from_bits(bits)), (4))
            }

            ProfileEntryDataType::Binary => {
                let size = read_u32(&mut cursor)? as usize;
                if size > MAX_FIELD_SIZE {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Binary field too large",
                    ));
                }

                let mut bytes = vec![0; size];
                cursor.read_exact(&mut bytes)?;

                (EntryValue::Binary(bytes), (size as u64))
            }

            ProfileEntryDataType::Int8 => {
                let mut byte = [0u8; 1];
                cursor.read_exact(&mut byte)?;
                (EntryValue::Int8(byte[0]), (1))
            }
        };

        let mut separator = [0u8; 1];
        cursor.read_exact(&mut separator)?;

        let record_end = cursor.position() as usize;
        entries.push(ProfileEntry {
            entry_type,
            id,
            offset,
            length,
            value,
            original_record: Some(data[record_start..record_end].to_vec()),
            modified: false,
        });
    }

    Ok(entries)
}
