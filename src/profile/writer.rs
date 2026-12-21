use std::io::{self, Write};

use super::entry::{EntryValue, ProfileEntry};

fn write_u32<W: Write>(w: &mut W, value: u32) -> io::Result<()> {
    w.write_all(&value.to_be_bytes())
}

fn java_ascii_bytes(value: &str) -> Vec<u8> {
    value
        .encode_utf16()
        .map(|c| if c <= 0x7f { c as u8 } else { b'?' })
        .collect()
}

pub fn write_entries<W: Write>(writer: &mut W, entries: &[ProfileEntry]) -> io::Result<()> {
    let count = u32::try_from(entries.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Too many entries"))?;

    write_u32(writer, count)?;

    for entry in entries {
        // Preserve the complete original record for every untouched entry,
        // including malformed/zero-marker records that have no decoded value.
        if !entry.modified
            && let Some(original) = &entry.original_record
        {
            writer.write_all(original)?;
            continue;
        }

        // A zero-marker record is opaque and must never be reconstructed.
        if entry.entry_type == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Cannot modify or reconstruct an opaque zero-marker record",
            ));
        }

        writer.write_all(&[entry.entry_type])?;
        write_u32(writer, entry.id as u32)?;
        writer.write_all(&[entry.value.data_type().as_byte()])?;

        match &entry.value {
            EntryValue::Int32(value) => {
                write_u32(writer, *value)?;
            }

            EntryValue::String(value) => {
                let bytes = java_ascii_bytes(value);
                write_u32(writer, value.encode_utf16().count() as u32)?;
                writer.write_all(&bytes)?;
            }

            EntryValue::Float(value) => {
                write_u32(writer, value.to_bits())?;
            }

            EntryValue::Binary(value) => {
                write_u32(writer, value.len() as u32)?;
                writer.write_all(value)?;
            }

            EntryValue::Int8(value) => {
                writer.write_all(&[*value])?;
            }
        }

        writer.write_all(&[0])?;
    }

    Ok(())
}
