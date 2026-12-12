#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Script,
    Image,
    Audio,
}
impl ResourceKind {
    pub fn rc4_string(self) -> &'static str {
        match self {
            ResourceKind::Script => "N426Fd94",
            ResourceKind::Image => "p37j344s",
            ResourceKind::Audio => "ol0lOrAf",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        // `#include` 引用的 `.inc`（如 genesis 的 recall.inc）与脚本同样按脚本密钥加密。
        if lower.ends_with(".sc") || lower.ends_with(".inc") {
            Some(ResourceKind::Script)
        } else if lower.ends_with(".png") {
            Some(ResourceKind::Image)
        } else if lower.ends_with(".ogg") || !lower.contains('.') {
            Some(ResourceKind::Audio)
        } else {
            None
        }
    }
}
pub fn key_string(name: &str, size: u32, kind: ResourceKind) -> String {
    format!("{} {:08X} {}", name.to_ascii_lowercase(), size, kind.rc4_string())
}
/// Build resource RC4 key bytes using CP932 encoding for the filename (matching
/// original Windows Minori engines for full-width/Japanese entry names), falling
/// back to UTF-8 only when the name is not representable in CP932.
pub fn key_bytes(name: &str, size: u32, password: &str) -> Vec<u8> {
    let lower = name.to_ascii_lowercase();
    let mut out = crate::encoding::string_to_cp932_strict(&lower)
        .unwrap_or_else(|| lower.into_bytes());
    out.extend_from_slice(format!(" {size:08X} {password}").as_bytes());
    out
}
pub fn rc4_xor(key: &[u8], data: &mut [u8]) { rc4_xor_skip(key, 0, data); }
pub fn rc4_xor_skip(key: &[u8], skip: usize, data: &mut [u8]) {
    let mut s: [u8; 256] = core::array::from_fn(|i| i as u8);
    let mut j: usize = 0;
    for i in 0..256 {
        j = (j + s[i] as usize + key[i % key.len()] as usize) & 0xFF;
        s.swap(i, j);
    }
    let (mut i, mut j) = (0usize, 0usize);
    for _ in 0..skip {
        i = (i + 1) & 0xFF; j = (j + s[i] as usize) & 0xFF; s.swap(i, j);
    }
    for b in data.iter_mut() {
        i = (i + 1) & 0xFF;
        j = (j + s[i] as usize) & 0xFF;
        s.swap(i, j);
        *b ^= s[(s[i] as usize + s[j] as usize) & 0xFF];
    }
}
pub fn decode(name: &str, size: u32, kind: ResourceKind, data: &mut [u8]) {
    let key = key_bytes(name, size, kind.rc4_string());
    rc4_xor(&key, data);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_bytes_uses_cp932_for_fullwidth_filenames() {
        let kb = key_bytes("BG_0030ｍ52.PNG", 0x100, "p37j344s");
        let mut expected = b"bg_0030".to_vec();
        expected.extend_from_slice(&[0x82, 0x8d]); // CP932 full-width 'ｍ'
        expected.extend_from_slice(b"52.png 00000100 p37j344s");
        assert_eq!(kb, expected);
    }

    #[test]
    fn include_files_decode_with_the_script_key() {
        assert_eq!(ResourceKind::from_name("recall.inc"), Some(ResourceKind::Script));
        assert_eq!(ResourceKind::from_name("MEMA.SC"), Some(ResourceKind::Script));
    }
}
