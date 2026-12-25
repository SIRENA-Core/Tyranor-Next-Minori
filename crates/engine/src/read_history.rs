use crate::storage::StorageBackend;
use std::collections::HashMap;

const BYTES: usize = 8192;
#[derive(Default)]
struct Page {
    bits: Vec<u8>,
    dirty: usize,
}

#[derive(Default)]
pub struct ReadHistory {
    pages: HashMap<String, Page>,
}

// 只保留文件名。编码成十六进制，避免目录穿越、设备名和大小写冲突。
fn key(script: &str) -> String {
    let leaf = script.rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    let id: String = leaf.bytes().map(|b| format!("{b:02x}")).collect();
    format!("read-{id}.tbr")
}

impl ReadHistory {
    fn page(&mut self, storage: &dyn StorageBackend, script: &str) -> &mut Page {
        let path = key(script);
        self.pages.entry(path.clone()).or_insert_with(|| {
            let mut bits = storage.read(&path).unwrap_or_else(|err| {
                log::warn!("读取已读表失败: {err}");
                None
            }).unwrap_or_default();
            bits.resize(BYTES, 0);
            Page { bits, dirty: 0 }
        })
    }
    pub fn contains(&mut self, storage: &dyn StorageBackend, script: &str, no: u32) -> bool {
        no < 65536 && self.page(storage, script).bits[no as usize / 8] & (128 >> (no % 8)) != 0
    }
    pub fn mark(&mut self, storage: &dyn StorageBackend, script: &str, no: u32) {
        if no >= 65536 || self.contains(storage, script, no) { return; }
        let p = self.page(storage, script);
        p.bits[no as usize / 8] |= 128 >> (no % 8);
        p.dirty += 1;
        if p.dirty >= 16 { self.flush(storage); }
    }
    pub fn flush(&mut self, storage: &dyn StorageBackend) {
        for (path, p) in &mut self.pages {
            if p.dirty == 0 { continue; }
            match storage.write(path, &p.bits) {
                Ok(()) => p.dirty = 0,
                Err(err) => log::warn!("写入已读表失败: {err}"),
            }
        }
    }
}
