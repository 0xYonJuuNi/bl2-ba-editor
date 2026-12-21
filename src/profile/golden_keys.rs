use anyhow::{Result, ensure};

pub fn decode(data: &[u8]) -> Result<i32> {
    ensure!(
        data.len().is_multiple_of(3),
        "Golden Keys data length must be divisible by 3"
    );

    let mut total = 0i32;

    for record in data.as_chunks::<3>().0 {
        total += record[1] as i32 - record[2] as i32;
    }

    Ok(total)
}

pub fn encode(keys: i32) -> Result<Vec<u8>> {
    ensure!(keys >= 0, "Golden Keys cannot be negative");

    let count = if keys <= 255 {
        1usize
    } else {
        (keys as usize).div_ceil(255)
    };

    let mut result = vec![0u8; count * 3];

    for index in 0..count {
        result[index * 3] = index as u8;

        let value = if index == count - 1 {
            keys - ((count - 1) as i32 * 255)
        } else {
            255
        };

        result[index * 3 + 1] = value as u8;
    }

    Ok(result)
}
