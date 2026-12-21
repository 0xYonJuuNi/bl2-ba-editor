use anyhow::{Result, bail, ensure};

pub const STAT_COUNT: usize = 14;
pub const MAXIMUM_STAT_VALUE: f64 = 9_975_792.3;
const PROFILE_STEP_VALUE: f64 = 0.75;
const BASE_VALUE: i64 = 2_587_251_417;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileStats {
    values: [f64; STAT_COUNT],
}

impl ProfileStats {
    pub fn new(values: [f64; STAT_COUNT]) -> Self {
        Self { values }
    }

    pub fn values(&self) -> &[f64; STAT_COUNT] {
        &self.values
    }

    pub fn max() -> Self {
        Self {
            values: [MAXIMUM_STAT_VALUE; STAT_COUNT],
        }
    }

    pub fn min() -> Self {
        Self {
            values: [0.0; STAT_COUNT],
        }
    }
}

fn decode_long_signed(value: u32) -> i32 {
    (value.swap_bytes()) as i32
}

fn decode_long(value: u32) -> u32 {
    decode_long_signed(value) as u32
}

fn double_to_long(values: &[f64; STAT_COUNT]) -> Result<Vec<u32>> {
    values
        .iter()
        .map(|&value| {
            ensure!(
                value.is_finite() && value >= 0.0,
                "Stat values must be finite and non-negative"
            );

            let converted = (value.powf(4.0 / 3.0)).round();

            ensure!(
                converted <= u32::MAX as f64,
                "Stat value exceeds encoding range"
            );

            Ok(decode_long(converted as u32))
        })
        .collect()
}

fn long_to_double(values: &[u32]) -> Vec<f64> {
    values
        .iter()
        .map(|&value| {
            let real_value = decode_long(value) as f64;
            let unrounded = real_value.powf(PROFILE_STEP_VALUE);

            // Java BigDecimal.setScale(1, HALF_EVEN).
            let rounded = (unrounded * 10.0).round_ties_even() / 10.0;

            rounded.min(MAXIMUM_STAT_VALUE)
        })
        .collect()
}

pub fn encode(stats: &ProfileStats) -> Result<String> {
    let values = double_to_long(&stats.values)?;
    let mut output = String::new();

    let mut num1: i64 = 0;
    let mut num2: u32 = 0;

    for value in values {
        let signed_value = decode_long_signed(value);
        let num3 = (signed_value as i64) ^ BASE_VALUE;

        if num2 > 0 {
            let combined = (num1 as u32) | ((num3 as i32).wrapping_shl(num2) as u32);

            output.push(ALPHABET[(combined & 31) as usize] as char);
            num2 = 5 - num2;
        }

        while num2 < 28 {
            let digit = ((num3 >> num2) & 31) as usize;
            output.push(ALPHABET[digit] as char);
            num2 += 5;
        }

        num1 = num3 >> num2;
        num2 = 32 - num2;
    }

    if num2 > 0 {
        ensure!((0..32).contains(&num1), "Invalid final encoding digit");
        output.push(ALPHABET[num1 as usize] as char);
    }

    Ok(output)
}

pub fn decode(encoded: &str) -> Result<ProfileStats> {
    let mut values = Vec::new();

    let mut num1: u32 = BASE_VALUE as u32;
    let mut num2: u32 = 0;

    for character in encoded.chars() {
        let digit = ALPHABET
            .iter()
            .position(|&c| c as char == character)
            .ok_or_else(|| anyhow::anyhow!("Invalid stats encoding character: {character}"))?
            as u32;

        num1 ^= digit.wrapping_shl(num2);
        num2 += 5;

        if num2 > 31 {
            values.push(num1.swap_bytes());

            num2 &= 7;

            let shift = 5 - num2;
            num1 = BASE_VALUE as u32 ^ (digit >> shift);
        }
    }

    if values.len() != STAT_COUNT {
        bail!("Expected {} stats, decoded {}", STAT_COUNT, values.len());
    }

    let decoded = long_to_double(&values);

    let values: [f64; STAT_COUNT] = decoded
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid stat count"))?;

    Ok(ProfileStats::new(values))
}
