//! Molebox cipher and loader LZ decoder, ported byte for byte from the reference
//! implementation.
//!
//! Algorithm reference: Project-Shinkirou/ShinkiEMU, commit 94f5a10,
//! `Metadata/patches/common/molebox.luau` (`M.decode`, `M.loader_lz`).
//!
//! No key material lives here: the package layer recovers the 16 byte seed and the
//! 256 byte substitution table from the wrapper and passes both in.

/// Bytes above this limit are refused by the loader decoder.
const MAX_RANGE: usize = 16 * 1024 * 1024;
/// One cipher block in bytes.
const BLOCK: usize = 8;
/// Which seed byte feeds each of the 60 key bytes used by the rounds.
pub(crate) const SCHEDULE: [u8; 60] = [
    11, 12, 13, 14, 8, 9, 10, 4, 5, 6, 7, 1, 2, 3, 12, 13, 14, 0, 9, 10, 11, 5, 6, 7, 8, 2, 3, 4,
    13, 14, 0, 1, 10, 11, 12, 6, 7, 8, 9, 3, 4, 5, 14, 0, 1, 2, 11, 12, 13, 7, 8, 9, 10, 4, 5, 6,
    0, 1, 2, 3,
];

/// Decrypts `bytes` in place-of-copy: the result is returned as a new buffer.
///
/// Only `len / 8` full blocks are transformed; a shorter tail stays byte for byte as
/// it was, as the native format and the reference both do. With `cbc` set, each block
/// is XORed with the previous *input* ciphertext block (the IV is eight zero bytes);
/// without it every block stands alone. The caller owns the length limit: the package
/// layer bounds the range it hands over.
pub fn decode(bytes: &[u8], seed: &[u8; 16], substitution: &[u8; 256], cbc: bool) -> Vec<u8> {
    let mut key = [0u8; 60];
    for (slot, index) in key.iter_mut().zip(SCHEDULE) {
        *slot = seed[index as usize];
    }
    let mut result = bytes.to_vec();
    let mut previous = [0u8; BLOCK];
    let blocks = bytes.len() / BLOCK;
    for block in 0..blocks {
        let offset = block * BLOCK;
        let mut p = [0u8; BLOCK];
        p.copy_from_slice(&bytes[offset..offset + BLOCK]);
        let ciphertext = p;
        for round in 0..8 {
            let k = round * 7;
            p[4] ^= substitution[(p[0] ^ key[k]) as usize];
            p[5] ^= substitution[(p[1] ^ key[k + 1]) as usize];
            p[6] ^= substitution[(p[2] ^ key[k + 2]) as usize];
            p[7] ^= substitution[(p[3] ^ key[k + 3]) as usize];
            p[1] ^= substitution[(p[4] ^ key[k + 4]) as usize];
            p[2] ^= substitution[(p[4] ^ p[5]) as usize];
            p[3] ^= substitution[(p[6] ^ key[k + 5]) as usize];
            p[0] ^= substitution[(p[7] ^ key[k + 6]) as usize];
        }
        for i in 0..4 {
            p[i + 4] ^= substitution[(p[i] ^ key[56 + i]) as usize];
        }
        for i in 0..BLOCK {
            result[offset + i] = if cbc { p[i] ^ previous[i] } else { p[i] };
            previous[i] = ciphertext[i];
        }
    }
    result
}

/// Decodes the loader byte stream so that it inflates to exactly `expected` bytes.
///
/// The stream is made of two byte operations: `0x80` copies the next byte, `0x00`
/// copies the following `next + 1` bytes verbatim, and any other value is a little
/// endian word whose low nibble is a repeat `count` and whose remaining bits give a
/// `distance` of `15 + (word >> 4)` back into the output already written. A zero
/// count would loop forever, so it is rejected, as are runs past the output end, back
/// references before the start of the output, and streams that would not produce
/// exactly `expected` bytes.
pub fn loader_lz(coded: &[u8], expected: usize) -> anyhow::Result<Vec<u8>> {
    if expected == 0 || expected > MAX_RANGE {
        anyhow::bail!("Molebox loader declaration {expected} is outside 1..={MAX_RANGE}");
    }
    let mut output = vec![0u8; expected];
    let mut input = 0usize;
    let mut written = 0usize;
    while written < expected {
        let rest = coded
            .get(input..)
            .filter(|rest| rest.len() >= 2)
            .ok_or_else(|| anyhow::anyhow!("Molebox loader data ends at {input}"))?;
        let tag = rest[0];
        let next = rest[1];
        match tag {
            0x80 => {
                output[written] = next;
                written += 1;
                input += 2;
            }
            0 => {
                let count = usize::from(next) + 1;
                let source = rest
                    .get(2..2 + count)
                    .ok_or_else(|| anyhow::anyhow!("Molebox loader copy runs past its input"))?;
                let end = written
                    .checked_add(count)
                    .filter(|end| *end <= expected)
                    .ok_or_else(|| anyhow::anyhow!("Molebox loader copy runs past its output"))?;
                output[written..end].copy_from_slice(source);
                written = end;
                input += count + 2;
            }
            _ => {
                let word = u16::from_le_bytes([tag, next]);
                let count = usize::from(word & 15);
                let distance = usize::from(word >> 4) + 15;
                if count == 0 {
                    anyhow::bail!("Molebox loader back reference has a zero count");
                }
                let start = written
                    .checked_sub(distance)
                    .ok_or_else(|| anyhow::anyhow!("Molebox loader back reference precedes its output"))?;
                start
                    .checked_add(count)
                    .filter(|end| *end <= written)
                    .ok_or_else(|| anyhow::anyhow!("Molebox loader back reference reads unwritten output"))?;
                let end = written
                    .checked_add(count)
                    .filter(|end| *end <= expected)
                    .ok_or_else(|| anyhow::anyhow!("Molebox loader copy runs past its output"))?;
                output.copy_within(start..start + count, written);
                written = end;
                input += 2;
            }
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed() -> [u8; 16] {
        std::array::from_fn(|i| i as u8)
    }

    fn identity() -> [u8; 256] {
        std::array::from_fn(|i| i as u8)
    }

    fn rotate() -> [u8; 256] {
        std::array::from_fn(|i| (i as u8).rotate_left(1))
    }

    fn pattern(count: usize, step: u8, offset: u8) -> Vec<u8> {
        (0..count)
            .map(|i| (i as u8).wrapping_mul(step).wrapping_add(offset))
            .collect()
    }

    fn literal(byte: u8) -> [u8; 2] {
        [0x80, byte]
    }

    fn verbatim(bytes: &[u8]) -> Vec<u8> {
        let mut coded = vec![0u8, (bytes.len() - 1) as u8];
        coded.extend_from_slice(bytes);
        coded
    }

    fn back_reference(count: u16, distance: u16) -> [u8; 2] {
        (((distance - 15) << 4) | count).to_le_bytes()
    }

    #[test]
    fn decode_is_deterministic_and_matches_the_reference_rounds() {
        let data = pattern(16, 37, 11);
        let plain = decode(&data, &seed(), &identity(), false);
        assert_eq!(plain, decode(&data, &seed(), &identity(), false));
        assert_eq!(
            plain,
            [
                119u8, 206, 119, 86, 71, 99, 65, 85, 215, 222, 239, 30, 247, 27, 201, 69
            ]
        );
        assert_eq!(
            decode(&data, &seed(), &rotate(), true),
            [
                169u8, 22, 23, 96, 177, 150, 216, 132, 145, 183, 181, 145, 164, 59, 242, 68
            ]
        );
    }

    #[test]
    fn cbc_links_each_block_to_the_previous_ciphertext() {
        let data = pattern(16, 37, 11);
        let plain = decode(&data, &seed(), &identity(), false);
        let linked = decode(&data, &seed(), &identity(), true);
        // The IV is zero, so the first block is the same with and without CBC.
        assert_eq!(plain[..BLOCK], linked[..BLOCK]);
        for i in 0..BLOCK {
            assert_eq!(linked[BLOCK + i], plain[BLOCK + i] ^ data[i]);
        }
        // The second block of the reference vector follows the same rule.
        assert_eq!(
            linked[BLOCK..],
            [
                220u8, 238, 186, 100, 104, 223, 32, 75
            ]
        );
    }

    #[test]
    fn short_input_keeps_its_tail_and_needs_no_full_block() {
        let data = pattern(11, 29, 5);
        let plain = decode(&data, &seed(), &identity(), true);
        assert_eq!(plain[BLOCK..], data[BLOCK..]);
        assert_eq!(
            plain,
            [203u8, 66, 21, 60, 115, 21, 123, 49, 237, 10, 39]
        );
        assert!(decode(&[], &seed(), &identity(), true).is_empty());
        assert_eq!(decode(&data[..7], &seed(), &identity(), true), data[..7].to_vec());
    }

    #[test]
    fn loader_lz_decodes_literals_and_verbatim_runs() {
        let mut coded = Vec::new();
        coded.extend_from_slice(&literal(b'A'));
        coded.extend_from_slice(&literal(b'B'));
        coded.extend_from_slice(&verbatim(b"xyz"));
        assert_eq!(loader_lz(&coded, 5).unwrap(), b"ABxyz");
        // A stream that reaches the declared size before its input ends is accepted.
        let mut padded = coded.clone();
        padded.extend_from_slice(&literal(b'!'));
        assert_eq!(loader_lz(&padded, 5).unwrap(), b"ABxyz");
    }

    #[test]
    fn loader_lz_copies_back_references_from_written_output() {
        let alphabet: Vec<u8> = (b'a'..=b'o').collect();
        let mut coded = Vec::new();
        for byte in &alphabet {
            coded.extend_from_slice(&literal(*byte));
        }
        coded.extend_from_slice(&back_reference(4, 15));
        coded.extend_from_slice(&back_reference(4, 15));
        let mut expected = alphabet.clone();
        expected.extend_from_slice(b"abcd");
        expected.extend_from_slice(b"efgh");
        assert_eq!(loader_lz(&coded, 23).unwrap(), expected);
    }

    #[test]
    fn loader_lz_rejects_invalid_streams() {
        assert!(loader_lz(&[], 0).is_err());
        assert!(loader_lz(&[], MAX_RANGE + 1).is_err());
        assert!(loader_lz(&[], 1).is_err());
        assert!(loader_lz(&[0x80], 1).is_err());
        assert!(loader_lz(&[0x00, 2, b'x', b'y', b'z'], 1).is_err());
        assert!(loader_lz(&[0x00, 4, b'x'], 8).is_err());
        // A back reference before the start of the output.
        assert!(loader_lz(&[0x01, 0x00], 1).is_err());
        // A zero repeat count, which the reference would spin on forever.
        assert!(loader_lz(&[0x10, 0x00], 1).is_err());
        assert!(loader_lz(&[0x20, 0x01], 1).is_err());
        // Expecting more bytes than the stream can produce.
        let mut coded = Vec::new();
        for byte in b"abc".iter() {
            coded.extend_from_slice(&literal(*byte));
        }
        assert!(loader_lz(&coded, 4).is_err());
    }
}
