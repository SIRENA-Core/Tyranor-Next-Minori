//! Whole-file block RC4 used by some third-party translation patches to wrap their PAZ files.
//!
//! The wrapper is independent of the Minori engine: the patch's loader hooks file reads and
//! decrypts the bytes before the engine parses them. The layout was worked out from the
//! patch's own runtime (see `docs/paz-compatibility.md`):
//!
//! - `master` is the plain RC4 key stream of the password;
//! - `digest` is the lowercase hex MD5 of the password (32 bytes), each byte pair swapped and
//!   the whole string reversed;
//! - the file is cut into 4 KiB blocks. Block `b` takes `w = master[4b..4b + 4]`, keys RC4 with
//!   the 40 bytes `w ‖ digest ‖ le32(le32(w) ^ b)`, drops 36 bytes plus the offset inside the
//!   block, and XORs the rest with the data.
//!
//! The scheme is seekable and does not depend on the file name, so one password decodes every
//! wrapped archive of a patch. Detection only accepts a password when the decoded header looks
//! like a PAZ header.

use std::sync::Mutex;

const BLOCK: u64 = 0x1000;
const BLOCK_DROP: usize = 0x24;

/// Known wrapper passwords. Detection is by data; titles are only for logs.
pub(crate) const PASSWORDS: &[(&str, &[u8])] = &[
    ("ef - the latter tale 汉化补丁", b"galstars_ef2"),
];

#[derive(Clone)]
struct Rc4 {
    s: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    fn new(key: &[u8]) -> Self {
        let mut s = [0u8; 256];
        for (index, value) in s.iter_mut().enumerate() {
            *value = index as u8;
        }
        let mut j = 0u8;
        for i in 0..256 {
            j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
            s.swap(i, j as usize);
        }
        Self { s, i: 0, j: 0 }
    }
    fn next(&mut self) -> u8 {
        self.i = self.i.wrapping_add(1);
        self.j = self.j.wrapping_add(self.s[self.i as usize]);
        self.s.swap(self.i as usize, self.j as usize);
        self.s[self.s[self.i as usize].wrapping_add(self.s[self.j as usize]) as usize]
    }
    fn skip(&mut self, count: usize) {
        for _ in 0..count {
            self.next();
        }
    }
}

struct Master {
    stream: Rc4,
    produced: Vec<u8>,
}

/// Seekable decoder for one wrapped file.
pub struct BlockRc4 {
    title: &'static str,
    digest: [u8; 32],
    master: Mutex<Master>,
}

impl std::fmt::Debug for BlockRc4 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("BlockRc4").field("title", &self.title).finish_non_exhaustive()
    }
}

impl BlockRc4 {
    pub fn new(title: &'static str, password: &[u8]) -> Self {
        let hex = format!("{:x}", md5::compute(password));
        let mut digest = [0u8; 32];
        digest.copy_from_slice(hex.as_bytes());
        for pair in digest.chunks_exact_mut(2) {
            pair.swap(0, 1);
        }
        digest.reverse();
        Self { title, digest, master: Mutex::new(Master { stream: Rc4::new(password), produced: Vec::new() }) }
    }

    pub fn title(&self) -> &'static str {
        self.title
    }

    fn block_word(&self, block: u64) -> [u8; 4] {
        let mut master = self.master.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let end = (block as usize + 1) * 4;
        while master.produced.len() < end {
            let byte = master.stream.next();
            master.produced.push(byte);
        }
        let start = block as usize * 4;
        master.produced[start..end].try_into().unwrap()
    }

    /// XOR `data`, which starts at byte `position` of the wrapped file, in place.
    pub fn apply(&self, position: u64, data: &mut [u8]) {
        let mut position = position;
        let mut rest = data;
        while !rest.is_empty() {
            let block = position / BLOCK;
            let offset = (position % BLOCK) as usize;
            let word = self.block_word(block);
            let mut key = [0u8; 40];
            key[..4].copy_from_slice(&word);
            key[4..36].copy_from_slice(&self.digest);
            key[36..].copy_from_slice(&(u32::from_le_bytes(word) ^ block as u32).to_le_bytes());
            let mut stream = Rc4::new(&key);
            stream.skip(BLOCK_DROP + offset);
            let take = rest.len().min(BLOCK as usize - offset);
            let (head, tail) = rest.split_at_mut(take);
            for byte in head {
                *byte ^= stream.next();
            }
            rest = tail;
            position += take as u64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_swaps_pairs_then_reverses() {
        let cipher = BlockRc4::new("test", b"abc");
        // md5("abc") = 900150983cd24fb0d6963f7d28e17f72
        let mut expected = *b"900150983cd24fb0d6963f7d28e17f72";
        for pair in expected.chunks_exact_mut(2) {
            pair.swap(0, 1);
        }
        expected.reverse();
        assert_eq!(cipher.digest, expected);
    }

    #[test]
    fn decoding_is_independent_of_read_split() {
        let cipher = BlockRc4::new("test", b"synthetic-password");
        let mut whole = vec![0u8; 3 * BLOCK as usize + 77];
        cipher.apply(0, &mut whole);
        assert!(whole.iter().any(|byte| *byte != 0));
        for (start, len) in [(0usize, 1usize), (4095, 3), (5000, 7000), (8192, 4096), (12000, 365)] {
            let mut part = vec![0u8; len];
            cipher.apply(start as u64, &mut part);
            assert_eq!(part, whole[start..start + len], "range {start}+{len}");
        }
        let mut round_trip = whole.clone();
        cipher.apply(0, &mut round_trip);
        assert!(round_trip.iter().all(|byte| *byte == 0));
    }

    #[test]
    fn known_password_key_stream() {
        // Key stream only (XOR with zeros); it matches what the patch's runtime produces.
        let (title, password) = PASSWORDS[0];
        let cipher = BlockRc4::new(title, password);
        let mut head = [0u8; 16];
        cipher.apply(0, &mut head);
        assert_eq!(head, [0xb0, 0xff, 0xc6, 0x94, 0x3a, 0x49, 0x77, 0xb5, 0x78, 0x8d, 0x58, 0x3d, 0x63, 0x53, 0x7d, 0x1c]);
        let mut second = [0u8; 16];
        cipher.apply(BLOCK, &mut second);
        assert_eq!(second, [0x4d, 0x35, 0x57, 0xa2, 0x8d, 0x9c, 0x7f, 0x4d, 0x9b, 0x05, 0xc3, 0xcf, 0x72, 0xa3, 0x40, 0x10]);
    }

    #[test]
    fn block_key_mixes_block_number() {
        // Two blocks never share a key stream even when the master words were equal.
        let cipher = BlockRc4::new("test", b"synthetic-password");
        let mut a = [0u8; 16];
        let mut b = [0u8; 16];
        cipher.apply(0, &mut a);
        cipher.apply(BLOCK, &mut b);
        assert_ne!(a, b);
    }
}
