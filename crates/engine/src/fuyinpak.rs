use crate::vfs::canonical_resource_name;
use anyhow::{ensure, Context, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"FUYINPAK";
const HEADER_SIZE: u64 = 24;
const RECORD_SIZE: usize = 20;
const MAX_BITMAP: u64 = 64 * 1024 * 1024 + 54;

pub(crate) struct BackgroundPatch {
    path: PathBuf,
    entries: HashMap<String, (u64, usize)>,
}

fn read_at(file: &mut File, offset: u64, length: usize) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn field(bytes: &[u8], offset: usize) -> u64 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()).into()
}

impl BackgroundPatch {
    pub(crate) fn open(path: &Path) -> Result<Option<Self>> {
        let mut file = File::open(path)?;
        let mut magic = [0; 8];
        if file.read(&mut magic)? != magic.len() || &magic != MAGIC {
            return Ok(None);
        }
        let size = file.metadata()?.len();
        let header = read_at(&mut file, 0, HEADER_SIZE as usize)?;
        let data_start = field(&header, 8);
        let index_start = field(&header, 16);
        let index_size = field(&header, 20) as usize;
        ensure!(
            data_start >= HEADER_SIZE
                && data_start <= index_start
                && index_start + index_size as u64 == size
                && index_size > 0
                && index_size <= 4096 * RECORD_SIZE
                && index_size % RECORD_SIZE == 0,
            "FUYINPAK 索引范围无效"
        );
        let index = read_at(&mut file, index_start, index_size)?;
        let mut entries = HashMap::new();
        let mut ranges = Vec::new();
        for record in index.chunks_exact(RECORD_SIZE) {
            let name_start = field(record, 0);
            let name_size = field(record, 4);
            let data_offset = field(record, 8);
            let stored_size = field(record, 12);
            let original_size = field(record, 16);
            ensure!(
                (2..=256).contains(&name_size)
                    && name_start >= data_start
                    && name_start + name_size <= index_start,
                "FUYINPAK 名称范围无效"
            );
            ensure!(
                stored_size == original_size
                    && (54..=MAX_BITMAP).contains(&stored_size)
                    && data_offset >= data_start
                    && data_offset + stored_size <= index_start,
                "FUYINPAK 图像范围或存储方式无效"
            );
            ranges.push((name_start, name_start + name_size));
            ranges.push((data_offset, data_offset + stored_size));
            let bytes = read_at(&mut file, name_start, name_size as usize)?;
            let name = bytes
                .strip_suffix(&[0])
                .context("FUYINPAK 名称缺少结束符")?;
            let (name, invalid) = encoding_rs::SHIFT_JIS.decode_without_bom_handling(name);
            let name = canonical_resource_name(&name).context("FUYINPAK 名称无效")?;
            ensure!(!invalid && !name.contains(['/', '\0']), "FUYINPAK 名称无效");
            let stem = name.strip_suffix(".bmp").context("FUYINPAK 成员不是 BMP")?;
            ensure!(
                read_at(&mut file, data_offset, 2)? == b"BM",
                "FUYINPAK BMP 签名无效"
            );
            ensure!(
                entries
                    .insert(format!("{stem}.png"), (data_offset, stored_size as usize))
                    .is_none(),
                "FUYINPAK 成员重名"
            );
        }
        ranges.sort_unstable();
        ensure!(
            ranges.windows(2).all(|pair| pair[0].1 <= pair[1].0),
            "FUYINPAK 成员重叠"
        );
        log::info!("汉化 FUYINPAK 已验证：{} 张背景", entries.len());
        Ok(Some(Self {
            path: path.to_owned(),
            entries,
        }))
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    pub(crate) fn read(&self, name: &str) -> Result<Vec<u8>> {
        let &(offset, size) = self.entries.get(name).context("FUYINPAK 找不到背景")?;
        read_at(&mut File::open(&self.path)?, offset, size)
    }
}
