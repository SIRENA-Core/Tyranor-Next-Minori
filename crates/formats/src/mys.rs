//! Molebox STELPACK (`.mys`) archive, read-only: a port of the reference parser.
//!
//! Algorithm reference: Project-Shinkirou/ShinkiEMU, commit 94f5a10,
//! `Metadata/patches/common/molebox.luau` (`M.open`, `M.read_member`). The cipher and
//! the loader LZ live in [`crate::molebox_codec`]; this module only parses structure
//! and reads blocks, seeking to each block instead of unpacking the archive.
//!
//! `CRC-16/IBM` here is the CRC catalogue's CRC-16/ARC: polynomial 0x8005 reflected
//! (0xA001), initial value 0, no final xor, check value 0xBB3D for `123456789`
//! (https://reveng.sourceforge.io/crc-catalogue/16.htm#crc.cat.crc-16-arc).
//!
//! Names are matched the way the reference does: MD5 over the UTF-16LE bytes of the
//! ASCII-uppercased path. A non-ASCII name is rejected instead of being unicode
//! folded, because the reference only ever matches the caller's exact path bytes.
//! No key material is stored here: `open` takes the recovered seed and substitution
//! table.
use crate::molebox_codec::decode;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Mutex;
/// Decrypted header bytes at the header pointer.
const HEADER_LEN: usize = 48;
/// Frame of reference: the index may not exceed this many bytes.
const MAX_INDEX: usize = 16 * 1024 * 1024;
/// Members in one package.
const MAX_MEMBERS: usize = 65536;
/// Decoded bytes of one member.
const MAX_MEMBER: u64 = 64 * 1024 * 1024;
/// Logical bytes per stored block.
const BLOCK_SIZE: u64 = 49152;
/// Common node header: fields up to the block descriptor table.
const NODE_LEN: u64 = 52;
/// One block descriptor: coded, decoded, flags, crc16, relative offset.
const DESCRIPTOR_LEN: u64 = 12;
/// Block descriptor flags: compressed and encrypted.
const BLOCK_COMPRESSED: u16 = 2;
const BLOCK_ENCRYPTED: u16 = 4;
/// Only these descriptor flag bits are defined by the reference.
const BLOCK_FLAG_MASK: u16 = 0xfff9;

#[derive(Debug)]
pub struct MysArchive {
    file: Mutex<File>,
    seed: [u8; 16],
    substitution: [u8; 256],
    members: Vec<Member>,
    by_identity: HashMap<[u8; 16], usize>,
}

#[derive(Debug)]
struct Member {
    size: u64,
    blocks: Vec<Block>,
}

#[derive(Debug)]
struct Block {
    offset: u64,
    coded: u32,
    decoded: u32,
    flags: u16,
    crc16: u16,
}

/// Parses the STELPACK index of `path`; block payloads are read on demand.
pub fn open(path: &Path, seed: [u8; 16], substitution: [u8; 256]) -> anyhow::Result<MysArchive> {
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    let mut pointer = [0u8; 4];
    read_at(&mut file, 0, &mut pointer)?;
    let header_offset = u64::from(u32::from_le_bytes(pointer));
    match header_offset.checked_add(HEADER_LEN as u64) {
        Some(end) if end <= file_len => {}
        _ => anyhow::bail!("MYS 头指针 {header_offset:#x} 超出文件"),
    }
    let mut raw_header = [0u8; HEADER_LEN];
    read_at(&mut file, header_offset, &mut raw_header)?;
    let header = decode(&raw_header, &seed, &substitution, true);
    if header.get(40..48) != Some(&b"STELPACK"[..]) {
        anyhow::bail!("MYS 不是 CBC STELPACK 归档");
    }
    let index_length = u32_at(&header, 4)? as usize;
    if index_length < 52 || index_length > MAX_INDEX {
        anyhow::bail!("MYS 索引长度 {index_length} 超出 52..={MAX_INDEX}");
    }
    let index_offset = match header_offset.checked_sub(index_length as u64) {
        Some(offset) => offset,
        None => anyhow::bail!("MYS 索引长度 {index_length} 超过头指针 {header_offset:#x}"),
    };
    let mut raw_index = vec![0u8; index_length];
    read_at(&mut file, index_offset, &mut raw_index)?;
    let index = decode(&raw_index, &seed, &substitution, true);
    if crc32fast::hash(&index) != u32_at(&header, 16)? {
        anyhow::bail!("MYS 索引 CRC32 不匹配");
    }
    let base = match header_offset.checked_sub(u64::from(u32_at(&header, 12)?)) {
        Some(base) if base <= file_len => base,
        _ => anyhow::bail!("MYS 数据基址超出文件"),
    };
    let root_offset = u64::from(u32_at(&header, 8)?);
    let reader = IndexReader { bytes: &index };
    reader.slice(root_offset, NODE_LEN)?;
    if reader.u32(root_offset + 40)? != 0x8000_0000 {
        anyhow::bail!("MYS 根节点不是目录布局");
    }
    let count = reader.u32(root_offset + 48)? as usize;
    if count > MAX_MEMBERS {
        anyhow::bail!("MYS 成员数 {count} 超过 {MAX_MEMBERS}");
    }
    reader.slice(root_offset + NODE_LEN, count as u64 * 4)?;
    let lookup = u64::from(u32_at(&header, 20)?);
    let lookup_count = u32_at(&header, 24)? as usize;
    reader.slice(lookup, lookup_count as u64 * 4)?;
    if lookup_count != count {
        anyhow::bail!("MYS 根节点数与 lookup 数不一致");
    }
    let mut members = Vec::with_capacity(count);
    let mut by_identity = HashMap::with_capacity(count);
    let mut node_offsets = HashSet::with_capacity(count);
    for position in 0..count {
        let node_offset = reader.u32(root_offset + NODE_LEN + position as u64 * 4)?;
        let node = u64::from(node_offset);
        reader.slice(node, NODE_LEN)?;
        if !node_offsets.insert(node_offset) {
            anyhow::bail!("MYS 根节点重复 {node_offset:#x}");
        }
        let flags = reader.u32(node + 40)?;
        let logical = u64::from(reader.u32(node + 44)?);
        let blocks = u64::from(reader.u32(node + 48)?);
        if flags != 7 || reader.u32(node + 8)? != 0 || reader.u32(node + 12)? != 0 {
            anyhow::bail!("MYS 成员 {position} 不是剥名文件布局");
        }
        if blocks != (logical + BLOCK_SIZE - 1) / BLOCK_SIZE {
            anyhow::bail!("MYS 成员 {position} 块数与逻辑大小不符");
        }
        if logical > MAX_MEMBER {
            anyhow::bail!("MYS 成员 {position} 逻辑大小 {logical} 超过 {MAX_MEMBER}");
        }
        reader.slice(node + NODE_LEN, blocks * DESCRIPTOR_LEN)?;
        let mut identity = [0u8; 16];
        identity.copy_from_slice(reader.slice(node + 20, 16)?);
        if by_identity.contains_key(&identity) {
            anyhow::bail!("MYS 路径标识重复");
        }
        let mut descriptors = Vec::with_capacity(blocks as usize);
        let mut summed = 0u64;
        for block in 0..blocks {
            let at = node + NODE_LEN + block * DESCRIPTOR_LEN;
            let coded = u64::from(reader.u16(at)?);
            let decoded = u64::from(reader.u16(at + 2)?);
            let block_flags = reader.u16(at + 4)?;
            let crc16 = reader.u16(at + 6)?;
            let relative = u64::from(reader.u32(at + 8)?);
            let remaining = match logical.checked_sub(summed) {
                Some(remaining) => remaining,
                None => anyhow::bail!("MYS 成员 {position} 块长度超过逻辑大小"),
            };
            if coded == 0 || decoded != remaining.min(BLOCK_SIZE) || block_flags & BLOCK_FLAG_MASK != 0 {
                anyhow::bail!("MYS 成员 {position} 块 {block} 描述非法");
            }
            let offset = match base.checked_add(relative) {
                Some(offset) => offset,
                None => anyhow::bail!("MYS 成员 {position} 块 {block} 偏移溢出"),
            };
            let end = match offset.checked_add(coded) {
                Some(end) => end,
                None => anyhow::bail!("MYS 成员 {position} 块 {block} 范围溢出"),
            };
            if offset < base || end > index_offset || end > file_len {
                anyhow::bail!("MYS 成员 {position} 块 {block} 越过数据区");
            }
            descriptors.push(Block {
                offset,
                coded: coded as u32,
                decoded: decoded as u32,
                flags: block_flags,
                crc16,
            });
            summed += decoded;
        }
        if summed != logical {
            anyhow::bail!("MYS 成员 {position} 解码长度与逻辑大小不符");
        }
        let member = members.len();
        members.push(Member { size: logical, blocks: descriptors });
        by_identity.insert(identity, member);
    }
    let mut looked_up = HashSet::with_capacity(count);
    for position in 0..lookup_count {
        let offset = reader.u32(lookup + position as u64 * 4)?;
        if !node_offsets.contains(&offset) || !looked_up.insert(offset) {
            anyhow::bail!("MYS lookup 与根节点集合不一致");
        }
    }
    Ok(MysArchive { file: Mutex::new(file), seed, substitution, members, by_identity })
}

impl MysArchive {
    /// Parses the STELPACK index of `path`; block payloads are read on demand.
    pub fn open(
        path: &Path,
        seed: [u8; 16],
        substitution: [u8; 256],
    ) -> anyhow::Result<Self> {
        crate::mys::open(path, seed, substitution)
    }

    /// Members in the package.
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Whether a member with this exact name exists; non-ASCII names never match.
    pub fn contains(&self, name: &str) -> bool {
        match name_identity(name) {
            Ok(identity) => self.by_identity.contains_key(&identity),
            Err(_) => false,
        }
    }

    /// Reads and decodes one member, or `Ok(None)` when it is absent.
    ///
    /// A non-ASCII name is an error rather than a lookup, because the reference only
    /// matches the caller's exact ASCII-uppercased path.
    pub fn read(&self, name: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let identity = name_identity(name)?;
        let Some(&member) = self.by_identity.get(&identity) else {
            return Ok(None);
        };
        let member = &self.members[member];
        let capacity = usize::try_from(member.size)
            .map_err(|_| anyhow::anyhow!("MYS 成员大小超出内存"))?;
        let mut output = Vec::with_capacity(capacity);
        let mut file = self
            .file
            .lock()
            .map_err(|_| anyhow::anyhow!("MYS 读取锁已损坏"))?;
        for (position, block) in member.blocks.iter().enumerate() {
            let mut stored = vec![0u8; block.coded as usize];
            file.seek(SeekFrom::Start(block.offset))?;
            file.read_exact(&mut stored)?;
            let bytes = block_bytes(&self.seed, &self.substitution, block, stored)
                .map_err(|error| anyhow::anyhow!("MYS 成员块 {position}: {error}"))?;
            output.extend_from_slice(&bytes);
        }
        if output.len() != capacity {
            anyhow::bail!("MYS 成员长度与索引不符");
        }
        Ok(Some(output))
    }
}

/// Decrypts, inflates and checks one stored block.
fn block_bytes(
    seed: &[u8; 16],
    substitution: &[u8; 256],
    block: &Block,
    stored: Vec<u8>,
) -> anyhow::Result<Vec<u8>> {
    let stored = if block.flags & BLOCK_ENCRYPTED != 0 {
        decode(&stored, seed, substitution, true)
    } else {
        stored
    };
    let decoded = block.decoded as usize;
    let bytes = if block.flags & BLOCK_COMPRESSED != 0 {
        let mut output = vec![0u8; decoded];
        let mut inflate = flate2::Decompress::new(true);
        let status = inflate
            .decompress(&stored, &mut output, flate2::FlushDecompress::Finish)
            .map_err(|error| anyhow::anyhow!("zlib 流无效: {error}"))?;
        if status != flate2::Status::StreamEnd {
            anyhow::bail!("zlib 流未在 {decoded} 字节内结束");
        }
        let consumed = usize::try_from(inflate.total_in())
            .map_err(|_| anyhow::anyhow!("zlib 消耗长度超出内存"))?;
        if inflate.total_out() != decoded as u64 {
            anyhow::bail!("zlib 输出 {} 字节，索引要求 {decoded}", inflate.total_out());
        }
        let padding = match stored.len().checked_sub(consumed) {
            Some(padding) => padding,
            None => anyhow::bail!("zlib 消耗 {consumed} 字节超过输入 {}", stored.len()),
        };
        if padding > 7 || (padding != 0 && stored.len() % 8 != 0) {
            anyhow::bail!("压缩块填充 {padding} 字节非法");
        }
        output
    } else {
        if stored.len() != decoded {
            anyhow::bail!("未压缩块 {} 字节，索引要求 {decoded}", stored.len());
        }
        stored
    };
    if crc16_ibm(&bytes) != block.crc16 {
        anyhow::bail!("块 CRC16 不匹配");
    }
    Ok(bytes)
}

/// CRC-16/ARC, catalogued as CRC-16/IBM: reflected 0x8005 with initial value 0.
fn crc16_ibm(bytes: &[u8]) -> u16 {
    let mut crc = 0u16;
    for byte in bytes {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xa001 } else { crc >> 1 };
        }
    }
    crc
}

/// MD5 over the UTF-16LE bytes of the ASCII-uppercased name.
fn name_identity(name: &str) -> anyhow::Result<[u8; 16]> {
    if !name.is_ascii() {
        anyhow::bail!("MYS 名字必须为 ASCII，拒绝非 ASCII 名 {name:?}");
    }
    let upper = name.to_ascii_uppercase();
    let mut utf16 = Vec::with_capacity(upper.len() * 2);
    for byte in upper.bytes() {
        utf16.push(byte);
        utf16.push(0);
    }
    Ok(md5::compute(&utf16).0)
}

fn read_at(file: &mut File, offset: u64, buffer: &mut [u8]) -> anyhow::Result<()> {
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(buffer)?;
    Ok(())
}

fn u32_at(bytes: &[u8], at: usize) -> anyhow::Result<u32> {
    let slice = bytes
        .get(at..at.checked_add(4).unwrap_or(usize::MAX))
        .ok_or_else(|| anyhow::anyhow!("MYS 索引在 {at} 处被截断"))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Bounds-checked reader over the decrypted index.
struct IndexReader<'a> {
    bytes: &'a [u8],
}

impl<'a> IndexReader<'a> {
    fn slice(&self, at: u64, length: u64) -> anyhow::Result<&'a [u8]> {
        let bytes: &'a [u8] = self.bytes;
        let start = usize::try_from(at)
            .map_err(|_| anyhow::anyhow!("MYS 索引偏移 {at} 超出内存"))?;
        let length = usize::try_from(length)
            .map_err(|_| anyhow::anyhow!("MYS 索引长度 {length} 超出内存"))?;
        let end = start
            .checked_add(length)
            .ok_or_else(|| anyhow::anyhow!("MYS 索引范围 {at:#x}+{length} 溢出"))?;
        bytes
            .get(start..end)
            .ok_or_else(|| anyhow::anyhow!("MYS 索引在 {at:#x} 处被截断"))
    }

    fn u16(&self, at: u64) -> anyhow::Result<u16> {
        let slice = self.slice(at, 2)?;
        Ok(u16::from_le_bytes([slice[0], slice[1]]))
    }

    fn u32(&self, at: u64) -> anyhow::Result<u32> {
        let slice = self.slice(at, 4)?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }
}

#[cfg(test)]
mod tests {
    //! Synthetic archives built here, with an identity substitution table and a
    //! counting seed. No key material and no game data are involved.
    use super::*;
    use crate::molebox_codec::SCHEDULE;
    use std::path::PathBuf;

    struct Spec {
        name: &'static str,
        plain: Vec<u8>,
        compressed: bool,
        encrypted: bool,
    }

    fn spec(name: &'static str, plain: &[u8], compressed: bool, encrypted: bool) -> Spec {
        Spec { name, plain: plain.to_vec(), compressed, encrypted }
    }

    fn seed() -> [u8; 16] {
        std::array::from_fn(|i| i as u8)
    }

    fn identity() -> [u8; 256] {
        std::array::from_fn(|i| i as u8)
    }

    fn deflate(bytes: &[u8]) -> Vec<u8> {
        use flate2::write::ZlibEncoder;
        use std::io::Write;
        let mut encoder = ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    fn put_u16(bytes: &mut [u8], at: usize, value: u16) {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    /// Inverse of `decode` for an identity substitution table: every round step is an
    /// XOR transvection, so replaying the steps in reverse order inverts the cipher;
    /// CBC feeds `previous = ciphertext` back the same way `decode` does.
    fn encode(plain: &[u8], seed: &[u8; 16]) -> Vec<u8> {
        let mut key = [0u8; 60];
        for (slot, index) in key.iter_mut().zip(SCHEDULE) {
            *slot = seed[index as usize];
        }
        let mut encoded = plain.to_vec();
        let mut previous = [0u8; 8];
        for block in 0..plain.len() / 8 {
            let offset = block * 8;
            let mut p = [0u8; 8];
            for i in 0..8 {
                p[i] = plain[offset + i] ^ previous[i];
            }
            for i in (0..4).rev() {
                p[i + 4] ^= p[i] ^ key[56 + i];
            }
            for round in (0..8usize).rev() {
                let k = round * 7;
                p[0] ^= p[7] ^ key[k + 6];
                p[3] ^= p[6] ^ key[k + 5];
                p[2] ^= p[4] ^ p[5];
                p[1] ^= p[4] ^ key[k + 4];
                p[7] ^= p[3] ^ key[k + 3];
                p[6] ^= p[2] ^ key[k + 2];
                p[5] ^= p[1] ^ key[k + 1];
                p[4] ^= p[0] ^ key[k];
            }
            encoded[offset..offset + 8].copy_from_slice(&p);
            previous = p;
        }
        encoded
    }

    /// One block per member. `tweak` sees the plaintext header and index, so a test can
    /// build an index that is structurally invalid yet carries a correct CRC32.
    fn archive(specs: &[Spec], tweak: impl FnOnce(&mut Vec<u8>, &mut Vec<u8>)) -> Vec<u8> {
        let seed = seed();
        let mut data = Vec::new();
        let mut blocks = Vec::new();
        for spec in specs {
            assert!(!spec.encrypted || spec.compressed || spec.plain.len() % 8 == 0);
            assert!(!spec.plain.is_empty() && spec.plain.len() <= BLOCK_SIZE as usize);
            let mut stored = if spec.compressed {
                deflate(&spec.plain)
            } else {
                spec.plain.clone()
            };
            if spec.encrypted {
                while stored.len() % 8 != 0 {
                    stored.push(0);
                }
                stored = encode(&stored, &seed);
            }
            let mut flags = 0u16;
            if spec.compressed {
                flags |= BLOCK_COMPRESSED;
            }
            if spec.encrypted {
                flags |= BLOCK_ENCRYPTED;
            }
            blocks.push((
                data.len() as u32,
                stored.len() as u16,
                spec.plain.len() as u16,
                flags,
                crc16_ibm(&spec.plain),
            ));
            data.extend_from_slice(&stored);
        }
        let count = specs.len();
        let root_len = NODE_LEN as usize + count * 4;
        let node_len = NODE_LEN as usize + DESCRIPTOR_LEN as usize;
        let mut node_offsets = Vec::with_capacity(count);
        let mut cursor = root_len;
        for _ in specs {
            node_offsets.push(cursor);
            cursor += node_len;
        }
        let lookup = cursor;
        let mut index = vec![0u8; lookup + count * 4];
        put_u32(&mut index, 40, 0x8000_0000);
        put_u32(&mut index, 48, count as u32);
        for (position, spec) in specs.iter().enumerate() {
            let node = node_offsets[position];
            put_u32(&mut index, 52 + position * 4, node as u32);
            put_u32(&mut index, lookup + position * 4, node as u32);
            let identity = name_identity(spec.name).unwrap();
            index[node + 20..node + 36].copy_from_slice(&identity);
            put_u32(&mut index, node + 40, 7);
            put_u32(&mut index, node + 44, spec.plain.len() as u32);
            put_u32(&mut index, node + 48, 1);
            let (relative, coded, decoded, flags, crc) = blocks[position];
            put_u16(&mut index, node + 52, coded);
            put_u16(&mut index, node + 54, decoded);
            put_u16(&mut index, node + 56, flags);
            put_u16(&mut index, node + 58, crc);
            put_u32(&mut index, node + 60, relative);
        }
        while index.len() % 8 != 0 {
            index.push(0);
        }
        let base = 4usize;
        let index_length = index.len();
        let header_offset = base + data.len() + index_length;
        let mut header = vec![0u8; HEADER_LEN];
        put_u32(&mut header, 4, index_length as u32);
        put_u32(&mut header, 8, 0);
        put_u32(&mut header, 12, (header_offset - base) as u32);
        put_u32(&mut header, 20, lookup as u32);
        put_u32(&mut header, 24, count as u32);
        header[40..48].copy_from_slice(b"STELPACK");
        tweak(&mut header, &mut index);
        put_u32(&mut header, 16, crc32fast::hash(&index));
        let index = encode(&index, &seed);
        let header = encode(&header, &seed);
        let mut file = (header_offset as u32).to_le_bytes().to_vec();
        file.extend_from_slice(&data);
        file.extend_from_slice(&index);
        file.extend_from_slice(&header);
        file
    }

    fn save(tag: &str, bytes: &[u8]) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "minori-mys-{tag}-{}-{nonce}.mys",
            std::process::id()
        ));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn dropped(tag: &str, bytes: &[u8]) -> bool {
        let path = save(tag, bytes);
        let opened = MysArchive::open(&path, seed(), identity());
        let _ = std::fs::remove_file(&path);
        opened.is_err()
    }

    #[test]
    fn opens_and_reads_synthetic_members() {
        let bytes = archive(
            &[
                spec("alpha.txt", b"hello-MYS", false, false),
                spec("beta/beta.bin", b"compressed synthetic payload", true, true),
                spec("gamma.dat", b"12345678", false, true),
            ],
            |_, _| {},
        );
        let path = save("read", &bytes);
        let mys = MysArchive::open(&path, seed(), identity()).unwrap();
        assert_eq!(mys.len(), 3);
        assert!(mys.contains("alpha.txt"));
        assert!(mys.contains("ALPHA.TXT"));
        assert!(mys.contains("beta/beta.bin"));
        assert!(!mys.contains("missing"));
        assert!(!mys.contains("名前"));
        assert_eq!(mys.read("alpha.txt").unwrap().unwrap(), b"hello-MYS");
        assert_eq!(
            mys.read("beta/beta.bin").unwrap().unwrap(),
            b"compressed synthetic payload"
        );
        assert_eq!(mys.read("gamma.dat").unwrap().unwrap(), b"12345678");
        assert!(mys.read("missing").unwrap().is_none());
        assert!(mys.read("名前").is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rejects_truncated_files_and_invalid_headers() {
        let one = || vec![spec("alpha.txt", b"hello-MYS", false, false)];
        let good = archive(&one(), |_, _| {});
        assert!(dropped("truncated", &good[..good.len() - 1]));
        assert!(dropped("short-pointer", &good[..2]));
        assert!(dropped("bad-magic", &archive(&one(), |header, _| header[40] = b'X')));
        assert!(dropped("short-index", &archive(&one(), |header, _| put_u32(header, 4, 51))));
        assert!(dropped(
            "huge-index",
            &archive(&one(), |header, _| put_u32(header, 4, (MAX_INDEX + 1) as u32))
        ));
        assert!(dropped(
            "many-members",
            &archive(&one(), |_, index| put_u32(index, 48, (MAX_MEMBERS + 1) as u32))
        ));
        assert!(dropped(
            "root-offset",
            &archive(&one(), |header, _| put_u32(header, 8, 0xffff_ffff))
        ));
        assert!(dropped(
            "lookup-count",
            &archive(&one(), |header, _| put_u32(header, 24, 2))
        ));
    }

    #[test]
    fn rejects_block_ranges_outside_the_data_region() {
        // One member: root (52 + 4) then its node (52 + 12); the descriptor's relative
        // offset is the last four bytes of that node.
        let offset_at = NODE_LEN as usize + 4 + NODE_LEN as usize + 8;
        assert!(dropped(
            "block-range",
            &archive(&[spec("alpha.txt", b"hello-MYS", false, false)], |_, index| {
                put_u32(index, offset_at, 0xffff_0000)
            })
        ));
        // Overlapping the index by one byte is rejected as well.
        assert!(dropped(
            "block-index",
            &archive(&[spec("alpha.txt", b"hello-MYS", false, false)], |header, index| {
                let index_length = u32_at(header, 4).unwrap();
                put_u32(index, offset_at, index_length - 1)
            })
        ));
    }

    #[test]
    fn rejects_lookup_sets_and_identities_that_disagree() {
        // One member: the lookup table follows its node and must repeat that node.
        let lookup_at = NODE_LEN as usize + 4 + NODE_LEN as usize + DESCRIPTOR_LEN as usize;
        assert!(dropped(
            "lookup-set",
            &archive(&[spec("alpha.txt", b"hello-MYS", false, false)], |_, index| {
                put_u32(index, lookup_at, 0xffff_0000)
            })
        ));
        assert!(dropped(
            "duplicate-identity",
            &archive(
                &[
                    spec("same.txt", b"hello-MYS", false, false),
                    spec("SAME.txt", b"hello-MYS", false, false),
                ],
                |_, _| {},
            )
        ));
        assert!(dropped(
            "duplicate-node",
            &archive(
                &[
                    spec("alpha.txt", b"hello-MYS", false, false),
                    spec("beta.txt", b"hello-MYS", false, false),
                ],
                |_, index| put_u32(index, 56, 60),
            )
        ));
    }

    #[test]
    fn rejects_corrupt_index_crc_and_block_crc() {
        let key_seed = seed();
        let bytes = archive(&[spec("alpha.txt", b"hello-MYS", false, false)], |_, _| {});
        // Flip a byte inside the encrypted index, so its CRC32 no longer matches.
        let header_offset = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let header = decode(
            &bytes[header_offset..header_offset + HEADER_LEN],
            &key_seed,
            &identity(),
            true,
        );
        let index_start = header_offset - u32_at(&header, 4).unwrap() as usize;
        let mut broken_index = bytes.clone();
        broken_index[index_start] ^= 0x01;
        assert!(dropped("index-crc", &broken_index));
        // A tampered payload is caught by the block CRC16 on read.
        let mut broken_block = bytes.clone();
        broken_block[4] ^= 0x01;
        let path = save("block-crc", &broken_block);
        let tampered = MysArchive::open(&path, seed(), identity()).unwrap();
        assert!(tampered.read("alpha.txt").is_err());
        let _ = std::fs::remove_file(&path);
        let path = save("intact", &bytes);
        let intact = MysArchive::open(&path, seed(), identity()).unwrap();
        assert_eq!(intact.read("alpha.txt").unwrap().unwrap(), b"hello-MYS");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn crc16_matches_the_arc_check_value() {
        // CRC-16/ARC check value from the catalogue, plus a synthetic block header.
        assert_eq!(crc16_ibm(b"123456789"), 0xbb3d);
        assert_eq!(crc16_ibm(b""), 0);
        assert_eq!(crc16_ibm(b"hello-MYS"), 0xa09b);
    }
}
