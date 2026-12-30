use anyhow::{Result, bail, ensure};

pub const STAT_COUNT: usize = 14;
pub const MAXIMUM_STAT_VALUE: f64 = 9_975_792.3;
/// Largest token allocation that can be represented by the signed profile value.
pub const MAX_CATEGORY_TOKENS: u32 = i32::MAX as u32;
const PROFILE_STEP_VALUE: f64 = 0.75;
const BASE_VALUE: i64 = 2_587_251_417;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Calculate the bonus percentage for a number of tokens invested in one category.
///
/// The profile stores whole tokens, so the result is rounded to one decimal place.
pub fn badass_bonus(tokens: u32) -> f64 {
    let bonus = (tokens as f64).powf(PROFILE_STEP_VALUE);

    (bonus * 10.0).round() / 10.0
}

#[derive(Debug, Clone)]
pub struct ProfileStats {
    values: [f64; STAT_COUNT],
    // Decoded profiles contain the exact token allocations. Keep them alongside
    // the public percentage values so refunds do not lose information to rounding.
    // `None` means the values were supplied directly and use the legacy inverse
    // conversion when encoded.
    token_counts: Option<[u32; STAT_COUNT]>,
}

// Token counts are an encoding detail. Equality remains based on the public
// percentage values, as it was before exact allocations were retained.
impl PartialEq for ProfileStats {
    fn eq(&self, other: &Self) -> bool {
        self.values == other.values
    }
}

impl ProfileStats {
    pub fn new(values: [f64; STAT_COUNT]) -> Self {
        Self {
            values,
            token_counts: None,
        }
    }

    /// Build stats from exact per-category token allocations.
    pub fn from_token_counts(token_counts: [u32; STAT_COUNT]) -> Result<Self> {
        let mut values = [0.0; STAT_COUNT];

        for (index, &tokens) in token_counts.iter().enumerate() {
            ensure!(
                tokens <= MAX_CATEGORY_TOKENS,
                "Badass token allocation exceeds the profile encoding range at index {index}"
            );
            values[index] = badass_bonus(tokens).min(MAXIMUM_STAT_VALUE);
        }

        Ok(Self {
            values,
            token_counts: Some(token_counts),
        })
    }

    pub fn max() -> Self {
        Self::new([MAXIMUM_STAT_VALUE; STAT_COUNT])
    }

    pub fn min() -> Self {
        Self::new([0.0; STAT_COUNT])
    }

    pub fn values(&self) -> &[f64; STAT_COUNT] {
        &self.values
    }

    /// Return the exact allocated tokens when known, or infer them for stats
    /// constructed directly from percentage values.
    pub fn token_counts(&self) -> [u32; STAT_COUNT] {
        self.token_counts
            .unwrap_or_else(|| infer_token_counts(&self.values))
    }

    pub fn token_count(&self, index: usize) -> Option<u32> {
        self.token_counts().get(index).copied()
    }

    /// Change one category's allocation and recalculate its bonus percentage.
    pub fn with_token_count(mut self, index: usize, tokens: u32) -> Result<Self> {
        ensure!(index < STAT_COUNT, "Invalid stat index: {index}");
        ensure!(
            tokens <= MAX_CATEGORY_TOKENS,
            "Badass token allocation exceeds the profile encoding range"
        );

        let mut token_counts = self.token_counts();
        token_counts[index] = tokens;

        let mut values = self.values;
        values[index] = badass_bonus(tokens).min(MAXIMUM_STAT_VALUE);

        // Preserve the existing validation of all public values, including
        // values supplied through ProfileStats::new, while allowing this edit
        // to replace an invalid value in the selected category.
        for &value in &values {
            value_to_token_count(value)?;
        }

        self.values = values;
        self.token_counts = Some(token_counts);
        Ok(self)
    }

    /// Change one public percentage value while retaining exact allocations for
    /// all other categories.
    pub fn with_percentage(mut self, index: usize, value: f64) -> Result<Self> {
        ensure!(index < STAT_COUNT, "Invalid stat index: {index}");
        ensure!(
            value.is_finite() && value >= 0.0,
            "Stat value must be finite and non-negative"
        );

        let mut token_counts = self.token_counts();
        token_counts[index] = infer_token_count(value);

        let mut values = self.values;
        values[index] = value;
        self.values = values;
        self.token_counts = Some(token_counts);
        Ok(self)
    }
}

fn decode_long_signed(value: u32) -> i32 {
    (value.swap_bytes()) as i32
}

fn decode_long(value: u32) -> u32 {
    decode_long_signed(value) as u32
}

fn value_to_token_count(value: f64) -> Result<u32> {
    ensure!(
        value.is_finite() && value >= 0.0,
        "Stat values must be finite and non-negative"
    );

    let converted = (value.powf(4.0 / 3.0)).round();

    ensure!(
        converted <= u32::MAX as f64,
        "Stat value exceeds encoding range"
    );

    Ok(converted as u32)
}

fn infer_token_count(value: f64) -> u32 {
    value_to_token_count(value).unwrap_or(0)
}

fn infer_token_counts(values: &[f64; STAT_COUNT]) -> [u32; STAT_COUNT] {
    values.map(infer_token_count)
}

fn double_to_long(values: &[f64; STAT_COUNT]) -> Result<Vec<u32>> {
    values
        .iter()
        .map(|&value| value_to_token_count(value).map(decode_long))
        .collect()
}

fn long_to_double(values: &[u32]) -> Vec<f64> {
    values
        .iter()
        .map(|&value| {
            let tokens = decode_long(value);
            badass_bonus(tokens).min(MAXIMUM_STAT_VALUE)
        })
        .collect()
}

pub fn encode(stats: &ProfileStats) -> Result<String> {
    // Always run the legacy conversion as a validation step. When exact token
    // allocations are available, use them instead of the lossy inverse conversion.
    let inferred_values = double_to_long(&stats.values)?;
    let values = match stats.token_counts {
        Some(token_counts) => token_counts
            .iter()
            .map(|&tokens| decode_long(tokens))
            .collect(),
        None => inferred_values,
    };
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

    let token_counts: [u32; STAT_COUNT] = values
        .iter()
        .map(|&value| decode_long(value))
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid stat count"))?;
    let decoded = long_to_double(&values);

    let values: [f64; STAT_COUNT] = decoded
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid stat count"))?;

    Ok(ProfileStats {
        values,
        token_counts: Some(token_counts),
    })
}
