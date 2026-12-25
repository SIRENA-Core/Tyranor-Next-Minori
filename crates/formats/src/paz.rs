use crate::blowfish::{negate_key, Blowfish};
use crate::paz_keys::{key_index, ARCHIVE_ORDER, DATA_KEYS_SLOT0, DATA_KEYS_SLOTN, INDEX_KEYS_SLOT0, INDEX_KEYS_SLOTN};
use flate2::read::ZlibDecoder;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
pub const PAZ_HEADER_LEN: usize = 36;
pub const PAZ_V0_HEADER_LEN: usize = 4;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PazKeySet {
    Primary,
    Alternate,
    Known(usize),
    /// v1 layout with nothing encrypted: header XOR 0, plain index, raw entry data.
    /// Third-party patches repack archives this way (optionally inside a [`crate::paz_wrap`] layer).
    Plain,
}
fn scheme_version(set: PazKeySet) -> u8 {
    match set {
        PazKeySet::Known(i) => crate::paz_schemes::SCHEMES[i].version,
        _ => 1,
    }
}
fn invert_v0_movie_table(video_key: &[u8; 256]) -> Option<[u8; 256]> {
    let mut table = [0u8; 256];
    let mut seen = [false; 256];
    for (i, &b) in video_key.iter().enumerate() {
        if seen[b as usize] {
            return None;
        }
        seen[b as usize] = true;
        table[b as usize] = i as u8;
    }
    Some(table)
}
fn scheme_slot(slot: usize) -> usize { match slot { 0 => 0, 1|2 => 1, 3 => 2, 4 => 3, 5 => 4, 6 => 5, 7|8 => 6, _ => 7 } }
fn archive_key(set: PazKeySet, slot: usize, data: bool) -> [u8;32] {
 match set {
 PazKeySet::Known(i) => { let keys = crate::paz_schemes::SCHEMES[i].keys[scheme_slot(slot)]; if data { keys.1 } else { keys.0 } },
 _ => { let keys = match (set, data) { (PazKeySet::Primary, false) => &INDEX_KEYS_SLOT0, (PazKeySet::Primary, true) => &DATA_KEYS_SLOT0, (_, false) => &INDEX_KEYS_SLOTN, (_, true) => &DATA_KEYS_SLOTN }; negate_key(&keys[key_index(slot)]) }
 }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PazEntry {
    pub name: String,
    pub offset: u32,
    pub offset_hi: u32,
    pub size: u32,
    pub stored: u32,
    pub aligned: u32,
    pub method: u32,
}
impl PazEntry {
    pub fn offset64(&self) -> u64 {
        u64::from(self.offset) | (u64::from(self.offset_hi) << 32)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PazHeader {
    pub prefix: String,
    pub index_size: u32,
    xor_key: u8,
}
#[derive(Debug, Clone)]
pub struct PazIndex {
    pub prefix: String,
    pub entries: Vec<PazEntry>,
    slot: usize,
    xor_key: u8,
    rc4_material: Option<[u8; 256]>,
    key_set: PazKeySet,
}
impl PazIndex {
    pub fn parse_v0_header(header: &[u8]) -> Result<PazHeader, PazError> {
        if header.len() < PAZ_V0_HEADER_LEN {
            return Err(PazError::BadIndex);
        }
        let xor_key = header[3];
        let mut decoded = [0u8; PAZ_V0_HEADER_LEN];
        for (output, input) in decoded.iter_mut().zip(header.iter()) {
            *output = *input ^ xor_key;
        }
        let index_size = u32::from_le_bytes(decoded);
        if index_size == 0 || (index_size & 7) != 0 {
            return Err(PazError::BadIndex);
        }
        Ok(PazHeader {
            prefix: String::new(),
            index_size,
            xor_key,
        })
    }
    pub fn parse_header(header: &[u8], xor_key: u8) -> Result<PazHeader, PazError> {
        if header.len() < PAZ_HEADER_LEN {
            return Err(PazError::BadIndex);
        }
        let mut decoded = [0u8; PAZ_HEADER_LEN];
        for (output, input) in decoded.iter_mut().zip(header.iter()) {
            *output = *input ^ xor_key;
        }
        let prefix = decoded[..32].split(|byte| *byte == 0).next().unwrap_or_default();
        let index_size = u32::from_le_bytes(decoded[32..36].try_into().unwrap());
        if index_size == 0 {
            return Err(PazError::BadIndex);
        }
        Ok(PazHeader {
            prefix: String::from_utf8_lossy(prefix).into_owned(),
            index_size,
            xor_key,
        })
    }
    pub fn parse_index(
        header: PazHeader,
        encrypted_index: &[u8],
        slot: usize,
        material: bool,
    ) -> Result<Self, PazError> {
        Self::parse_index_with_keys(header, encrypted_index, slot, material, PazKeySet::Primary)
    }
    pub fn parse_index_with_keys(
        header: PazHeader, encrypted_index: &[u8], slot: usize, material: bool, key_set: PazKeySet,
    ) -> Result<Self, PazError> {
        let index_size = header.index_size as usize;
        if matches!(key_set, PazKeySet::Known(i) if i >= crate::paz_schemes::SCHEMES.len()) { return Err(PazError::BadIndex); }
        if index_size < 4 || encrypted_index.len() != index_size {
            return Err(PazError::BadIndex);
        }
        let mut index = encrypted_index.to_vec();
        apply_file_xor(&mut index, header.xor_key);
        if slot >= ARCHIVE_ORDER.len() { return Err(PazError::BadIndex); }
        if key_set != PazKeySet::Plain {
            Blowfish::new(&archive_key(key_set, slot, false)).decrypt(&mut index);
        }
        let count = u32::from_le_bytes(index[..4].try_into().unwrap()) as usize;
        let mut cursor = 4usize;
        let rc4_material = if material {
            if index.len() < 260 {
                return Err(PazError::BadIndex);
            }
            let mut value = [0u8; 256];
            value.copy_from_slice(&index[4..260]);
            cursor = 260;
            Some(value)
        } else {
            None
        };
        if count == 0 || count > index.len().saturating_sub(cursor) / 25 {
            return Err(PazError::BadIndex);
        }
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let remaining = index.get(cursor..).ok_or(PazError::BadIndex)?;
            let nul = remaining
                .iter()
                .position(|byte| *byte == 0)
                .ok_or(PazError::BadIndex)?;
            let name = crate::encoding::cp932_or_gbk_to_string(&remaining[..nul]);
            cursor = cursor.checked_add(nul + 1).ok_or(PazError::BadIndex)?;
            let end = cursor.checked_add(24).ok_or(PazError::BadIndex)?;
            let metadata = index.get(cursor..end).ok_or(PazError::BadIndex)?;
            let fields: [u32; 6] = std::array::from_fn(|field| {
                let start = field * 4;
                u32::from_le_bytes(metadata[start..start + 4].try_into().unwrap())
            });
            cursor = end;
            entries
                .push(PazEntry {
                    name,
                    offset: fields[0],
                    offset_hi: fields[1],
                    size: fields[2],
                    stored: fields[3],
                    aligned: fields[4],
                    method: fields[5],
                });
        }
        Ok(Self {
            key_set,
            prefix: header.prefix,
            entries,
            slot,
            xor_key: header.xor_key,
            rc4_material,
        })
    }
    pub fn decode_resource(&self, name: &str, size: u32, kind: crate::resource::ResourceKind, data: &mut [u8]) {
        if self.find(name).is_some_and(|entry| entry.method == 0) {
            decode_resource_for(self.key_set, name, size, kind, data);
        }
    }
    pub fn xor_key(&self) -> u8 {
        self.xor_key
    }
    pub fn find(&self, name: &str) -> Option<&PazEntry> {
        find_entry(&self.entries, name)
    }
    pub fn entry_read_len(
        &self,
        entry: &PazEntry,
        file_len: u64,
    ) -> Result<usize, PazError> {
        entry_read_len(self.rc4_material.is_some(), entry, file_len)
    }
    pub fn decode_entry(
        &self,
        entry: &PazEntry,
        encrypted: &mut [u8],
    ) -> Result<Vec<u8>, PazError> {
        decode_entry_impl(
            self.key_set,
            self.slot,
            self.xor_key,
            self.rc4_material.as_ref(),
            entry,
            encrypted,
        )
    }
}
#[derive(Debug)]
pub enum PazError {
    Io(std::io::Error),
    BadIndex,
    UnsupportedScheme { prefix: String },
    EntryNotFound(String),
    RangeOutOfBounds { offset: u64, length: usize, file_len: u64 },
    InvalidEntry { name: String, reason: String },
    UnsupportedMethod { name: String, method: u32 },
}
impl From<std::io::Error> for PazError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
impl std::fmt::Display for PazError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "io error: {error}"),
            Self::BadIndex => write!(formatter, "bad paz index"),
            Self::UnsupportedScheme { prefix } => write!(formatter, "Minori PAZ: no matching archive key for prefix {prefix:?}; unsupported scheme or damaged index"),
            Self::EntryNotFound(name) => write!(formatter, "entry not found: {name}"),
            Self::RangeOutOfBounds { offset, length, file_len } => {
                write!(
                    formatter,
                    "paz range {offset:#x}+{length:#x} exceeds file length {file_len:#x}"
                )
            }
            Self::InvalidEntry { name, reason } => write!(formatter, "{name}: {reason}"),
            Self::UnsupportedMethod { name, method } => {
                write!(formatter, "{name}: unsupported paz method {method}")
            }
        }
    }
}
impl std::error::Error for PazError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}
#[derive(Debug)]
struct PazVolume {
    file: File,
    start: u64,
    len: u64,
}
impl PazVolume {
    fn end(&self) -> u64 {
        self.start.saturating_add(self.len)
    }
}
/// Read-only view of a PAZ archive that may be split across volumes.
///
/// `base.paz` plus the contiguous `base.pazA`..`base.pazZ` files form one
/// virtual file: offsets in the index are logical offsets into the concatenation
/// and a range is read volume by volume, only for the bytes requested. Probing
/// follows GARbro's rule and stops at the first missing suffix. Only `.paz` paths
/// are probed; anything else keeps the single-file behaviour.
#[derive(Debug)]
pub struct FileRangeSource {
    volumes: Mutex<Vec<PazVolume>>,
    len: u64,
    wrapper: Option<crate::paz_wrap::BlockRc4>,
}
impl FileRangeSource {
    pub fn open(path: &Path) -> Result<Self, PazError> {
        let mut volumes = Vec::new();
        let base = File::open(path)?;
        let base_len = base.metadata()?.len();
        let mut len = append_volume_len(0, base_len)?;
        volumes.push(PazVolume {
            file: base,
            start: 0,
            len: base_len,
        });
        for volume_path in volume_paths(path) {
            let file = match File::open(&volume_path) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                Err(error) => return Err(PazError::Io(error)),
            };
            let volume_len = file.metadata()?.len();
            let start = len;
            len = append_volume_len(len, volume_len)?;
            volumes.push(PazVolume {
                file,
                start,
                len: volume_len,
            });
        }
        Ok(Self {
            volumes: Mutex::new(volumes),
            len,
            wrapper: None,
        })
    }
    /// Title of the whole-file wrapper this source decodes, if any.
    pub fn wrapper_title(&self) -> Option<&'static str> {
        self.wrapper.as_ref().map(crate::paz_wrap::BlockRc4::title)
    }
    /// Detect a known whole-file wrapper by checking that the decoded first bytes form a
    /// plausible v1/v2 PAZ header while the raw bytes do not.
    fn detect_wrapper(&mut self) -> Result<(), PazError> {
        if self.len < PAZ_HEADER_LEN as u64 {
            return Ok(());
        }
        let raw = self.read_range(0, PAZ_HEADER_LEN)?;
        if plausible_v12_header(&raw, self.len) {
            return Ok(());
        }
        for &(title, password) in crate::paz_wrap::PASSWORDS {
            let cipher = crate::paz_wrap::BlockRc4::new(title, password);
            let mut decoded = raw.clone();
            cipher.apply(0, &mut decoded);
            if plausible_v12_header(&decoded, self.len) {
                log::info!("PAZ 外层整文件加密：{title}");
                self.wrapper = Some(cipher);
                return Ok(());
            }
        }
        Ok(())
    }
    pub fn len(&self) -> u64 {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn read_range(&self, offset: u64, length: usize) -> Result<Vec<u8>, PazError> {
        let length64 = length as u64;
        let end = offset
            .checked_add(length64)
            .filter(|end| *end <= self.len)
            .ok_or(PazError::RangeOutOfBounds {
                offset,
                length,
                file_len: self.len,
            })?;
        let mut bytes = vec![0; length];
        if length == 0 {
            return Ok(bytes);
        }
        let mut volumes = self
            .volumes
            .lock()
            .map_err(|_| PazError::Io(
                std::io::Error::other("PAZ file reader lock poisoned"),
            ))?;
        let mut position = offset;
        let mut written = 0usize;
        for volume in volumes.iter_mut() {
            if position >= end {
                break;
            }
            if position >= volume.end() {
                continue;
            }
            let skip = position - volume.start;
            let take = (end - position).min(volume.len - skip) as usize;
            volume.file.seek(SeekFrom::Start(skip))?;
            volume
                .file
                .read_exact(&mut bytes[written..written + take])?;
            written += take;
            position += take as u64;
        }
        if written != length {
            return Err(PazError::RangeOutOfBounds {
                offset,
                length,
                file_len: self.len,
            });
        }
        if let Some(wrapper) = &self.wrapper {
            wrapper.apply(offset, &mut bytes);
        }
        Ok(bytes)
    }
}
fn append_volume_len(total: u64, volume_len: u64) -> Result<u64, PazError> {
    total.checked_add(volume_len).ok_or_else(|| {
        PazError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "PAZ volume total length overflows u64",
        ))
    })
}
fn plausible_v12_header(raw: &[u8], file_len: u64) -> bool {
    raw.len() >= PAZ_HEADER_LEN
        && PazIndex::parse_header(raw, raw[35]).is_ok_and(|header| {
            !header.prefix.is_empty()
                && header.prefix.bytes().all(|b| b.is_ascii_graphic())
                && header.index_size <= 64 * 1024 * 1024
                && (PAZ_HEADER_LEN as u64 + u64::from(header.index_size)) < file_len
        })
}
/// Candidate volume paths `base.pazA`..`base.pazZ`, or none when `path` is not a
/// `.paz` file. Non-PAZ files must never pick up a similarly named volume.
fn volume_paths(path: &Path) -> Vec<PathBuf> {
    let is_paz = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("paz"));
    if !is_paz {
        return Vec::new();
    }
    ('A'..='Z')
        .map(|suffix| path.with_extension(format!("paz{suffix}")))
        .collect()
}
#[derive(Debug)]
pub struct PazArchive {
    pub prefix: String,
    pub xor_key: u8,
    pub entries: Vec<PazEntry>,
    source: FileRangeSource,
    slot: usize,
    rc4_material: Option<[u8; 256]>,
    key_set: PazKeySet,
}
impl PazArchive {
    /// A seekable decrypted view of a movie. Only the requested range is read;
    /// the archive and movie are never extracted or copied to another file.
    pub fn into_movie_reader(self, name: &str) -> Result<PazMovieReader, PazError> {
        let entry = self.find(name).cloned().ok_or_else(|| PazError::EntryNotFound(name.into()))?;
        let material = self.rc4_material.ok_or(PazError::BadIndex)?;
        entry_read_len(true, &entry, self.source.len())?;
        let cipher = if self.key_set == PazKeySet::Plain {
            MovieCipher::Stream(vec![0; 65536])
        } else if scheme_version(self.key_set) == 0 {
            let table = invert_v0_movie_table(&material).ok_or(PazError::BadIndex)?;
            MovieCipher::Substitution(table)
        } else {
            let mut header = self.source.read_range(entry.offset64(), (entry.size as usize).min(12))?;
            apply_file_xor(&mut header, self.xor_key);
            let stream = if is_plain_movie(&material, &header) {
                vec![0; 65536]
            } else {
                movie_key_stream_for(self.key_set, &material, &entry)
            };
            MovieCipher::Stream(stream)
        };
        Ok(PazMovieReader { source: self.source, offset: entry.offset64(), length: entry.size as u64, position: 0, xor_key: self.xor_key, cipher })
    }
    /// Detect the archive's XOR byte, format version (v0/v1/v2), and known key family
    /// by validating its decrypted index structure.
    /// Selection depends on archive structure, never a machine-specific path.
    pub fn open_auto(path: &Path, slot: usize, material: bool) -> Result<Self, PazError> {
        let mut source = FileRangeSource::open(path)?;
        source.detect_wrapper()?;
        let mut v12_prefix = None;
        if source.len() >= PAZ_HEADER_LEN as u64 {
            let raw = source.read_range(0, PAZ_HEADER_LEN)?;
            if plausible_v12_header(&raw, source.len()) {
                let header = PazIndex::parse_header(&raw, raw[35])?;
                let encrypted = source.read_range(PAZ_HEADER_LEN as u64, header.index_size as usize)?;
                let plain = (header.xor_key == 0).then_some(PazKeySet::Plain);
                let block_aligned = (header.index_size & 7) == 0;
                if block_aligned {
                    v12_prefix = Some(header.prefix.clone());
                }
                for key_set in plain.into_iter().chain(
                    [PazKeySet::Primary, PazKeySet::Alternate]
                        .into_iter()
                        .chain(
                            crate::paz_schemes::SCHEMES
                                .iter()
                                .enumerate()
                                .filter(|(_, s)| s.version > 0)
                                .map(|(i, _)| PazKeySet::Known(i)),
                        )
                        .filter(|_| block_aligned),
                ) {
                    let Ok(index) = PazIndex::parse_index_with_keys(header.clone(), &encrypted, slot, material, key_set) else { continue; };
                    let index_end = PAZ_HEADER_LEN as u64 + u64::from(header.index_size);
                    if index.entries.iter().any(|entry| {
                        entry.name.is_empty()
                            || index.entry_read_len(entry, source.len()).is_err()
                            || (key_set == PazKeySet::Plain
                                && (entry.name.bytes().any(|b| b < 0x20) || entry.offset64() < index_end))
                    }) {
                        continue;
                    }
                    return Ok(Self { prefix: index.prefix, xor_key: index.xor_key, entries: index.entries, source, slot, rc4_material: index.rc4_material, key_set });
                }
            }
        }
        // Try PAZ v0 (no 32-byte prefix; starts with u32le index_size whose MSB is xor_key).
        if source.len() > PAZ_V0_HEADER_LEN as u64 {
            let raw4 = source.read_range(0, PAZ_V0_HEADER_LEN)?;
            if let Ok(header) = PazIndex::parse_v0_header(&raw4) {
                if header.index_size <= 64 * 1024 * 1024
                    && (PAZ_V0_HEADER_LEN as u64 + u64::from(header.index_size)) < source.len()
                {
                    let encrypted = source.read_range(PAZ_V0_HEADER_LEN as u64, header.index_size as usize)?;
                    for (i, scheme) in crate::paz_schemes::SCHEMES.iter().enumerate() {
                        if scheme.version != 0 {
                            continue;
                        }
                        let key_set = PazKeySet::Known(i);
                        let Ok(index) = PazIndex::parse_index_with_keys(header.clone(), &encrypted, slot, material, key_set) else { continue; };
                        if material && index.rc4_material.as_ref().and_then(invert_v0_movie_table).is_none() {
                            continue;
                        }
                        if index.entries.iter().any(|entry| {
                            entry.name.is_empty()
                                || entry.name.bytes().any(|b| b < 0x20)
                                || index.entry_read_len(entry, source.len()).is_err()
                        }) {
                            continue;
                        }
                        return Ok(Self { prefix: index.prefix, xor_key: index.xor_key, entries: index.entries, source, slot, rc4_material: index.rc4_material, key_set });
                    }
                }
            }
        }
        if let Some(prefix) = v12_prefix {
            Err(PazError::UnsupportedScheme { prefix })
        } else {
            Err(PazError::BadIndex)
        }
    }
    pub fn version(&self) -> u8 {
        scheme_version(self.key_set)
    }
    pub fn open_main(path: &Path, slot: usize, xor_key: u8) -> Result<Self, PazError> {
        Self::open_inner(path, slot, xor_key, false)
    }
    pub fn open_main_with_material(
        path: &Path,
        slot: usize,
        xor_key: u8,
    ) -> Result<Self, PazError> {
        Self::open_inner(path, slot, xor_key, true)
    }
    fn open_inner(
        path: &Path,
        slot: usize,
        xor_key: u8,
        material: bool,
    ) -> Result<Self, PazError> {
        let source = FileRangeSource::open(path)?;
        let raw_header = source.read_range(0, PAZ_HEADER_LEN)?;
        let header = PazIndex::parse_header(&raw_header, xor_key)?;
        let raw_index = source
            .read_range(PAZ_HEADER_LEN as u64, header.index_size as usize)?;
        let index = PazIndex::parse_index(header, &raw_index, slot, material)?;
        Ok(Self {
            key_set: index.key_set,
            prefix: index.prefix,
            xor_key: index.xor_key,
            entries: index.entries,
            source,
            slot: index.slot,
            rc4_material: index.rc4_material,
        })
    }
    pub fn find(&self, name: &str) -> Option<&PazEntry> {
        find_entry(&self.entries, name)
    }
    pub fn read(&self, name: &str) -> Result<Vec<u8>, PazError> {
        let entry = self
            .find(name)
            .cloned()
            .ok_or_else(|| PazError::EntryNotFound(name.to_owned()))?;
        let length = entry_read_len(
            self.rc4_material.is_some(),
            &entry,
            self.source.len(),
        )?;
        let mut encrypted = self.source.read_range(entry.offset64(), length)?;
        decode_entry_impl(
            self.key_set,
            self.slot,
            self.xor_key,
            self.rc4_material.as_ref(),
            &entry,
            &mut encrypted,
        )
    }
    pub fn scheme_title(&self) -> &'static str {
        match self.key_set { PazKeySet::Known(i) => crate::paz_schemes::SCHEMES[i].title, PazKeySet::Plain => "unencrypted", _ => "eden*" }
    }
    /// Title of the whole-file wrapper around this archive, if any.
    pub fn wrapper_title(&self) -> Option<&'static str> {
        self.source.wrapper_title()
    }
    pub fn decode_resource(&self, name: &str, size: u32, kind: crate::resource::ResourceKind, data: &mut [u8]) {
        if self.find(name).is_some_and(|entry| entry.method == 0) {
            decode_resource_for(self.key_set, name, size, kind, data);
        }
    }
    pub fn group_name(slot: usize) -> &'static str {
        ARCHIVE_ORDER.get(slot).copied().unwrap_or("?")
    }
}
enum MovieCipher {
    Stream(Vec<u8>),
    Substitution([u8; 256]),
}
pub struct PazMovieReader {
    source: FileRangeSource,
    offset: u64,
    length: u64,
    position: u64,
    xor_key: u8,
    cipher: MovieCipher,
}
impl PazMovieReader { pub fn len(&self) -> u64 { self.length } }
impl Read for PazMovieReader {
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        let count = output.len().min(self.length.saturating_sub(self.position) as usize);
        if count == 0 { return Ok(0); }
        let bytes = self.source.read_range(self.offset + self.position, count).map_err(std::io::Error::other)?;
        match &self.cipher {
            MovieCipher::Stream(stream) => {
                for (i, (out, byte)) in output.iter_mut().zip(bytes).enumerate() {
                    *out = byte ^ self.xor_key ^ stream[((self.position + i as u64) & 0xffff) as usize];
                }
            }
            MovieCipher::Substitution(table) => {
                for (out, byte) in output.iter_mut().zip(bytes) {
                    *out = table[(byte ^ self.xor_key) as usize];
                }
            }
        }
        self.position += count as u64;
        Ok(count)
    }
}
impl Seek for PazMovieReader {
    fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
        let next = match position { SeekFrom::Start(p) => p as i128, SeekFrom::End(p) => self.length as i128 + p as i128, SeekFrom::Current(p) => self.position as i128 + p as i128 };
        if next < 0 || next > self.length as i128 { return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "movie seek outside archive entry")); }
        self.position = next as u64;
        Ok(self.position)
    }
}
fn movie_key_stream_for(set: PazKeySet, material: &[u8; 256], entry: &PazEntry) -> Vec<u8> {
    let password = match set { PazKeySet::Known(i) => crate::paz_schemes::SCHEMES[i].passwords[3], _ => "Uyiu4Ruy" };
    let text = format!("{} {:08X} {}", entry.name.to_ascii_lowercase(), entry.size, password);
    let text = text.as_bytes();
    let key: Vec<u8> = material.iter().enumerate().map(|(i, byte)| byte ^ text[i % text.len()]).collect();
    let mut stream = vec![0; 0x10000];
    crate::resource::rc4_xor(&key, &mut stream);
    stream
}
fn is_plain_movie(material: &[u8; 256], bytes: &[u8]) -> bool {
    material.iter().all(|byte| *byte == 0) && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"AVI ")
}

#[cfg(test)]
mod movie_reader_tests {
    use super::*;
    #[test]
    fn recognizes_unencrypted_repacked_avi_without_disabling_encrypted_movies() {
        let avi=b"RIFF\x10\0\0\0AVI ";
        assert!(is_plain_movie(&[0;256],avi));
        assert!(!is_plain_movie(&[1;256],avi));
        assert!(!is_plain_movie(&[0;256],b"not an AVI"));
    }
    #[test]
    fn seeks_across_stream_period_without_reading_outside_entry() {
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path=std::env::temp_dir().join(format!("minori-movie-{}-{nonce}.bin",std::process::id()));
        let length=65540u64;
        std::fs::write(&path,vec![0xaa;length as usize+17]).unwrap();
        {
            let stream:Vec<u8>=(0..65536).map(|i|(i%251) as u8).collect();
            let mut reader=PazMovieReader{source:FileRangeSource::open(&path).unwrap(),offset:17,length,position:0,xor_key:0xaa,cipher:MovieCipher::Stream(stream)};
            reader.seek(SeekFrom::Start(65535)).unwrap();
            let mut bytes=[0;4];reader.read_exact(&mut bytes).unwrap();
            assert_eq!(bytes,[(65535%251) as u8,0,1,2]);
            reader.seek(SeekFrom::End(-1)).unwrap();
            let mut tail=[0;8];assert_eq!(reader.read(&mut tail).unwrap(),1);
            assert_eq!(reader.read(&mut tail).unwrap(),0);
            assert!(reader.seek(SeekFrom::Start(length+1)).is_err());
            assert!(reader.seek(SeekFrom::End(-(length as i64)-1)).is_err());
        }
        std::fs::remove_file(path).unwrap();
    }
}
#[cfg(test)]
mod volume_tests {
    use super::*;
    use std::path::PathBuf;
    fn temp_dir(tag: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "minori-paz-vol-{tag}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
    fn out_of_bounds(result: Result<Vec<u8>, PazError>) -> bool {
        matches!(result, Err(PazError::RangeOutOfBounds { .. }))
    }
    #[test]
    fn reads_across_a_single_volume_boundary() {
        let dir = temp_dir("single");
        let base = write(&dir, "base.paz", b"abcd");
        write(&dir, "base.pazA", b"efgh");
        {
            let source = FileRangeSource::open(&base).unwrap();
            assert_eq!(source.len(), 8);
            assert!(!source.is_empty());
            assert_eq!(source.read_range(0, 8).unwrap(), b"abcdefgh");
            assert_eq!(source.read_range(4, 4).unwrap(), b"efgh");
            assert_eq!(source.read_range(3, 3).unwrap(), b"def");
            assert_eq!(source.read_range(2, 2).unwrap(), b"cd");
            assert_eq!(source.read_range(0, 0).unwrap(), Vec::<u8>::new());
            assert_eq!(source.read_range(8, 0).unwrap(), Vec::<u8>::new());
            assert_eq!(source.read_range(7, 1).unwrap(), b"h");
            assert!(out_of_bounds(source.read_range(7, 2)));
            assert!(out_of_bounds(source.read_range(8, 1)));
            assert!(out_of_bounds(source.read_range(u64::MAX, 2)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn reads_across_many_volumes_and_stops_at_last_present() {
        let dir = temp_dir("many");
        let base = write(&dir, "base.paz", b"abc");
        write(&dir, "base.pazA", b"def");
        write(&dir, "base.pazB", b"ghi");
        write(&dir, "base.pazC", b"jkl");
        {
            let source = FileRangeSource::open(&base).unwrap();
            assert_eq!(source.len(), 12);
            assert_eq!(source.read_range(0, 12).unwrap(), b"abcdefghijkl");
            assert_eq!(source.read_range(2, 8).unwrap(), b"cdefghij");
            assert_eq!(source.read_range(5, 1).unwrap(), b"f");
            assert_eq!(source.read_range(9, 3).unwrap(), b"jkl");
            assert_eq!(source.read_range(11, 1).unwrap(), b"l");
            assert!(out_of_bounds(source.read_range(11, 2)));
            assert!(out_of_bounds(source.read_range(12, 1)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn missing_middle_volume_truncates_the_virtual_file() {
        let dir = temp_dir("gap");
        let base = write(&dir, "base.paz", b"abcd");
        write(&dir, "base.pazA", b"efgh");
        write(&dir, "base.pazC", b"ijkl");
        {
            let source = FileRangeSource::open(&base).unwrap();
            assert_eq!(source.len(), 8);
            assert_eq!(source.read_range(0, 8).unwrap(), b"abcdefgh");
            assert_eq!(source.read_range(6, 2).unwrap(), b"gh");
            assert!(out_of_bounds(source.read_range(8, 1)));
            assert!(out_of_bounds(source.read_range(6, 4)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn empty_base_volume_still_concatenates_following_volumes() {
        let dir = temp_dir("emptybase");
        let base = write(&dir, "base.paz", b"");
        write(&dir, "base.pazA", b"xy");
        {
            let source = FileRangeSource::open(&base).unwrap();
            assert_eq!(source.len(), 2);
            assert_eq!(source.read_range(0, 2).unwrap(), b"xy");
            assert!(out_of_bounds(source.read_range(2, 1)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn non_paz_file_does_not_probe_volumes() {
        let dir = temp_dir("nonpaz");
        let base = write(&dir, "data.bin", b"abcd");
        write(&dir, "data.binA", b"efgh");
        write(&dir, "data.pazA", b"ijkl");
        {
            let source = FileRangeSource::open(&base).unwrap();
            assert_eq!(source.len(), 4);
            assert_eq!(source.read_range(0, 4).unwrap(), b"abcd");
            assert!(out_of_bounds(source.read_range(0, 5)));
            assert!(out_of_bounds(source.read_range(4, 1)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn movie_reader_reads_across_a_volume_boundary() {
        let dir = temp_dir("movie");
        let base = write(&dir, "base.paz", &[1, 2, 3, 4]);
        write(&dir, "base.pazA", &[5, 6, 7, 8]);
        {
            let mut reader = PazMovieReader {
                source: FileRangeSource::open(&base).unwrap(),
                offset: 2,
                length: 5,
                position: 0,
                xor_key: 0,
                cipher: MovieCipher::Stream(vec![0; 65536]),
            };
            assert_eq!(reader.len(), 5);
            let mut head = [0u8; 5];
            reader.read_exact(&mut head).unwrap();
            assert_eq!(head, [3, 4, 5, 6, 7]);
            let mut none = [0u8; 1];
            assert_eq!(reader.read(&mut none).unwrap(), 0);
            reader.seek(SeekFrom::Start(3)).unwrap();
            let mut tail = [0u8; 2];
            reader.read_exact(&mut tail).unwrap();
            assert_eq!(tail, [6, 7]);
            reader.seek(SeekFrom::End(-1)).unwrap();
            let mut last = [0u8; 2];
            assert_eq!(reader.read(&mut last).unwrap(), 1);
            assert_eq!(last[0], 7);
            assert!(reader.seek(SeekFrom::Start(6)).is_err());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
fn entry_name_eq(left: &str, right: &str) -> bool {
    fn canonical(byte: u8) -> u8 {
        match byte {
            b'\\' => b'/',
            other => other.to_ascii_lowercase(),
        }
    }
    let mut left = left.bytes().map(canonical);
    let mut right = right.bytes().map(canonical);
    loop {
        match (left.next(), right.next()) {
            (None, None) => return true,
            (Some(a), Some(b)) if a == b => continue,
            _ => return false,
        }
    }
}
fn find_entry<'a>(entries: &'a [PazEntry], name: &str) -> Option<&'a PazEntry> {
    entries.iter().find(|entry| entry_name_eq(&entry.name, name))
}
fn entry_read_len(
    mov: bool,
    entry: &PazEntry,
    file_len: u64,
) -> Result<usize, PazError> {
    let offset = entry.offset64();
    if offset >= file_len {
        return Err(PazError::RangeOutOfBounds {
            offset,
            length: 0,
            file_len,
        });
    }
    let length64 = if mov {
        u64::from(entry.size)
    } else if entry.aligned >= 8 {
        u64::from(entry.aligned)
    } else {
        file_len - offset
    };
    let length = usize::try_from(length64)
        .map_err(|_| PazError::InvalidEntry {
            name: entry.name.clone(),
            reason: "entry range cannot fit in memory".into(),
        })?;
    offset
        .checked_add(length64)
        .filter(|end| *end <= file_len)
        .ok_or(PazError::RangeOutOfBounds {
            offset,
            length,
            file_len,
        })?;
    Ok(length)
}
fn apply_file_xor(bytes: &mut [u8], xor_key: u8) {
    for byte in bytes {
        *byte ^= xor_key;
    }
}
fn decode_entry_impl(
    key_set: PazKeySet,
    slot: usize,
    xor_key: u8,
    rc4_material: Option<&[u8; 256]>,
    entry: &PazEntry,
    encrypted: &mut [u8],
) -> Result<Vec<u8>, PazError> {
    apply_file_xor(encrypted, xor_key);
    if key_set == PazKeySet::Plain && rc4_material.is_some() {
        return take_logical_size(entry, encrypted);
    }
    if let Some(material) = rc4_material {
        if scheme_version(key_set) == 0 {
            let table = invert_v0_movie_table(material).ok_or(PazError::BadIndex)?;
            for byte in encrypted.iter_mut() {
                *byte = table[*byte as usize];
            }
            return take_logical_size(entry, encrypted);
        }
        if is_plain_movie(material, encrypted) { return take_logical_size(entry, encrypted); }
        if encrypted.len() != entry.size as usize {
            return Err(
                invalid_length(entry, "mov", encrypted.len(), entry.size as usize),
            );
        }
        let key_stream = movie_key_stream_for(key_set, material, entry);
        for (index, byte) in encrypted.iter_mut().enumerate() {
            *byte ^= key_stream[index & 0xffff];
        }
        return Ok(encrypted.to_vec());
    }
    if entry.aligned >= 8 && encrypted.len() != entry.aligned as usize {
        return Err(
            invalid_length(entry, "Blowfish", encrypted.len(), entry.aligned as usize),
        );
    }
    if key_set != PazKeySet::Plain {
        Blowfish::new(&archive_key(key_set, slot, true)).decrypt(encrypted);
    }
    match entry.method {
        0 => take_logical_size(entry, encrypted),
        1 => {
            let stored = entry.stored as usize;
            let compressed = encrypted
                .get(..stored)
                .ok_or_else(|| PazError::InvalidEntry {
                    name: entry.name.clone(),
                    reason: format!("stored size {stored} exceeds decrypted range"),
                })?;
            let mut decoded = Vec::new();
            ZlibDecoder::new(compressed)
                .read_to_end(&mut decoded)
                .map_err(|error| PazError::InvalidEntry {
                    name: entry.name.clone(),
                    reason: format!("method=1 zlib inflate failed: {error}"),
                })?;
            take_logical_size(entry, &decoded)
        }
        method => {
            Err(PazError::UnsupportedMethod {
                name: entry.name.clone(),
                method,
            })
        }
    }
}
fn invalid_length(
    entry: &PazEntry,
    kind: &str,
    actual: usize,
    expected: usize,
) -> PazError {
    PazError::InvalidEntry {
        name: entry.name.clone(),
        reason: format!("truncated {kind} entry: received {actual}, expected {expected}"),
    }
}
fn take_logical_size(entry: &PazEntry, bytes: &[u8]) -> Result<Vec<u8>, PazError> {
    let logical = entry.size as usize;
    bytes
        .get(..logical)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| PazError::InvalidEntry {
            name: entry.name.clone(),
            reason: format!(
                "decoded size {} is shorter than logical size {logical}", bytes.len()
            ),
        })
}


fn decode_resource_for(set: PazKeySet, name: &str, size: u32, kind: crate::resource::ResourceKind, data: &mut [u8]) {
    if set == PazKeySet::Plain { return; }
    let PazKeySet::Known(i) = set else { crate::resource::decode(name, size, kind, data); return; };
    let scheme = &crate::paz_schemes::SCHEMES[i];
    let password = scheme.passwords[match kind { crate::resource::ResourceKind::Script => 0, crate::resource::ResourceKind::Image => 1, crate::resource::ResourceKind::Audio => 2 }];
    if password.is_empty() { return; }
    let key = crate::resource::key_bytes(name, size, password);
    let skip = if scheme.version >= 2 { (crc32(&key) >> 12) as usize & 255 } else { 0 };
    crate::resource::rc4_xor_skip(&key, skip, data);
}
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes { crc ^= u32::from(*byte); for _ in 0..8 { crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1)); } }
    !crc
}

#[cfg(test)]
mod scheme_tests {
    // Every byte used here is synthesised by the test; no game resource is involved.
    use super::*;
    use crate::resource::{rc4_xor, rc4_xor_skip, ResourceKind};
    const XOR_KEY: u8 = 0x87;
    const PREFIX: &str = "future_minori";
    const NAME: &str = "synthetic.sc";
    fn scheme_index(title: &str) -> usize {
        crate::paz_schemes::SCHEMES
            .iter()
            .position(|scheme| scheme.title == title)
            .unwrap_or_else(|| panic!("{title} is missing from paz_schemes::SCHEMES"))
    }
    fn padded(body: &[u8]) -> Vec<u8> {
        let mut bytes = body.to_vec();
        while bytes.len() % 8 != 0 {
            bytes.push(0);
        }
        bytes
    }
    fn temp_dir(tag: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "minori-paz-scheme-{tag}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    /// One-entry archive: XOR'd header, XOR(Blowfish(index)), XOR(Blowfish(RC4-skipped body)).
    /// The file XOR byte is applied to every section exactly as the reader expects.
    fn build_archive(
        dir: &Path,
        tag: &str,
        index_key: &[u8; 32],
        data_key: &[u8; 32],
        body_plain: &[u8],
        script_skip: usize,
        script_password: &str,
    ) -> PathBuf {
        let body = padded(body_plain);
        let size = body.len() as u32;
        let mut stored = body.clone();
        let key = format!("{} {:08X} {}", NAME, size, script_password);
        rc4_xor_skip(key.as_bytes(), script_skip, &mut stored);
        Blowfish::new(data_key).encrypt(&mut stored);
        apply_file_xor(&mut stored, XOR_KEY);
        let mut index_size = 4 + NAME.len() + 1 + 24;
        index_size += (8 - index_size % 8) % 8;
        let offset = (PAZ_HEADER_LEN + index_size) as u32;
        let mut index = Vec::with_capacity(index_size);
        index.extend_from_slice(&1u32.to_le_bytes());
        index.extend_from_slice(NAME.as_bytes());
        index.push(0);
        for field in [offset, 0u32, size, size, size, 0] {
            index.extend_from_slice(&field.to_le_bytes());
        }
        index.resize(index_size, 0);
        Blowfish::new(index_key).encrypt(&mut index);
        apply_file_xor(&mut index, XOR_KEY);
        let mut header = [0u8; PAZ_HEADER_LEN];
        header[..PREFIX.len()].copy_from_slice(PREFIX.as_bytes());
        header[32..36].copy_from_slice(&(index_size as u32).to_le_bytes());
        apply_file_xor(&mut header, XOR_KEY);
        let mut file = header.to_vec();
        file.extend_from_slice(&index);
        file.extend_from_slice(&stored);
        let path = dir.join(format!("{tag}.paz"));
        std::fs::write(&path, &file).unwrap();
        path
    }
    #[test]
    fn recorded_scheme_opens_and_restores_a_synthetic_script() {
        let scheme = &crate::paz_schemes::SCHEMES[scheme_index("Natsuzora no Perseus")];
        let keys = scheme.keys[0];
        let plain = b"ReMinori synthetic .sc payload";
        let size = padded(plain).len() as u32;
        let resource = format!("{} {:08X} {}", NAME, size, scheme.passwords[0]);
        let skip = (crc32(resource.as_bytes()) >> 12) as usize & 255;
        let dir = temp_dir("known");
        let path = build_archive(&dir, "future_main", &keys.0, &keys.1, plain, skip, scheme.passwords[0]);
        {
            let archive = PazArchive::open_auto(&path, 0, false)
                .expect("the scheme index key should open the synthetic archive");
            assert_eq!(archive.scheme_title(), "Natsuzora no Perseus");
            assert_eq!(archive.prefix, PREFIX);
            assert_eq!(archive.xor_key, XOR_KEY);
            let entry = archive.find(NAME).cloned().expect("synthetic.sc entry");
            let mut data = archive.read(NAME).expect("synthetic script body");
            assert_eq!(data.len(), entry.size as usize);
            archive.decode_resource(NAME, entry.size, ResourceKind::Script, &mut data);
            assert_eq!(data, padded(plain));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// 先行篇是 v1：资源不做 v2 的 RC4 跳过；中日两版 exe 的表相同，只收一条方案。
    #[test]
    fn supipara_prologue_scheme_reads_v1_scripts_without_shadowing_the_chapters() {
        let scheme = &crate::paz_schemes::SCHEMES[scheme_index("Supipara - NICE TO MEET YOU! (sppl_nice)")];
        assert_eq!(scheme.version, 1);
        let chapters = &crate::paz_schemes::SCHEMES[scheme_index("Supipara - Chapter 01/02 (sppl_en)")];
        assert_ne!(scheme.keys, chapters.keys);
        let plain = b".chain synthetic.sc\r\n.end\r\n";
        let dir = temp_dir("prologue");
        let path = build_archive(&dir, "scr", &scheme.keys[0].0, &scheme.keys[0].1, plain, 0, scheme.passwords[0]);
        {
            let archive = PazArchive::open_auto(&path, 0, false).unwrap();
            assert_eq!(archive.scheme_title(), scheme.title);
            let mut data = archive.read(NAME).unwrap();
            let size = data.len() as u32;
            archive.decode_resource(NAME, size, ResourceKind::Script, &mut data);
            assert_eq!(data, padded(plain));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// 口令顺序为脚本、图片、音频、影片；图片与音频写反时脚本照常能读，标题却会变黑。
    #[test]
    fn supipara_prologue_image_and_audio_passwords_are_not_swapped() {
        let scheme = &crate::paz_schemes::SCHEMES[scheme_index("Supipara - NICE TO MEET YOU! (sppl_nice)")];
        assert_eq!(&scheme.passwords[1..3], &["UVNg0wWr", "Xie30Nfd"]);
    }
    #[test]
    fn archive_no_recorded_key_decrypts_is_rejected_without_panicking() {
        let foreign = [0x5a; 32];
        let dir = temp_dir("unknown");
        let path = build_archive(&dir, "future_main", &foreign, &foreign, b"synthetic body", 0, "unrecorded");
        let result = PazArchive::open_auto(&path, 0, false);
        assert!(result.is_err(), "an index no recorded key decrypts must be rejected");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xcbf43926);
        assert_eq!(crc32(b""), 0);
    }
    #[test]
    fn rc4_skip_advances_the_keystream_by_the_skipped_bytes() {
        let mut cipher = b"Plaintext".to_vec();
        rc4_xor(b"Key", &mut cipher);
        assert_eq!(cipher, [0xbb, 0xf3, 0x16, 0xe8, 0xd9, 0x40, 0xaf, 0x0a, 0xd3]);
        let mut recovered = cipher.clone();
        rc4_xor(b"Key", &mut recovered);
        assert_eq!(recovered, b"Plaintext");
        // Encrypting zeros yields the raw keystream, which the skip is compared against.
        let mut oracle = [0u8; 16];
        rc4_xor(b"Key", &mut oracle);
        for skip in [0usize, 1, 3, 5, 7] {
            let mut data = [0u8; 9];
            rc4_xor_skip(b"Key", skip, &mut data);
            assert_eq!(data[..], oracle[skip..skip + 9], "skip {skip} did not shift the keystream");
        }
    }
    #[test]
    fn v0_archive_opens_data_zlib_and_substitution_movies() {
        use flate2::{write::ZlibEncoder, Compression};
        use std::io::Write;
        let idx = scheme_index("Haru no Ashioto");
        let scheme = &crate::paz_schemes::SCHEMES[idx];
        assert_eq!(scheme.version, 0);
        let dir = temp_dir("v0");

        // 1. v0 script archive (uncompressed + zlib compressed, non-zero XOR)
        let xor_key = 0x3cu8;
        let raw_plain = b".stage * synthetic.png 0 0\r\n.end\r\n";
        let mut raw_enc = padded(raw_plain);
        Blowfish::new(&scheme.keys[0].1).encrypt(&mut raw_enc);
        apply_file_xor(&mut raw_enc, xor_key);

        let z_plain = b"synthetic compressed v0 payload repeated repeated repeated";
        let mut z_enc = ZlibEncoder::new(Vec::new(), Compression::default());
        z_enc.write_all(z_plain).unwrap();
        let z_stored = z_enc.finish().unwrap();
        let mut z_aligned = padded(&z_stored);
        Blowfish::new(&scheme.keys[0].1).encrypt(&mut z_aligned);
        apply_file_xor(&mut z_aligned, xor_key);

        let n1 = "main.sc";
        let n2 = "pack.sc";
        let mut idx_size = 4 + (n1.len() + 1 + 24) + (n2.len() + 1 + 24);
        idx_size += (8 - idx_size % 8) % 8;
        let off1 = (PAZ_V0_HEADER_LEN + idx_size) as u32;
        let off2 = off1 + raw_enc.len() as u32;
        let mut index = Vec::with_capacity(idx_size);
        index.extend_from_slice(&2u32.to_le_bytes());
        for (name, off, size, stored, aligned, method) in [
            (n1, off1, raw_plain.len() as u32, raw_plain.len() as u32, raw_enc.len() as u32, 0u32),
            (n2, off2, z_plain.len() as u32, z_stored.len() as u32, z_aligned.len() as u32, 1u32),
        ] {
            index.extend_from_slice(name.as_bytes());
            index.push(0);
            for field in [off, 0u32, size, stored, aligned, method] {
                index.extend_from_slice(&field.to_le_bytes());
            }
        }
        index.resize(idx_size, 0);
        Blowfish::new(&scheme.keys[0].0).encrypt(&mut index);
        apply_file_xor(&mut index, xor_key);
        let mut hdr = (idx_size as u32).to_le_bytes();
        apply_file_xor(&mut hdr, xor_key);
        let mut file = hdr.to_vec();
        file.extend_from_slice(&index);
        file.extend_from_slice(&raw_enc);
        file.extend_from_slice(&z_aligned);
        let scr_path = dir.join("scr.paz");
        std::fs::write(&scr_path, &file).unwrap();

        {
            let arc = PazArchive::open_auto(&scr_path, 0, false).expect("v0 scr.paz should open");
            assert_eq!(arc.version(), 0);
            assert_eq!(arc.scheme_title(), "Haru no Ashioto");
            assert!(arc.prefix.is_empty());
            assert_eq!(arc.xor_key, xor_key);
            let mut got1 = arc.read(n1).unwrap();
            arc.decode_resource(n1, got1.len() as u32, ResourceKind::Script, &mut got1);
            assert_eq!(got1, raw_plain);
            let got2 = arc.read(n2).unwrap();
            assert_eq!(got2, z_plain);
        }

        // 2. v0 movie archive with 256-byte substitution table (XOR 0)
        let mut video_key = [0u8; 256];
        for i in 0..256 {
            video_key[i] = ((i * 7 + 13) & 0xff) as u8; // gcd(7, 256) == 1 -> bijection
        }
        let mov_plain = b"RIFF\x18\0\0\0AVI synthetic v0 movie";
        let mov_enc: Vec<u8> = mov_plain.iter().map(|&b| video_key[b as usize]).collect();
        let mn = "op.avi";
        let mut midx_size = 4 + 256 + (mn.len() + 1 + 24);
        midx_size += (8 - midx_size % 8) % 8;
        let moff = (PAZ_V0_HEADER_LEN + midx_size) as u32;
        let mut mindex = Vec::with_capacity(midx_size);
        mindex.extend_from_slice(&1u32.to_le_bytes());
        mindex.extend_from_slice(&video_key);
        mindex.extend_from_slice(mn.as_bytes());
        mindex.push(0);
        for field in [moff, 0u32, mov_plain.len() as u32, mov_plain.len() as u32, mov_plain.len() as u32, 0u32] {
            mindex.extend_from_slice(&field.to_le_bytes());
        }
        mindex.resize(midx_size, 0);
        Blowfish::new(&scheme.keys[7].0).encrypt(&mut mindex);
        let mut mfile = (midx_size as u32).to_le_bytes().to_vec();
        mfile.extend_from_slice(&mindex);
        mfile.extend_from_slice(&mov_enc);
        let mov_path = dir.join("mov.paz");
        std::fs::write(&mov_path, &mfile).unwrap();

        {
            let marc = PazArchive::open_auto(&mov_path, 9, true).expect("v0 mov.paz should open");
            assert_eq!(marc.version(), 0);
            assert_eq!(marc.read(mn).unwrap(), mov_plain);
            let mut reader = marc.into_movie_reader(mn).unwrap();
            let mut out = vec![0u8; mov_plain.len()];
            reader.read_exact(&mut out).unwrap();
            assert_eq!(out, mov_plain);
            reader.seek(SeekFrom::Start(8)).unwrap();
            let mut slice = [0u8; 4];
            reader.read_exact(&mut slice).unwrap();
            assert_eq!(&slice, b"AVI ");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod plain_tests {
    // Synthetic archives only: a repacked "plain" PAZ (nothing encrypted) and the same file
    // inside the whole-file block RC4 wrapper some translation patches use.
    use super::*;
    use crate::resource::ResourceKind;

    fn plain_archive(entries: &[(&str, &[u8])], material: bool) -> Vec<u8> {
        let mut index = Vec::new();
        index.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        if material {
            index.extend_from_slice(&[0u8; 256]);
        }
        let names_len: usize = entries.iter().map(|(name, _)| name.len() + 1 + 24).sum();
        // The repacking tool pads the index to a multiple of 8; the reader must not require it.
        let index_size = index.len() + names_len + 3;
        let mut offset = (PAZ_HEADER_LEN + index_size) as u32;
        let mut body = Vec::new();
        for (name, data) in entries {
            index.extend_from_slice(name.as_bytes());
            index.push(0);
            let size = data.len() as u32;
            for field in [offset, 0, size, size, size, 0] {
                index.extend_from_slice(&field.to_le_bytes());
            }
            body.extend_from_slice(data);
            offset += size;
        }
        index.resize(index_size, 0);
        let mut file = vec![0u8; PAZ_HEADER_LEN];
        file[..9].copy_from_slice(b"synthetic");
        file[32..36].copy_from_slice(&(index_size as u32).to_le_bytes());
        file.extend_from_slice(&index);
        file.extend_from_slice(&body);
        file
    }

    fn write_temp(tag: &str, bytes: &[u8]) -> PathBuf {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("minori-plain-{tag}-{}-{nonce}.paz", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn plain_archive_reads_raw_entries_without_resource_decoding() {
        let script = "synthetic GBK-free script body".as_bytes();
        let path = write_temp("raw", &plain_archive(&[("a.sc", script), ("b.png", b"\x89PNG....")], false));
        {
            let archive = PazArchive::open_auto(&path, 0, false).expect("plain archive opens");
            assert_eq!(archive.scheme_title(), "unencrypted");
            assert_eq!(archive.wrapper_title(), None);
            assert_eq!(archive.prefix, "synthetic");
            let mut data = archive.read("A.SC").unwrap();
            archive.decode_resource("a.sc", script.len() as u32, ResourceKind::Script, &mut data);
            assert_eq!(data, script);
            assert_eq!(archive.read("b.png").unwrap(), b"\x89PNG....");
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn wrapped_plain_archive_is_detected_and_seekable() {
        let big: Vec<u8> = (0..20_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let mut file = plain_archive(&[("first.ogg", b"OggS-synthetic"), ("big.png", &big)], false);
        let (title, password) = crate::paz_wrap::PASSWORDS[0];
        crate::paz_wrap::BlockRc4::new(title, password).apply(0, &mut file);
        let path = write_temp("wrapped", &file);
        {
            let archive = PazArchive::open_auto(&path, 5, false).expect("wrapped archive opens");
            assert_eq!(archive.wrapper_title(), Some(title));
            assert_eq!(archive.scheme_title(), "unencrypted");
            assert_eq!(archive.read("first.ogg").unwrap(), b"OggS-synthetic");
            assert_eq!(archive.read("big.png").unwrap(), big);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn plain_movie_archive_streams_raw_bytes() {
        let avi = b"RIFF\x10\0\0\0AVI synthetic movie bytes";
        let path = write_temp("movie", &plain_archive(&[("Intro.avi", avi)], true));
        {
            let archive = PazArchive::open_auto(&path, 9, true).expect("plain movie archive opens");
            assert_eq!(archive.read("intro.avi").unwrap(), avi);
            let mut reader = PazArchive::open_auto(&path, 9, true).unwrap().into_movie_reader("intro.avi").unwrap();
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes, avi);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn garbage_is_not_mistaken_for_a_wrapped_archive() {
        let path = write_temp("garbage", &[0x5au8; 4096]);
        assert!(PazArchive::open_auto(&path, 0, false).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
