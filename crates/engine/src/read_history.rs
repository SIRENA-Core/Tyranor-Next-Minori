use crate::storage::StorageBackend;
use std::collections::HashMap;

const BYTES: usize = 8192;
#[derive(Default)]
struct Page {
    bits: Vec<u8>,
    dirty: usize,
    retry_read: bool,
}

#[derive(Default)]
pub struct ReadHistory {
    pages: HashMap<String, Page>,
}

// 语言根目录之外保留完整相对路径；编码后不把脚本名直接用作文件路径。
fn key(script: &str) -> String {
    let name = crate::vfs::canonical_resource_name(script).unwrap_or_else(|| script.to_ascii_lowercase());
    let leaf = match name.split_once('/') {
        Some(("ja" | "zh" | "zh-cn" | "cn", path)) => path,
        _ => &name,
    };
    let id: String = leaf.bytes().map(|b| format!("{b:02x}")).collect();
    format!("read-{id}.tbr")
}

impl ReadHistory {
    fn page(&mut self, storage: &dyn StorageBackend, script: &str) -> &mut Page {
        let path = key(script);
        self.pages.entry(path.clone()).or_insert_with(|| {
            let mut retry_read = false;
            let mut bits = storage
                .read(&path)
                .unwrap_or_else(|err| {
                    retry_read = true;
                    log::warn!("读取已读表失败: {err}");
                    None
                })
                .unwrap_or_default();
            bits.resize(BYTES, 0);
            Page {
                bits,
                dirty: 0,
                retry_read,
            }
        })
    }
    pub fn contains(&mut self, storage: &dyn StorageBackend, script: &str, no: u32) -> bool {
        no < 65536 && self.page(storage, script).bits[no as usize / 8] & (128 >> (no % 8)) != 0
    }
    pub fn mark(&mut self, storage: &dyn StorageBackend, script: &str, no: u32) {
        if no >= 65536 || self.contains(storage, script, no) {
            return;
        }
        let p = self.page(storage, script);
        p.bits[no as usize / 8] |= 128 >> (no % 8);
        p.dirty += 1;
        if p.dirty >= 16 {
            self.flush(storage);
        }
    }
    pub fn flush(&mut self, storage: &dyn StorageBackend) {
        for (path, p) in &mut self.pages {
            if p.dirty == 0 {
                continue;
            }
            // 上次读取失败不能直接拿空表覆盖；重试后合并这一轮新增的位。
            if p.retry_read {
                let Ok(previous) = storage.read(path) else {
                    continue;
                };
                for (byte, old) in p.bits.iter_mut().zip(previous.unwrap_or_default()) {
                    *byte |= old;
                }
                p.retry_read = false;
            }
            match storage.write(path, &p.bits) {
                Ok(()) => p.dirty = 0,
                Err(err) => log::warn!("写入已读表失败: {err}"),
            }
        }
    }
}

#[test]
fn flags_batch_writes_and_use_high_bit_first() {
    let store = crate::storage::MemoryStorage::default();
    let mut h = ReadHistory::default();
    for id in 1..16 {
        h.mark(&store, "ja/A", id);
    }
    assert!(store.read(&key("a")).unwrap().is_none());
    h.mark(&store, "zh/a", 16);
    let bits = store.read(&key("a")).unwrap().unwrap();
    assert_eq!(bits.len(), BYTES);
    assert_eq!(&bits[..3], &[127, 255, 128]);
    assert!(!h.contains(&store, "a", 65536));
}

#[test]
fn read_keys_preserve_route_directories() {
    assert_eq!(key(r"ja\route\A.sc"), key("zh-CN/route/./a.sc"));
    assert_ne!(key("route/a.sc"),key("other/a.sc"));
    assert_ne!(key("route/ja/a.sc"),key("route/a.sc"));
}
