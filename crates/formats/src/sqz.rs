//! Read-only SQZ1 container: Musica engine multi-frame animation images.
//!
//! Format and decoding follow GARbro's `ArcFormats/Musica/ArcSQZ.cs`,
//! Copyright (C) 2016 morkt, MIT licensed,
//! https://github.com/morkt/GARbro (see the project notice for the full text).
//!
//! Minori (yorino 0x418c99, 0x418ac3): +4 is the frame count, +16 is
//! the signed playback rate. Each index entry points to zlib-compressed BGRA.
//! Nothing is inflated while parsing: frames are decoded on demand, so a large
//! animation never sits in memory as raw pixels.
use flate2::read::ZlibDecoder;
use std::io::Read;
/// Header bytes before the frame index: magic, BPP, width, height, pair count.
const HEADER_LEN: usize = 0x14;
/// One frame index entry: offset and compressed size.
const ENTRY_LEN: usize = 8;
const BYTES_PER_PIXEL: usize = 4;
const MAX_FRAMES: usize = 4096;
const MAX_FRAME_BYTES: usize = 64 * 1024 * 1024;
#[derive(Debug)]
pub struct Sqz {
    /// Frame width in pixels; always positive.
    pub width: u32,
    /// Frame height in pixels; always positive.
    pub height: u32,
    rate: i32,
    data: Vec<u8>,
    frames: Vec<FrameRange>,
    pixels: usize,
}
#[derive(Debug, Clone, Copy)]
struct FrameRange {
    offset: u32,
    size: u32,
}
#[derive(Debug)]
pub enum SqzError {
    Magic,
    Header,
    FrameCount,
    Dimensions,
    FrameTooLarge,
    Index,
    FrameIndex { index: usize, count: usize },
    FrameData { index: usize, reason: String },
}
impl std::fmt::Display for SqzError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Magic => write!(formatter, "not a SQZ1 container"),
            Self::Header => write!(formatter, "SQZ1 header is truncated"),
            Self::FrameCount => write!(formatter, "SQZ1 frame count is zero or above {MAX_FRAMES}"),
            Self::Dimensions => write!(formatter, "SQZ1 frame dimensions are empty or overflow"),
            Self::FrameTooLarge => write!(formatter, "SQZ1 frame exceeds {MAX_FRAME_BYTES} bytes"),
            Self::Index => write!(formatter, "SQZ1 frame index is truncated or a frame range is outside the file"),
            Self::FrameIndex { index, count } => write!(formatter, "SQZ1 frame {index} is outside 0..{count}"),
            Self::FrameData { index, reason } => write!(formatter, "SQZ1 frame {index}: {reason}"),
        }
    }
}
impl std::error::Error for SqzError {}
impl Sqz {
    /// Parses the header and the whole frame index, rejecting anything inconsistent
    /// before a single frame is inflated.
    pub fn parse(data: Vec<u8>) -> Result<Self, SqzError> {
        if data.len() < HEADER_LEN {
            return Err(SqzError::Header);
        }
        if &data[..4] != b"SQZ1" {
            return Err(SqzError::Magic);
        }
        let width = read_u32(&data, 8);
        let height = read_u32(&data, 12);
        let count = read_u32(&data, 4) as usize;
        let rate = read_u32(&data, 16) as i32;
        if count == 0 || count > MAX_FRAMES {
            return Err(SqzError::FrameCount);
        }
        if width == 0 || height == 0 {
            return Err(SqzError::Dimensions);
        }
        let pixels = (width as usize)
            .checked_mul(height as usize)
            .and_then(|value| value.checked_mul(BYTES_PER_PIXEL))
            .ok_or(SqzError::Dimensions)?;
        if pixels > MAX_FRAME_BYTES {
            return Err(SqzError::FrameTooLarge);
        }
        let index_len = count.checked_mul(ENTRY_LEN).ok_or(SqzError::Index)?;
        let index_end = HEADER_LEN.checked_add(index_len).ok_or(SqzError::Index)?;
        if index_end > data.len() {
            return Err(SqzError::Index);
        }
        let mut frames = Vec::with_capacity(count);
        for position in 0..count {
            let at = HEADER_LEN + position * ENTRY_LEN;
            let offset = read_u32(&data, at) as usize;
            let size = read_u32(&data, at + 4) as usize;
            offset.checked_add(size).filter(|end| *end <= data.len()).ok_or(SqzError::Index)?;
            // A frame needs a compressed body, and it must start after the index so it
            // can never overlap the header or another index entry.
            if size == 0 || offset < index_end {
                return Err(SqzError::Index);
            }
            frames.push(FrameRange { offset: offset as u32, size: size as u32 });
        }
        Ok(Self { width, height, rate, data, frames, pixels })
    }
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }
    /// Select by elapsed VM ticks, without rounding each frame duration.
    /// Negative rates require an external frame selector (0x418ca6).
    pub fn frame_at(&self, ticks: u64, ticks_per_second: u64) -> usize {
        if self.rate <= 0 || ticks_per_second == 0 {
            return 0;
        }
        ((ticks as u128 * self.rate as u128 / ticks_per_second as u128)
            % self.frames.len() as u128) as usize
    }
    pub fn position_at(&self, ticks: u64, ticks_per_second: u64) -> f64 {
        if ticks_per_second == 0 || self.rate <= 0 { return 0.0; }
        let rem = ticks as u128 * self.rate as u128 % ticks_per_second as u128;
        self.frame_at(ticks, ticks_per_second) as f64 + rem as f64 / ticks_per_second as f64
    }
    /// Inflates one frame and converts its BGRA pixels to RGBA.
    pub fn decode_frame(&self, index: usize) -> Result<Vec<u8>, SqzError> {
        let frame = *self.frames.get(index).ok_or(SqzError::FrameIndex { index, count: self.frames.len() })?;
        let start = frame.offset as usize;
        let end = start.checked_add(frame.size as usize).ok_or(SqzError::Index)?;
        let compressed = self.data.get(start..end).ok_or(SqzError::Index)?;
        // One byte past the expected size is enough to prove the stream is too long.
        let mut decoder = ZlibDecoder::new(compressed).take(self.pixels as u64 + 1);
        let mut pixels = Vec::new();
        decoder.read_to_end(&mut pixels).map_err(|error| SqzError::FrameData {
            index,
            reason: format!("zlib inflate failed: {error}"),
        })?;
        if pixels.len() != self.pixels {
            return Err(SqzError::FrameData {
                index,
                reason: format!("inflated {} bytes, expected {}", pixels.len(), self.pixels),
            });
        }
        for pixel in pixels.chunks_exact_mut(BYTES_PER_PIXEL) {
            pixel.swap(0, 2);
        }
        Ok(pixels)
    }
}
fn read_u32(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

#[cfg(test)]
mod sqz_tests {
    use super::*;
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;
    fn deflate(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }
    fn header(width: u32, height: u32, count: u32) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(b"SQZ1");
        data.extend_from_slice(&count.to_le_bytes());
        data.extend_from_slice(&width.to_le_bytes());
        data.extend_from_slice(&height.to_le_bytes());
        data.extend_from_slice(&12i32.to_le_bytes());
        data
    }
    fn push_entry(data: &mut Vec<u8>, offset: u32, size: u32) {
        data.extend_from_slice(&offset.to_le_bytes());
        data.extend_from_slice(&size.to_le_bytes());
    }
    /// One animation pair: two valid frames with the given (already compressed) payloads.
    fn pair(width: u32, height: u32, first: &[u8], second: &[u8]) -> Vec<u8> {
        let index_end = HEADER_LEN + 2 * ENTRY_LEN;
        let mut data = header(width, height, 2);
        push_entry(&mut data, index_end as u32, first.len() as u32);
        push_entry(&mut data, (index_end + first.len()) as u32, second.len() as u32);
        data.extend_from_slice(first);
        data.extend_from_slice(second);
        data
    }
    fn pair_plain(width: u32, height: u32, first: &[u8], second: &[u8]) -> Vec<u8> {
        pair(width, height, &deflate(first), &deflate(second))
    }
    #[test]
    fn decodes_two_frames_and_swaps_bgra_to_rgba() {
        let first = [10u8, 20, 30, 255, 40, 50, 60, 128];
        let second = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let archive = Sqz::parse(pair_plain(2, 1, &first, &second)).unwrap();
        assert_eq!(archive.width, 2);
        assert_eq!(archive.height, 1);
        assert_eq!(archive.frame_count(), 2);
        assert_eq!(archive.decode_frame(0).unwrap(), [30u8, 20, 10, 255, 60, 50, 40, 128]);
        assert_eq!(archive.decode_frame(1).unwrap(), [3u8, 2, 1, 4, 7, 6, 5, 8]);
    }
    #[test]
    fn count_and_rate_are_independent() {
        let mut bytes = header(1, 1, 32);
        for i in 0..32 {
            push_entry(&mut bytes, 276 + i, 1);
        }
        bytes.resize(308, 0);
        let sqz = Sqz::parse(bytes).unwrap();
        assert_eq!(sqz.frame_count(), 32);
        for (tick, frame) in [(8, 0), (9, 1), (100, 12), (266, 31), (267, 0)] {
            assert_eq!(sqz.frame_at(tick, 100), frame);
        }
    }
    #[test]
    fn rejects_empty_input_and_bad_magic() {
        assert!(matches!(Sqz::parse(Vec::new()), Err(SqzError::Header)));
        assert!(matches!(Sqz::parse(header(2, 1, 2)), Err(SqzError::Index)));
        let mut wrong = header(2, 1, 2);
        wrong[0] = b'X';
        assert!(matches!(Sqz::parse(wrong), Err(SqzError::Magic)));
    }
    #[test]
    fn rejects_truncated_index() {
        let mut data = header(2, 1, 2);
        data.extend_from_slice(&[0u8; 16]);
        assert!(matches!(Sqz::parse(data), Err(SqzError::Index)));
    }
    #[test]
    fn rejects_ranges_inside_the_header_or_outside_the_file() {
        let compressed = deflate(&[0u8; 8]);
        let index_end = (HEADER_LEN + 2 * ENTRY_LEN) as u32;
        let mut inside = header(2, 1, 2);
        push_entry(&mut inside, HEADER_LEN as u32, compressed.len() as u32);
        push_entry(&mut inside, index_end, compressed.len() as u32);
        inside.extend_from_slice(&compressed);
        inside.extend_from_slice(&compressed);
        assert!(matches!(Sqz::parse(inside), Err(SqzError::Index)));
        let mut past_end = header(2, 1, 2);
        push_entry(&mut past_end, index_end, compressed.len() as u32 + 8);
        push_entry(&mut past_end, index_end, compressed.len() as u32);
        past_end.extend_from_slice(&compressed);
        assert!(matches!(Sqz::parse(past_end), Err(SqzError::Index)));
        let mut empty = header(2, 1, 2);
        push_entry(&mut empty, index_end, 0);
        push_entry(&mut empty, index_end, compressed.len() as u32);
        empty.extend_from_slice(&compressed);
        assert!(matches!(Sqz::parse(empty), Err(SqzError::Index)));
    }
    #[test]
    fn rejects_broken_zlib_and_wrong_inflated_sizes() {
        let broken = pair(2, 1, &[0xff; 8], &[0xff; 8]);
        let archive = Sqz::parse(broken).unwrap();
        assert!(matches!(archive.decode_frame(0), Err(SqzError::FrameData { index: 0, .. })));
        let short = pair_plain(2, 1, &[1, 2, 3, 4], &[0u8; 8]);
        let archive = Sqz::parse(short).unwrap();
        assert!(matches!(archive.decode_frame(0), Err(SqzError::FrameData { index: 0, .. })));
        let long = pair_plain(2, 1, &[0u8; 12], &[0u8; 8]);
        let archive = Sqz::parse(long).unwrap();
        assert!(matches!(archive.decode_frame(0), Err(SqzError::FrameData { index: 0, .. })));
    }
    #[test]
    fn rejects_bad_dimensions_and_frame_counts() {
        assert!(matches!(Sqz::parse(header(0, 1, 1)), Err(SqzError::Dimensions)));
        assert!(matches!(Sqz::parse(header(1, 0, 1)), Err(SqzError::Dimensions)));
        assert!(matches!(Sqz::parse(header(u32::MAX, u32::MAX, 1)), Err(SqzError::Dimensions)));
        assert!(matches!(Sqz::parse(header(8192, 4096, 1)), Err(SqzError::FrameTooLarge)));
        assert!(matches!(Sqz::parse(header(2, 1, 0)), Err(SqzError::FrameCount)));
        assert!(matches!(Sqz::parse(header(2, 1, 4097)), Err(SqzError::FrameCount)));
        assert!(matches!(Sqz::parse(header(2, 1, 4096)), Err(SqzError::Index)));
    }
    #[test]
    fn accepts_the_largest_allowed_frame_without_decoding_it() {
        let archive = Sqz::parse(pair_plain(4096, 4096, &[], &[])).unwrap();
        assert_eq!(archive.frame_count(), 2);
        assert!(matches!(archive.decode_frame(0), Err(SqzError::FrameData { index: 0, .. })));
    }
    #[test]
    fn rejects_frame_indices_out_of_range() {
        let archive = Sqz::parse(pair_plain(2, 1, &[0u8; 8], &[0u8; 8])).unwrap();
        assert!(matches!(archive.decode_frame(2), Err(SqzError::FrameIndex { index: 2, count: 2 })));
        assert!(matches!(archive.decode_frame(usize::MAX), Err(SqzError::FrameIndex { .. })));
    }
}
