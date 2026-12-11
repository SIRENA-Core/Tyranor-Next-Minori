//! Read-only discovery of localization data, independent of game/profile names.
use eden_formats::{molebox::recover_package_key, mys::MysArchive};
use std::{fs, io::Read, path::{Path, PathBuf}};
use anyhow::{Context, Result, ensure};
const MAX_CONTAINER: u64 = 16 * 1024 * 1024;

/// A MYS is data; a PE wrapper, if needed, supplies static catalog metadata only.
/// No executable, DLL or script from a patch is loaded into the process.
pub struct LocalizationMount { archive: MysArchive }
impl LocalizationMount {
    pub fn discover(root: &Path, scripts: &[String]) -> Result<Option<Self>> {
        let mut packages = Vec::new();
        let mut containers = Vec::new();
        let mut zips = Vec::new();
        let mut dirs = vec![(root.to_owned(), 0)];
        let mut seen = 0;
        while let Some((dir, depth)) = dirs.pop() {
            for item in fs::read_dir(dir)? {
                let item = item?;
                seen += 1;
                ensure!(seen <= 4096, "汉化元数据目录搜索超过 4096 项");
                let ty = item.file_type()?;
                if ty.is_symlink() { continue; }
                if ty.is_dir() && depth < 1 { dirs.push((item.path(), depth + 1)); }
                if !ty.is_file() { continue; }
                let path = item.path();
                let ext = path.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase();
                match ext.as_str() {
                    "mys" if depth == 0 => packages.push(path),
                    "exe" if item.metadata()?.len() <= MAX_CONTAINER => containers.push(path),
                    "zip" => zips.push(path),
                    _ => {}
                }
            }
        }
        if packages.is_empty() { return Ok(None); }
        ensure!(packages.len() == 1, "发现多个 MYS 汉化包，无法自动选择");
        let package = &packages[0];
        let name = package.file_name().and_then(|s| s.to_str()).context("MYS 文件名无法表示为 UTF-8")?;
        let try_open = |bytes: &[u8]| -> Result<Self> {
            let key = recover_package_key(bytes, name)?;
            let archive = MysArchive::open(package, key.seed, key.substitution)?;
            ensure!(scripts.iter().any(|s| archive.contains(s)), "MYS 不包含当前 PAZ 中的脚本");
            // Validate localized scripts now, so auto/zh-CN cannot silently fall
            // back to Japanese after a corrupt patch block is encountered.
            for script in scripts { archive.read(script)?; }
            log::info!("汉化 MYS 已验证：{}，{} 个成员；仅静态读取元数据", name, archive.len());
            Ok(Self { archive })
        };
        let mut last_error = "未发现对应的静态补丁元数据容器".to_owned();
        for path in containers {
            match fs::read(path).map_err(anyhow::Error::from).and_then(|b| try_open(&b)) {
                Ok(mount) => return Ok(Some(mount)),
                Err(error) => last_error = error.to_string(),
            }
        }
        // Read bounded PE members directly from supplied ZIP backups. Nothing is
        // extracted to the game directory, and archive member paths are not used.
        for path in zips {
            let result = Self::from_zip(&path, &try_open);
            match result {
                Ok(Some(mount)) => return Ok(Some(mount)),
                Ok(None) => {},
                Err(error) => last_error = error.to_string(),
            }
        }
        anyhow::bail!("发现 MYS 汉化包但无法验证，已停止而未回退日文：{last_error}")
    }
    fn from_zip(path: &PathBuf, open: &impl Fn(&[u8]) -> Result<Self>) -> Result<Option<Self>> {
        let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
        ensure!(zip.len() <= 4096, "汉化 ZIP 项目数超过边界");
        let mut last_error = None;
        for i in 0..zip.len() {
            let mut member = zip.by_index(i)?;
            if !member.name().to_ascii_lowercase().ends_with(".exe") || member.size() > MAX_CONTAINER { continue; }
            let mut bytes = Vec::new();
            member.by_ref().take(MAX_CONTAINER + 1).read_to_end(&mut bytes)?;
            ensure!(bytes.len() as u64 <= MAX_CONTAINER, "汉化 ZIP 元数据超过边界");
            match open(&bytes) {
                Ok(mount) => return Ok(Some(mount)),
                Err(error) => last_error = Some(error),
            }
        }
        if let Some(error) = last_error { return Err(error); }
        Ok(None)
    }
    pub fn contains(&self, name: &str) -> bool { self.archive.contains(name) }
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>> { self.archive.read(name) }
}

/// Static speaker table used by Chinese PAZ patches. The first string is
/// the original CP932 token and the second is its GBK replacement.
pub(crate) struct SpeakerPatch(std::collections::HashMap<String, String>);

impl SpeakerPatch {
    pub(crate) fn open(path: &Path) -> Result<Option<Self>> {
        if !path.is_file() {
            return Ok(None);
        }
        let file = fs::File::open(path)?;
        let mut bytes = Vec::new();
        file.take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 1024 * 1024, "ACR 姓名表过大");
        Self::parse(&bytes).map(Some)
    }

    fn parse(bytes: &[u8]) -> Result<Self> {
        const HEADER: usize = 16;
        const RECORD: usize = 20;
        ensure!(bytes.len() >= HEADER, "ACR 姓名表缺少头部");
        let field = |bytes: &[u8], at| {
            u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
        };
        let count = field(bytes, 0);
        let end = HEADER + count.min(4096) * RECORD;
        ensure!(count <= 4096 && end <= bytes.len(), "ACR 姓名表索引越界");
        ensure!(
            field(bytes, 8) == bytes.len() - HEADER && field(bytes, 12) == bytes.len() - HEADER,
            "ACR 姓名表长度无效"
        );
        let string = |record: &[u8], at| -> Result<&[u8]> {
            let start = field(record, at);
            let size = field(record, at + 4);
            ensure!(start >= end && (1..=256).contains(&size), "ACR 姓名表字符串无效");
            let stop = start.checked_add(size).context("ACR 姓名表偏移溢出")?;
            bytes.get(start..stop).context("ACR 姓名表字符串越界")
        };
        let mut names = std::collections::HashMap::new();
        for record in bytes[HEADER..end].chunks_exact(RECORD) {
            let source = encoding_rs::SHIFT_JIS.decode_without_bom_handling_and_without_replacement(
                string(record, 4)?,
            ).context("ACR 原版姓名编码无效")?;
            let target = encoding_rs::GBK.decode_without_bom_handling_and_without_replacement(
                string(record, 12)?,
            ).context("ACR 汉化姓名编码无效")?;
            let prefix = |text: &str| text.chars().next().filter(|c| matches!(c, '@' | '#'));
            ensure!(
                prefix(&source) == prefix(&target)
                    && !source.chars().any(char::is_control) && !target.chars().any(char::is_control),
                "ACR 姓名表控制标记无效"
            );
            ensure!(
                names.get(source.as_ref()).is_none_or(|previous: &String| previous == &*target),
                "ACR 姓名表存在冲突译名"
            );
            names.insert(source.into_owned(), target.into_owned());
        }
        log::info!("汉化 ACR 姓名表已验证：{} 个映射", names.len());
        Ok(Self(names))
    }

    pub(crate) fn apply(&self, ir: &mut eden_formats::ScriptIr) {
        for node in &mut ir.nodes {
            let eden_formats::NodeKind::Message(message) = &mut node.kind else { continue };
            let Some(speaker) = &mut message.speaker else { continue };
            if let Some(name) = self.0.get(&speaker.token()) {
                let start = usize::from(speaker.sep.is_some());
                speaker.text = name[start..].to_owned();
            }
        }
    }
}

const PANEL_HIDE: &str = ".panel 0";

fn attached_panel_hide(node: &mut eden_formats::Node) -> Option<(&mut String, u32)> {
    use eden_formats::{script::BodyToken, NodeKind};
    let NodeKind::Message(message) = &mut node.kind else { return None };
    let BodyToken::Text(text) = message.body.last_mut()? else { return None };
    text.ends_with(PANEL_HIDE).then_some((text, message.no))
}

/// A translated line can lose the newline before a native command. Restore
/// the split only when the unmodified script confirms the command at that
/// same message and the localized script lacks the separate command.
pub(crate) fn restore_panel_lines(ir: &mut eden_formats::ScriptIr, original: impl FnOnce() -> Option<eden_formats::ScriptIr>) {
    use eden_formats::{Node, NodeKind};
    if !ir.nodes.iter_mut().any(|node| attached_panel_hide(node).is_some()) {
        return;
    }
    let Some(original) = original() else { return };
    let is_hide = |node: &Node| matches!(&node.kind, NodeKind::Panel(panel) if panel.args.as_slice() == [eden_formats::script::Arg::Int(0)]);
    let mut original_hides = std::collections::HashSet::new();
    for pair in original.nodes.windows(2) {
        if let NodeKind::Message(message) = &pair[0].kind {
            if is_hide(&pair[1]) {
                original_hides.insert(message.no);
            }
        }
    }
    let mut nodes = std::mem::take(&mut ir.nodes).into_iter().peekable();
    while let Some(mut node) = nodes.next() {
        let mut restored = false;
        if let Some((text, no)) = attached_panel_hide(&mut node) {
            if original_hides.contains(&no) && !nodes.peek().is_some_and(is_hide) {
                text.truncate(text.len() - PANEL_HIDE.len());
                restored = true;
            }
        }
        node.line = ir.nodes.len() as u32 + 1;
        ir.nodes.push(node);
        if restored {
            let line = ir.nodes.len() as u32 + 1;
            use eden_formats::script::{Arg, Panel};
            ir.nodes.push(Node { line, edition: None, kind: NodeKind::Panel(Panel { args: vec![Arg::Int(0)] }) });
        }
    }
}

/// Raw BI_RGB localization bitmaps retain their reserved alpha. A zero bfSize
/// identifies a bytewise XOR delta against the original PAZ texture.
/// Reference: ShinkiEMU common/molebox.luau and common/perseus.luau (MIT).
pub(crate) fn bitmap(bytes: &[u8], original: Option<crate::vfs::Image>) -> Result<crate::vfs::Image> {
    ensure!(bytes.len() >= 54 && bytes.starts_with(b"BM"), "汉化图像不是 BMP");
    let u16_at = |at| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let u32_at = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    ensure!(u32_at(10) == 54 && u32_at(14) == 40 && u16_at(26) == 1 && u16_at(28) == 32 && u32_at(30) == 0, "不支持的汉化 BMP 布局");
    let width = u32_at(18) as i32;
    let signed_height = u32_at(22) as i32;
    let height = signed_height.checked_abs().context("BMP 高度溢出")?;
    ensure!(width > 0 && height > 0 && i64::from(width) * i64::from(height) <= 16 * 1024 * 1024, "BMP 尺寸超过边界");
    let (w, h) = (width as usize, height as usize);
    let pixels = w * h * 4;
    let tail = bytes.len().checked_sub(54 + pixels).context("BMP 像素数据截断")?;
    let delta = u32_at(2) == 0;
    ensure!((tail == 0 || !delta && tail == 2 && bytes[bytes.len() - 2..] == [0, 0]) && (delta || u32_at(2) as usize == bytes.len()), "BMP 数据长度不匹配");
    ensure!(u32_at(34) == 0 || u32_at(34) as usize == pixels + tail, "BMP 像素长度字段不匹配");
    let offsets = original.as_ref().map_or([0; 4], |o| o.offsets);
    let mut rgba = if delta {
        let original = original.context("汉化 XOR 图像缺少原始 PAZ 图像")?;
        ensure!(original.w as usize == w && original.h as usize == h && original.rgba.len() == pixels, "汉化 XOR 与原始图像尺寸不符");
        original.rgba
    } else { vec![0; pixels] };
    for y in 0..h {
        let row = if signed_height > 0 { h - 1 - y } else { y };
        for x in 0..w {
            let src = 54 + (row * w + x) * 4;
            let dst = (y * w + x) * 4;
            for (channel, source) in [2, 1, 0, 3].into_iter().enumerate() {
                let value = bytes[src + source];
                if delta { rgba[dst + channel] ^= value; } else { rgba[dst + channel] = value; }
            }
        }
    }
    Ok(crate::vfs::Image { w: w as u32, h: h as u32, logical_w: w as f32, logical_h: h as f32, offsets, rgba })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn bmp(size: u32) -> Vec<u8> {
        let mut b = vec![0; 58];
        b[..2].copy_from_slice(b"BM");
        for (at, value) in [(2, size), (10, 54), (14, 40), (18, 1), (22, 1)] { b[at..at+4].copy_from_slice(&value.to_le_bytes()); }
        b[26] = 1; b[28] = 32; b[54..].copy_from_slice(&[3, 2, 1, 0]); b
    }
    #[test]
    fn attached_panel_hide_requires_the_native_command() {
        use eden_formats::{NodeKind, ScriptIr};
        let mut translated = ScriptIr::parse(
            ".message 1   Simplified text.panel 0\n.message 2   Literal text.panel 0\n.end",
        );
        restore_panel_lines(&mut translated, || Some(ScriptIr::parse(
            ".message 1   Original text\n.panel 0\n.message 2   Literal text\n.end",
        )));
        let NodeKind::Message(first) = &translated.nodes[0].kind else { panic!("message missing") };
        let NodeKind::Message(second) = &translated.nodes[2].kind else { panic!("message missing") };
        assert_eq!(first.body_text(), "Simplified text");
        assert!(matches!(&translated.nodes[1].kind, NodeKind::Panel(_)));
        assert_eq!(second.body_text(), "Literal text.panel 0");
    }
    #[test]
    fn full_and_xor_keep_reserved_alpha() {
        let full = bitmap(&bmp(58), None).unwrap();
        assert_eq!(full.rgba, [1, 2, 3, 0]);
        let base = crate::vfs::Image { w: 1, h: 1, logical_w: 1., logical_h: 1., offsets: [0; 4], rgba: vec![4, 5, 6, 91] };
        assert_eq!(bitmap(&bmp(0), Some(base)).unwrap().rgba, [5, 7, 5, 91]);
        assert!(bitmap(&bmp(0), None).is_err());
        assert!(bitmap(&bmp(58)[..55], None).is_err());
    }
}
