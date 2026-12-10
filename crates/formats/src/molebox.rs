//! Static MoleBox metadata recovery. Executable bytes are never executed.
//!
//! Format reference: ShinkiEMU 94f5a10, common/molebox.luau (MIT).
//! Locators are discovered from structure, rather than per-game offsets or keys.
use crate::molebox_codec::{decode, loader_lz};
use anyhow::{anyhow, bail, ensure, Result};

const LIMIT: usize = 16 * 1024 * 1024;
pub struct PackageKey {
    pub seed: [u8; 16],
    pub substitution: [u8; 256],
}
fn range(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8]> {
    let end = offset.checked_add(length).ok_or_else(|| anyhow!("MoleBox range overflow"))?;
    bytes.get(offset..end).ok_or_else(|| anyhow!("MoleBox range outside input"))
}
fn word(bytes: &[u8], offset: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(range(bytes, offset, 4)?.try_into()?) as usize)
}
fn cstring(bytes: &[u8], offset: usize, limit: usize) -> Result<&[u8]> {
    let rest = bytes.get(offset..).ok_or_else(|| anyhow!("MoleBox string outside input"))?;
    let end = rest.iter().take(limit).position(|&x| x == 0).ok_or_else(|| anyhow!("MoleBox unterminated string"))?;
    Ok(&rest[..end])
}
/// Locate the obfuscated standard NewDES substitution permutation in a wrapper.
/// These eight bytes identify the public cipher table, not a package key.
fn substitution(exe: &[u8]) -> Result<[u8; 256]> {
    const PREFIX: [u8; 8] = [32, 137, 239, 188, 102, 125, 221, 72];
    let encoded: Vec<u8> = PREFIX.iter().enumerate().map(|(i, v)|
        ((0xf563f082u32 >> ((i + 1) % 21)) as u8).wrapping_sub(*v)).collect();
    for (offset, window) in exe.windows(8).enumerate() {
        if window != encoded { continue; }
        let Ok(table) = range(exe, offset, 256) else { continue; };
        let mut result = [0; 256];
        let mut seen = [false; 256];
        for i in 0..256 {
            result[i] = ((0xf563f082u32 >> ((i + 1) % 21)) as u8).wrapping_sub(table[i]);
            seen[result[i] as usize] = true;
        }
        if seen.into_iter().all(|v| v) { return Ok(result); }
    }
    bail!("MoleBox standard cipher table was not found")
}
fn loader(exe: &[u8], table: &[u8; 256]) -> Result<Vec<u8>> {
    for (offset, pair) in exe.windows(8).enumerate() {
        let a = u32::from_le_bytes(pair[..4].try_into()?);
        let b = u32::from_le_bytes(pair[4..].try_into()?);
        if a ^ b != 520359445 { continue; }
        let attempt = || -> Result<Vec<u8>> {
            let raw = range(exe, offset + 8, 496)?;
            let seed: [u8; 16] = raw[368..384].try_into()?;
            let mut header = decode(&raw[..368], &seed, table, true);
            header.extend_from_slice(&seed);
            header.extend(decode(&raw[384..], &seed, table, true));
            let (start, length) = (word(&header, 32)?, word(&header, 36)?);
            ensure!((4..=LIMIT).contains(&length), "MoleBox loader length exceeds bound");
            let coded = decode(range(exe, start, length)?, &seed, table, true);
            let loader = loader_lz(&coded[4..], word(&coded, 0)?)?;
            ensure!(loader.starts_with(b"STEELBOX"), "MoleBox loader magic mismatch");
            ensure!(loader.windows(256).any(|v| v == table), "MoleBox inner cipher table differs");
            Ok(loader)
        };
        if let Ok(result) = attempt() { return Ok(result); }
    }
    bail!("MoleBox loader could not be recovered from static metadata")
}
fn catalog_key(exe: &[u8], loader: &[u8], table: &[u8; 256], package: &str) -> Result<[u8; 16]> {
    let tail = range(exe, exe.len().checked_sub(8).ok_or_else(|| anyhow!("short wrapper"))?, 8)?;
    let mut candidates = 0;
    // The catalog label is a bounded NUL-terminated ASCII string in the decoded
    // loader. A candidate is accepted only after catalog CRC and entry validation.
    for start in 0..loader.len() {
        if start > 0 && (32..=126).contains(&loader[start - 1]) { continue; }
        let Ok(label) = cstring(loader, start, 129) else { continue; };
        if !(8..=128).contains(&label.len()) || !label.iter().all(|v| (32..=126).contains(v)) { continue; }
        candidates += 1;
        ensure!(candidates <= 8192, "MoleBox catalog label search exceeds bound");
        let key = md5::compute(label).0;
        let trailer = decode(tail, &key, table, false);
        let length = word(&trailer, 0)?;
        if !(16..=65536).contains(&length) || length > exe.len() - 8 { continue; }
        let bytes = decode(&exe[exe.len() - 8 - length..exe.len() - 8], &key, table, true);
        if crc32fast::hash(&bytes) != word(&trailer, 4)? as u32 { continue; }
        let offset = word(&bytes, 8)?;
        let count = word(&bytes, 12)?;
        ensure!(count <= 1024, "MoleBox catalog entry count exceeds bound");
        range(&bytes, offset, count * 24)?;
        let mut found = None;
        for i in 0..count {
            let at = offset + i * 24;
            let name = cstring(&bytes, word(&bytes, at + 4)?, 4096)?;
            if name.eq_ignore_ascii_case(package.as_bytes()) {
                ensure!(word(&bytes, at)? == 0, "MoleBox package catalog flags are unsupported");
                ensure!(found.is_none(), "MoleBox catalog repeats its selected package");
                found = Some(range(&bytes, at + 8, 16)?.try_into()?);
            }
        }
        if let Some(seed) = found { return Ok(seed); }
        bail!("MoleBox catalog contains no matching package")
    }
    bail!("MoleBox catalog label/key could not be proven by CRC")
}
pub fn recover_package_key(executable: &[u8], package: &str) -> Result<PackageKey> {
    ensure!(executable.len() <= LIMIT && executable.starts_with(b"MZ"), "MoleBox metadata source must be a bounded PE container");
    ensure!(package.is_ascii() && !package.contains(['/', '\\', '\0']), "invalid MoleBox package basename");
    let table = substitution(executable)?;
    let loader = loader(executable, &table)?;
    let seed = catalog_key(executable, &loader, &table, package)?;
    Ok(PackageKey { seed, substitution: table })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_metadata_is_an_error() {
        for bytes in [b"".as_slice(), b"MZ", b"MZbroken"] {
            assert!(recover_package_key(bytes, "translation.mys").is_err());
        }
        assert!(range(&[1], usize::MAX, 2).is_err());
        assert!(cstring(b"no terminator", 0, 128).is_err());
    }
}
