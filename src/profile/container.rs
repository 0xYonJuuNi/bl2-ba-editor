use anyhow::{Context, Result, ensure};
use sha1::{Digest, Sha1};

const HEADER_SIZE: usize = 20;
const SIZE_PREFIX_SIZE: usize = 4;
const MAX_PROFILE_SIZE: usize = 128 * 1024 * 1024;

/// Decompresses a Borderlands 2 compressed profile container.
pub fn decompress_profile(input: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        input.len() >= HEADER_SIZE + SIZE_PREFIX_SIZE,
        "Profile is too small to contain a valid header"
    );

    let expected_hash = &input[..HEADER_SIZE];
    let payload = &input[HEADER_SIZE..];

    // Verify SHA-1 over size prefix and compressed payload.
    let actual_hash = Sha1::digest(payload);

    ensure!(
        actual_hash.as_slice() == expected_hash,
        "Profile SHA-1 checksum mismatch"
    );

    let size = u32::from_be_bytes(
        payload[..SIZE_PREFIX_SIZE]
            .try_into()
            .context("Invalid uncompressed-size prefix")?,
    ) as usize;

    ensure!(
        size <= MAX_PROFILE_SIZE,
        "Uncompressed profile exceeds safety limit"
    );

    let compressed = &payload[SIZE_PREFIX_SIZE..];

    let mut output = vec![0u8; size];

    let actual_size = lzokay::decompress::decompress(compressed, &mut output)
        .context("LZO decompression failed")?;

    ensure!(
        actual_size == size,
        "Decompressed size mismatch: expected {size}, got {actual_size}"
    );

    Ok(output)
}

/// Compresses uncompressed profile data into a BL2 profile container.
pub fn compress_profile(input: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        input.len() <= MAX_PROFILE_SIZE,
        "Profile exceeds maximum supported size"
    );

    let size = u32::try_from(input.len()).context("Profile is too large")?;

    let compressed = lzokay::compress::compress(input).context("LZO compression failed")?;

    // Payload = big-endian size + compressed LZO data.
    let mut payload = Vec::with_capacity(4 + compressed.len());
    payload.extend_from_slice(&size.to_be_bytes());
    payload.extend_from_slice(&compressed);

    // Header = SHA-1(payload).
    let hash = Sha1::digest(&payload);

    let mut output = Vec::with_capacity(HEADER_SIZE + payload.len());
    output.extend_from_slice(&hash);
    output.extend_from_slice(&payload);

    Ok(output)
}
