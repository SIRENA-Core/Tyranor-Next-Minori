use anyhow::{Context, ensure};
use eden_formats::script::ScriptIr;
use eden_formats::{Ani, PazArchive, ResourceKind};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::Component;
use std::path::{Path, PathBuf};
use std::rc::Rc;
#[derive(Debug, Clone)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub logical_w: f32,
    pub logical_h: f32,
    /// Optional PNG `tEXt` crop margins `[ol, or, ot, ob]` used by Musica stand images.
    pub offsets: [i32; 4],
    pub rgba: Vec<u8>,
}
impl Image {
    pub fn logical_size(&self) -> (f32, f32) {
        (self.logical_w, self.logical_h)
    }
    pub fn density(&self) -> (f32, f32) {
        (
            self.w as f32 / self.logical_w.max(1.0),
            self.h as f32 / self.logical_h.max(1.0),
        )
    }
}
const SLOT_NAMES: &[(&str, usize)] = &[
    ("scr", 0),
    ("bg", 1),
    ("st", 3),
    ("sys", 4),
    ("bgm", 5),
    ("voice", 6),
    ("se", 7),
];
#[derive(Debug)]
struct OverrideMount {
    files: HashMap<String, PathBuf>,
}
impl OverrideMount {
    fn open(root: PathBuf) -> anyhow::Result<Self> {
        if !root.is_dir() {
            anyhow::bail!("override 目录不存在: {}", root.display());
        }
        validate_override_config(&root)?;
        let mut files = HashMap::new();
        let mut pending = vec![root.clone()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let file_type = entry.file_type()?;
                if file_type.is_symlink() {
                    log::warn!(
                        "忽略 override 符号链接: {}", entry.path().display()
                    );
                    continue;
                }
                if file_type.is_dir() {
                    pending.push(entry.path());
                    continue;
                }
                if !file_type.is_file() {
                    continue;
                }
                let relative = entry.path().strip_prefix(&root)?.to_path_buf();
                let key = canonical_relative_path(&relative)?;
                if let Some(previous) = files.insert(key.clone(), entry.path()) {
                    anyhow::bail!(
                        "override 大小写折叠后重名 {key}: {} / {}", previous
                        .display(), relative.display()
                    );
                }
            }
        }
        log::info!("override: {}（{} 文件）", root.display(), files.len());
        Ok(OverrideMount { files })
    }
    fn path(&self, group: &str, name: &str) -> Option<&PathBuf> {
        let name = canonical_resource_name(name)?;
        self.files.get(&format!("{group}/{name}"))
    }
    fn path_by_key(&self, key: &str) -> Option<&PathBuf> {
        self.files.get(&key.to_ascii_lowercase())
    }
    fn read(&self, group: &str, name: &str) -> Option<Vec<u8>> {
        let path = self.path(group, name)?;
        fs::read(path)
            .map_err(|error| {
                log::warn!("读取 override {} 失败: {error}", path.display())
            })
            .ok()
    }
    fn contains(&self, group: &str, name: &str) -> bool {
        self.path(group, name).is_some()
    }
}
fn canonical_relative_path(path: &Path) -> anyhow::Result<String> {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                let part = part
                    .to_str()
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "override 路径不是 UTF-8: {}", path.display()
                        )
                    })?;
                if part.contains(':') || part.contains('\0') {
                    anyhow::bail!(
                        "override 路径包含非法字符: {}", path.display()
                    );
                }
                parts.push(part.to_ascii_lowercase());
            }
            _ => anyhow::bail!("override 路径非法: {}", path.display()),
        }
    }
    Ok(parts.join("/"))
}
pub(crate) fn canonical_resource_name(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let mut parts = Vec::new();
    for part in name.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') || part.contains('\0') {
            log::warn!("拒绝非法资源路径: {name:?}");
            return None;
        }
        parts.push(part.to_ascii_lowercase());
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}
fn validate_override_config(root: &Path) -> anyhow::Result<()> {
    let path = root.join("override.toml");
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(());
    };
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().trim_matches(['"', '\'']);
        match key {
            "format_version" if value != "1" => {
                anyhow::bail!("不支持的 override format_version={value}")
            }
            "script_encoding" if !value.eq_ignore_ascii_case("utf-8") => {
                anyhow::bail!("override 脚本目前只支持 UTF-8，不支持 {value}")
            }
            _ => {}
        }
    }
    Ok(())
}
#[derive(Clone, Debug)]
pub enum MovieSource {
    File(PathBuf),
    Archive { archive: PathBuf, name: String, xor_key: u8 },
    Unavailable(String),
}
impl MovieSource {
    pub(crate) fn materialize(&self) -> Result<PathBuf, String> {
        match self {
            MovieSource::Unavailable(name) => {
                Err(format!("movie source unavailable on this platform: {name}"))
            }
            MovieSource::File(path) => Ok(path.clone()),
            MovieSource::Archive { archive, name, xor_key: _ } => {
                let metadata = std::fs::metadata(archive)
                    .map_err(|error| format!("stat {}: {error}", archive.display()))?;
                let modified = metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |duration| duration.as_nanos());
                let cache_root = dirs::cache_dir()
                    .unwrap_or_else(std::env::temp_dir)
                    .join("eden")
                    .join("movies");
                std::fs::create_dir_all(&cache_root)
                    .map_err(|error| {
                        format!("create {}: {error}", cache_root.display())
                    })?;
                let safe_name = Path::new(name)
                    .file_name()
                    .and_then(|value| value.to_str())
                    .ok_or_else(|| format!("invalid movie name {name:?}"))?;
                let output = cache_root
                    .join(
                        format!(
                            "{}-{:x}-{:x}.{}", Path::new(safe_name).file_stem()
                            .and_then(| value | value.to_str()).unwrap_or("movie"),
                            metadata.len(), modified, Path::new(safe_name).extension()
                            .and_then(| value | value.to_str()).unwrap_or("avi")
                        ),
                    );
                if output.is_file() {
                    return Ok(output);
                }
                log::info!("解包影片 {safe_name} → {}", output.display());
                let archive = PazArchive::open_auto(archive, 9, true)
                    .map_err(|error| format!("open movie archive: {error}"))?;
                let bytes = archive
                    .read(safe_name)
                    .map_err(|error| format!("read movie {safe_name}: {error}"))?;
                let nonce = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |duration| duration.as_nanos());
                let temporary = output
                    .with_extension(
                        format!(
                            "{}.tmp-{}-{nonce}", output.extension().and_then(| value |
                            value.to_str()).unwrap_or("avi"), std::process::id()
                        ),
                    );
                std::fs::write(&temporary, &bytes)
                    .map_err(|error| format!("write {}: {error}", temporary.display()))?;
                if let Err(error) = std::fs::rename(&temporary, &output) {
                    if output.is_file() {
                        let _ = std::fs::remove_file(&temporary);
                    } else {
                        return Err(format!("publish {}: {error}", output.display()));
                    }
                }
                Ok(output)
            }
        }
    }
}
const IMAGE_CACHE_BUDGET: usize = 128 * 1024 * 1024;
const ANI_CACHE_BUDGET: usize = 64 * 1024 * 1024;

struct ByteLru<V> {
    map: HashMap<String, (V, usize, u64)>,
    bytes: usize,
    clock: u64,
    budget: usize,
}

impl<V: Clone> ByteLru<V> {
    fn new(budget: usize) -> Self {
        Self {
            map: HashMap::new(),
            bytes: 0,
            clock: 0,
            budget,
        }
    }

    fn get(&mut self, key: &str) -> Option<V> {
        self.clock = self.clock.wrapping_add(1);
        let tick = self.clock;
        self.map.get_mut(key).map(|entry| {
            entry.2 = tick;
            entry.0.clone()
        })
    }

    fn contains_key(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    fn insert(&mut self, key: String, value: V, cost: usize) -> Vec<V> {
        let mut evicted = Vec::new();
        self.clock = self.clock.wrapping_add(1);
        let tick = self.clock;
        if let Some((old, old_cost, _)) = self.map.insert(key, (value, cost, tick)) {
            self.bytes = self.bytes.saturating_sub(old_cost);
            evicted.push(old);
        }
        self.bytes = self.bytes.saturating_add(cost);
        while self.bytes > self.budget && self.map.len() > 1 {
            let Some(victim) = self
                .map
                .iter()
                .min_by_key(|(_, (_, _, last))| *last)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some((old, old_cost, _)) = self.map.remove(&victim) {
                self.bytes = self.bytes.saturating_sub(old_cost);
                evicted.push(old);
            }
        }
        evicted
    }

    fn remove(&mut self, key: &str) -> Option<V> {
        let (old, old_cost, _) = self.map.remove(key)?;
        self.bytes = self.bytes.saturating_sub(old_cost);
        Some(old)
    }
}

fn image_cost(key: &str, img: &Image) -> usize {
    img.rgba.len().saturating_add(key.len())
}

fn ani_cost(key: &str, ani: &Ani) -> usize {
    ani.frames
        .iter()
        .map(|f| f.rgba.len())
        .fold(key.len(), usize::saturating_add)
}

pub struct Vfs {
    root: PathBuf,
    profile: crate::profile::GameProfile,
    override_mount: Option<OverrideMount>,
    xor_key: u8,
    archives: RefCell<HashMap<&'static str, Option<Rc<PazArchive>>>>,
    translations: HashMap<&'static str, PazArchive>,
    background_patch: Option<crate::fuyinpak::BackgroundPatch>,
    speaker_patch: Option<crate::localization::SpeakerPatch>,
    translated_movie: Option<PathBuf>,
    chinese: bool,
    native_chinese: bool,
    localization: Option<crate::localization::LocalizationMount>,
    localization_error: RefCell<Option<String>>,
    scripts: RefCell<HashMap<String, Option<Rc<ScriptIr>>>>,
    images: RefCell<ByteLru<Rc<Image>>>,
    anis: RefCell<ByteLru<Rc<Ani>>>,
}
fn translation_path(root: &Path, group: &str) -> Option<PathBuf> {
    [format!("{group}_cn.paz"), format!("cn{group}.paz")]
        .into_iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file())
}

/// 原生简体中文版：基础 scr.paz 里的脚本本身就是 GBK 文本（没有再套 `*_cn.paz`）。
/// 抽样若干脚本，要求 GB2312 双字节足够多、其它非 ASCII 字节（GBK 扩展字等）不超过 5%。
fn detect_native_chinese(archive: &PazArchive, scripts: &[String]) -> bool {
    const MAX_SAMPLES: usize = 12;
    let step = (scripts.len() / MAX_SAMPLES).max(1);
    let (mut pairs, mut other) = (0usize, 0usize);
    for name in scripts.iter().step_by(step).take(MAX_SAMPLES) {
        let Some(entry) = archive.find(name) else { continue };
        let Ok(mut bytes) = archive.read(&entry.name) else { continue };
        archive.decode_resource(&entry.name, entry.size, ResourceKind::Script, &mut bytes);
        let (p, o) = eden_formats::script::gb2312_pair_stats(&bytes);
        pairs += p;
        other += o;
    }
    log::info!("Minori 原生中文检测：GB2312 双字节 {pairs}，其它非 ASCII 字节 {other}");
    is_native_chinese_sample(pairs, other)
}

fn is_native_chinese_sample(pairs: usize, other: usize) -> bool {
    pairs >= 200 && other * 20 <= pairs
}

/// 原生中文版的附加内容目录（如 `r18_cn`）：名字以 `_cn` 结尾、内含与根目录同名的 PAZ。
fn overlay_dir(root: &Path) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(root)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.to_ascii_lowercase().ends_with("_cn"))
                && SLOT_NAMES.iter().any(|(group, _)| path.join(format!("{group}.paz")).is_file())
        })
        .collect();
    dirs.sort();
    dirs.into_iter().next()
}

impl Vfs {
    pub fn open(root: impl Into<PathBuf>) -> anyhow::Result<Self> {
        Self::open_with_override(root, None)
    }
    pub fn open_with_override(
        root: impl Into<PathBuf>,
        override_root: Option<PathBuf>,
    ) -> anyhow::Result<Self> {
        let root = root.into();
        if !root.is_dir() {
            anyhow::bail!("游戏目录不存在: {}", root.display());
        }
        let script_archive = PazArchive::open_auto(&root.join("scr.paz"), 0, false)?;
        log::info!("Minori PAZ prefix={:?}, scheme={}", script_archive.prefix, script_archive.scheme_title());
        let scripts: Vec<String> = script_archive.entries.iter().filter(|e| e.name.to_ascii_lowercase().ends_with(".sc")).map(|e| e.name.clone()).collect();
        let requested = std::env::var("MINORI_PROFILE").unwrap_or_else(|_| "auto".into());
        let profile = crate::profile::GameProfile::infer(&script_archive.prefix, &requested, &scripts)?;
        log::info!("Minori profile={}, entry={}, canvas={:?}", profile.id, profile.entry_script, profile.canvas);
        let language = std::env::var("MINORI_LANGUAGE").unwrap_or_else(|_| "auto".into());
        anyhow::ensure!(matches!(language.as_str(), "auto" | "ja" | "zh-CN"), "不支持的语言：{language}");
        let native_chinese = detect_native_chinese(&script_archive, &scripts);
        if native_chinese && language == "ja" {
            log::warn!("Minori：脚本本身是简体中文，没有日文版可切换，忽略 ja");
        }
        let paz_chinese = !native_chinese && language != "ja" && translation_path(&root, "scr").is_some();
        let localization = if language != "ja" && !paz_chinese && !native_chinese {
            crate::localization::LocalizationMount::discover(&root, &scripts)?
        } else { None };
        let chinese = native_chinese || paz_chinese || localization.is_some();
        ensure!(language != "zh-CN" || chinese, "未发现可验证的中文脚本数据（PAZ 或 MYS）");
        let mut translations = HashMap::new();
        let mut background_patch = None;
        let mut translated_movie = None;
        if paz_chinese {
            for &(group, slot) in SLOT_NAMES {
                let Some(path) = translation_path(&root, group) else { continue };
                if group == "bg" {
                    background_patch = crate::fuyinpak::BackgroundPatch::open(&path)?;
                    if background_patch.is_some() { continue; }
                }
                let archive = PazArchive::open_auto(&path, slot, false)?;
                if group == "scr" {
                    ensure!(
                        scripts.iter().any(|name| archive.find(name).is_some()),
                        "汉化 PAZ 不包含当前游戏的脚本"
                    );
                    for entry in &archive.entries {
                        if entry.name.to_ascii_lowercase().ends_with(".sc") {
                            let mut bytes = archive.read(&entry.name)?;
                            archive.decode_resource(&entry.name, entry.size, ResourceKind::Script, &mut bytes);
                            ScriptIr::try_parse_chinese_bytes(&bytes)
                                .map_err(anyhow::Error::msg)
                                .with_context(|| format!("汉化脚本解码失败：{}", entry.name))?;
                        }
                    }
                }
                translations.insert(group, archive);
            }
            translated_movie = translation_path(&root, "mov");
            if let Some(path) = &translated_movie { PazArchive::open_auto(path, 9, true)?; }
        }
        if native_chinese {
            if let Some(dir) = overlay_dir(&root) {
                for &(group, slot) in SLOT_NAMES {
                    let path = dir.join(format!("{group}.paz"));
                    if !path.is_file() { continue; }
                    match PazArchive::open_auto(&path, slot, false) {
                        Ok(archive) => { translations.insert(group, archive); }
                        Err(error) => log::warn!("附加目录 {} 的 {group}.paz 打开失败，已跳过：{error}", dir.display()),
                    }
                }
                log::info!("Minori 附加内容目录：{}", dir.display());
            }
        }
        log::info!("Minori language={} source={}", if chinese { "zh-CN" } else { "ja" }, if localization.is_some() { "MYS" } else if paz_chinese { "PAZ" } else if native_chinese { "native" } else { "original" });
        let explicit_override = override_root.is_some();
        let override_root = override_root.unwrap_or_else(|| root.join("override"));
        let override_mount = if override_root.is_dir() {
            Some(OverrideMount::open(override_root)?)
        } else if explicit_override {
            anyhow::bail!("override 目录不存在: {}", override_root.display());
        } else {
            None
        };
        let speaker_patch = if paz_chinese {
            crate::localization::SpeakerPatch::open(&root.join("name.acr"))?
        } else { None };
        let mut vfs = Vfs {
            root,
            profile,
            override_mount,
            xor_key: 0xAA,
            archives: RefCell::new(HashMap::from([("scr", Some(Rc::new(script_archive)))])),
            translations,
            background_patch,
            speaker_patch,
            translated_movie,
            chinese,
            native_chinese,
            localization,
            localization_error: RefCell::new(None),
            scripts: RefCell::new(HashMap::new()),
            images: RefCell::new(ByteLru::new(IMAGE_CACHE_BUDGET)),
            anis: RefCell::new(ByteLru::new(ANI_CACHE_BUDGET)),
        };
        if let Some(title) = vfs
            .image("topMenu0.png")
            .or_else(|| vfs.image("topmenu/TopMenuA.png"))
            .or_else(|| vfs.image("topmenu/topMenuMemories.png"))
            .or_else(|| vfs.image("topmenu/topmenu.png"))
        {
            if (640..=3840).contains(&title.w) && (480..=2160).contains(&title.h) {
                vfs.profile.canvas = [title.w, title.h];
            }
        }
        Ok(vfs)
    }
    pub fn entry_names(&self, group: &'static str) -> Vec<String> {
        self.archive(group)
            .map(|arc| arc.entries.iter().map(|e| e.name.clone()).collect())
            .unwrap_or_default()
    }
    pub fn script_names(&self) -> Vec<String> {
        self.archive("scr").map(|arc| arc.entries.iter().filter(|e| e.name.to_ascii_lowercase().ends_with(".sc")).map(|e| e.name.clone()).collect()).unwrap_or_default()
    }
    pub fn profile(&self) -> &crate::profile::GameProfile { &self.profile }
    pub fn has_override(&self) -> bool {
        self.override_mount.is_some()
    }
    pub fn is_chinese(&self) -> bool { self.chinese }
    pub fn localization_error(&self) -> Option<String> { self.localization_error.borrow().clone() }
    fn localization_failure(&self, name: &str, error: impl std::fmt::Display) {
        let message = format!("汉化资源读取失败 {name}：{error}");
        log::error!("{message}");
        *self.localization_error.borrow_mut() = Some(message);
    }
    pub fn has_script_overrides(&self) -> bool {
        self.chinese || self.override_mount
            .as_ref()
            .is_some_and(|mount| mount.files.keys().any(|key| key.starts_with("scr/")))
    }
    fn override_path(&self, group: &str, name: &str) -> Option<&PathBuf> {
        self.override_mount.as_ref()?.path(group, name)
    }
    fn read_override(&self, group: &str, name: &str) -> Option<Vec<u8>> {
        self.override_mount.as_ref()?.read(group, name)
    }
    fn has_override_entry(&self, group: &str, name: &str) -> bool {
        self.override_mount.as_ref().is_some_and(|mount| mount.contains(group, name))
    }
    fn archive(&self, group: &'static str) -> Option<Rc<PazArchive>> {
        let mut arcs = self.archives.borrow_mut();
        if let Some(cached) = arcs.get(group) {
            return cached.clone();
        }
        let slot = SLOT_NAMES.iter().find(|(g, _)| *g == group).map(|(_, s)| *s)?;
        let path = self.root.join(format!("{group}.paz"));
        let opened = PazArchive::open_auto(&path, slot, false)
            .map_err(|e| {
                log::warn!("打开 {} 失败: {e}", path.display());
                e
            })
            .ok()
            .map(Rc::new);
        arcs.insert(group, opened.clone());
        opened
    }
    fn read_entry(&self, group: &'static str, name: &str) -> Option<Vec<u8>> {
        let base;
        let arc = if let Some(translated) = self.translations.get(group).filter(|arc| arc.find(name).is_some()) {
            translated
        } else {
            base = self.archive(group)?;
            &base
        };
        let entry = arc.find(name)?;
        let entry_name = entry.name.clone();
        let mut data = arc
            .read(&entry_name)
            .map_err(|e| {
                log::warn!("读取 {group}:{entry_name} 失败: {e}");
                e
            })
            .ok()?;
        if let Some(kind) = ResourceKind::from_name(&entry_name) {
            arc.decode_resource(&entry_name, entry.size, kind, &mut data);
        }
        Some(data)
    }
    fn read_resource(&self, group: &'static str, name: &str) -> Option<Vec<u8>> {
        self.read_override(group, name).or_else(|| self.read_entry(group, name))
    }
    pub fn read_entry_debug(&self, group: &'static str, name: &str) -> Option<Vec<u8>> {
        self.read_resource(group, name)
    }
    pub fn movie_subtitle(&self, movie_name: &str) -> Option<Vec<u8>> {
        const MAX_SUBTITLE_BYTES: u64 = 4 * 1024 * 1024;
        let safe_name = Path::new(movie_name)
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or(movie_name);
        let stem = Path::new(safe_name)
            .file_stem()
            .and_then(|value| value.to_str())?;
        let read_bounded = |path: &Path| -> Option<Vec<u8>> {
            let meta = fs::metadata(path).ok()?;
            if !meta.is_file() || meta.len() > MAX_SUBTITLE_BYTES {
                return None;
            }
            fs::read(path).ok()
        };
        let ass_name = format!("{stem}.ass");
        if self.chinese {
            let zh_name = format!("{stem}.zh-CN.ass");
            if let Some(bytes) = self.read_override("mov", &zh_name).or_else(|| self.read_override("mov", &ass_name)) {
                return Some(bytes);
            }
            for candidate in [
                self.root.join("movie").join(&zh_name),
                self.root.join(&zh_name),
                self.root.join("movie").join(&ass_name),
                self.root.join(&ass_name),
            ] {
                if let Some(bytes) = read_bounded(&candidate) {
                    return Some(bytes);
                }
            }
            if let Some(mount) = self.localization.as_ref().filter(|m| m.contains(&ass_name)) {
                match mount.read(&ass_name) {
                    Ok(Some(bytes)) if (bytes.len() as u64) <= MAX_SUBTITLE_BYTES => return Some(bytes),
                    Ok(_) => {}
                    Err(error) => log::warn!("读取 MYS 字幕 {ass_name} 失败（跳过字幕）：{error}"),
                }
            }
            for group in ["sys", "scr"] {
                if let Some(arc) = self.translations.get(group) {
                    if let Some(entry) = arc.find(&ass_name) {
                        if let Ok(bytes) = arc.read(&entry.name) {
                            return Some(bytes);
                        }
                    }
                }
            }
        } else {
            let ja_name = format!("{stem}.ja.ass");
            if let Some(bytes) = self.read_override("mov", &ja_name) {
                return Some(bytes);
            }
            for candidate in [
                self.root.join("movie").join(&ja_name),
                self.root.join(&ja_name),
            ] {
                if let Some(bytes) = read_bounded(&candidate) {
                    return Some(bytes);
                }
            }
        }
        None
    }
    pub(crate) fn movie_source(&self, name: &str) -> MovieSource {
        let safe_name = Path::new(name)
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or(name);
        let mp4_name = Path::new(safe_name)
            .file_stem()
            .and_then(|value| value.to_str())
            .filter(|_| !safe_name.eq_ignore_ascii_case("mp4"))
            .map(|stem| format!("{stem}.mp4"));
        if let Some(mp4_name) = &mp4_name {
            if let Some(path) = self.override_path("mov", mp4_name) {
                if !mp4_name.eq_ignore_ascii_case(safe_name) {
                    log::info!(
                        "影片 override 用转码产物 {safe_name} → {}", path
                        .display()
                    );
                }
                return MovieSource::File(path.clone());
            }
        }
        if let Some(path) = self.override_path("mov", safe_name) {
            return MovieSource::File(path.clone());
        }
        let mut candidates = Vec::with_capacity(4);
        if let Some(mp4_name) = &mp4_name {
            candidates.push(self.root.join("movie").join(mp4_name));
            candidates.push(self.root.join(mp4_name));
        }
        candidates.push(self.root.join("movie").join(safe_name));
        candidates.push(self.root.join(safe_name));
        for candidate in candidates {
            if candidate.is_file() {
                return MovieSource::File(candidate);
            }
        }
        if let Some(translated) = &self.translated_movie {
            if let Ok(archive) = PazArchive::open_auto(translated, 9, true) {
                if archive.find(safe_name).is_some() {
                    return MovieSource::Archive { archive: translated.clone(), name: safe_name.to_ascii_lowercase(), xor_key: archive.xor_key };
                }
            }
        }
        MovieSource::Archive {
            archive: self.root.join("mov.paz"),
            name: safe_name.to_ascii_lowercase(),
            xor_key: self.xor_key,
        }
    }
    pub fn script(&self, name: &str) -> Option<Rc<ScriptIr>> {
        let key = canonical_resource_name(name)?;
        if let Some(Some(hit)) = self.scripts.borrow().get(&key) {
            return Some(Rc::clone(hit));
        }
        let ir = self.script_raw(&key).and_then(|ir| {
            eden_formats::script_include::expand_includes(&key, ir, |target| {
                self.script_raw(target).ok_or_else(|| anyhow::anyhow!("Minori #include target missing or unreadable: {target}"))
            }).map(Rc::new).map_err(|error| log::error!("Minori script {key}: {error}")).ok()
        });
        self.scripts.borrow_mut().insert(key, ir.clone());
        ir
    }
    fn script_raw(&self, name: &str) -> Option<ScriptIr> {
        let key = canonical_resource_name(name)?;
        if let Some(bytes) = self.read_override("scr", &key) {
            match String::from_utf8(bytes) {
                Ok(text) => {
                    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                    Some(ScriptIr::parse(text))
                }
                Err(error) => {
                    log::error!("override 脚本不是 UTF-8 {key}: {error}");
                    None
                }
            }
        } else if let Some(mount) = self.localization.as_ref().filter(|m| m.contains(&key)) {
            match mount.read(&key) {
                Ok(Some(bytes)) => match ScriptIr::try_parse_chinese_bytes(&bytes) {
                    Ok(ir) => Some(ir),
                    Err(error) => {
                        self.localization_failure(&key, error);
                        None
                    }
                },
                Ok(None) => { self.localization_failure(&key, "已匹配成员消失"); None }
                Err(error) => { self.localization_failure(&key, error); None }
            }
        } else {
            self.read_entry("scr", &key)
                .map(|bytes| if self.native_chinese {
                    // 原生中文版由英文版改制，脚本里的 `[e]` / `[j]` 行取英文版一侧。
                    ScriptIr::parse_chinese_bytes(&eden_formats::script::select_edition_lines(&bytes, b'e'))
                } else if self.translations.get("scr").is_some_and(|archive| archive.find(&key).is_some()) {
                    let mut ir = ScriptIr::parse_chinese_bytes(&bytes);
                    crate::localization::restore_panel_lines(&mut ir, || {
                        let archive = self.archive("scr")?;
                        let entry = archive.find(&key)?;
                        let mut original = archive.read(&entry.name).ok()?;
                        archive.decode_resource(&entry.name, entry.size, ResourceKind::Script, &mut original);
                        Some(ScriptIr::parse_bytes(&original))
                    });
                    if let Some(speakers) = &self.speaker_patch {
                        speakers.apply(&mut ir);
                    }
                    ir
                } else { ScriptIr::parse_bytes(&bytes) })
        }
    }
    pub fn image(&self, name: &str) -> Option<Rc<Image>> {
        if name.eq_ignore_ascii_case("~host-panel") {
            return Some(Rc::new(Image { w: 1, h: 1, logical_w: 1.0, logical_h: 1.0, offsets: [0; 4], rgba: vec![16, 20, 30, 220] }));
        }
        if name.eq_ignore_ascii_case("~select-bg") {
            return Some(Rc::new(Image { w: 1, h: 1, logical_w: 1.0, logical_h: 1.0, offsets: [0; 4], rgba: vec![20, 32, 56, 210] }));
        }
        if name.eq_ignore_ascii_case("~select-hover") {
            return Some(Rc::new(Image { w: 1, h: 1, logical_w: 1.0, logical_h: 1.0, offsets: [0; 4], rgba: vec![56, 108, 180, 235] }));
        }
        let direct_path = Path::new(name);
        let direct_file = direct_path.is_file();
        let canonical = if name.starts_with("~anif:") {
            Some(name.to_ascii_lowercase())
        } else if direct_file && direct_path.is_absolute() {
            None
        } else {
            canonical_resource_name(name)
        };
        if canonical.is_none() && !direct_file {
            return None;
        }
        let key = canonical
            .clone()
            .unwrap_or_else(|| {
                format!(
                    "~file:{}", direct_path.to_string_lossy().replace('\\', "/")
                    .to_ascii_lowercase()
                )
            });
        if let Some(hit) = self.images.borrow_mut().get(&key) {
            return Some(hit);
        }
        if let Some((filter, source)) = canonical.as_deref().and_then(|key| {
            key.strip_prefix("[mono]").map(|name| (false, name))
                .or_else(|| key.strip_prefix("[sepia]").map(|name| (true, name)))
        }) {
            if let Some(mut image) = self.image(source).map(|image| (*image).clone()) {
                for pixel in image.rgba.chunks_exact_mut(4) {
                    let [r, g, b] = std::array::from_fn(|i| u32::from(pixel[i]));
                    if filter {
                        pixel[0] = ((393 * r + 769 * g + 189 * b) / 1000).min(255) as u8;
                        pixel[1] = ((349 * r + 686 * g + 168 * b) / 1000).min(255) as u8;
                        pixel[2] = ((272 * r + 534 * g + 131 * b) / 1000).min(255) as u8;
                    } else {
                        let gray = ((299 * r + 587 * g + 114 * b) / 1000) as u8;
                        pixel[..3].fill(gray);
                    }
                }
                let image = Rc::new(image);
                let cost = image_cost(&key, &image);
                self.images.borrow_mut().insert(key, Rc::clone(&image), cost);
                return Some(image);
            }
        }
        let mut img: Option<Rc<Image>> = None;
        if let Some(resource_key) = canonical.as_deref() {
            for group in ["bg", "st", "sys"] {
                if let Some(bytes) = self.read_override(group, resource_key) {
                    img = decode_png(&bytes)
                        .map(|mut image| {
                            if let Some(base) = self
                                .read_entry(group, resource_key)
                                .and_then(|bytes| decode_png(&bytes).ok())
                            {
                                image.logical_w = base.logical_w;
                                image.logical_h = base.logical_h;
                            }
                            image
                        })
                        .map_err(|e| {
                            log::warn!(
                                "override PNG 解码失败 {group}/{resource_key}: {e}"
                            )
                        })
                        .ok()
                        .map(Rc::new);
                    break;
                }
                if group == "bg" {
                    if let Some(patch) = self.background_patch.as_ref().filter(|p| p.contains(resource_key)) {
                        match patch.read(resource_key).and_then(|bytes| crate::localization::bitmap(&bytes, None)) {
                            Ok(image) => {
                                img = Some(Rc::new(image));
                                break;
                            }
                            Err(error) => {
                                if crate::host::strict_mode_from_env() {
                                    self.localization_failure(resource_key, error);
                                    return None;
                                }
                                log::warn!("汉化背景补丁解码失败 {resource_key}（回退原版）：{error}");
                            }
                        }
                    }
                }
                if let Some(bytes) = self.read_entry(group, resource_key) {
                    if let Some(mount) = self.localization.as_ref().filter(|m| m.contains(resource_key)) {
                        let localized = (|| -> anyhow::Result<Image> {
                            let patch = mount.read(resource_key)?.ok_or_else(|| anyhow::anyhow!("MYS 成员消失"))?;
                            if patch.starts_with(b"BM") {
                                let base = if patch.get(2..6) == Some(&[0, 0, 0, 0]) { Some(decode_png(&bytes)?) } else { None };
                                crate::localization::bitmap(&patch, base)
                            } else { decode_png(&patch) }
                        })();
                        match localized {
                            Ok(image) => img = Some(Rc::new(image)),
                            Err(error) => {
                                if crate::host::strict_mode_from_env() {
                                    self.localization_failure(resource_key, error);
                                    return None;
                                }
                                log::warn!("汉化 MYS 图像解码失败 {resource_key}（回退原版）：{error}");
                                img = decode_png(&bytes)
                                    .map_err(|e| log::warn!("原版 PNG 解码失败 {resource_key}: {e}"))
                                    .ok()
                                    .map(Rc::new);
                            }
                        }
                    } else {
                        img = decode_png(&bytes)
                            .map_err(|e| log::warn!("PNG 解码失败 {resource_key}: {e}"))
                            .ok().map(Rc::new);
                    }
                    break;
                }
            }
            if img.is_none() {
                let sqz_key = resource_key
                    .strip_suffix(".png")
                    .map(|stem| format!("{stem}.sqz"))
                    .unwrap_or_else(|| resource_key.to_string());
                if sqz_key.ends_with(".sqz") {
                    for group in ["st", "bg", "sys"] {
                        if let Some(bytes) = self.read_entry(group, &sqz_key) {
                            if let Ok(sqz) = eden_formats::sqz::Sqz::parse(bytes) {
                                if let Ok(rgba) = sqz.decode_frame(0) {
                                    img = Some(Rc::new(Image {
                                        w: sqz.width,
                                        h: sqz.height,
                                        logical_w: sqz.width as f32,
                                        logical_h: sqz.height as f32,
                                        offsets: [0; 4],
                                        rgba,
                                    }));
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
        if img.is_none() && direct_file {
            img = std::fs::read(name)
                .map_err(|e| {
                    log::warn!("读取 {name} 失败: {e}");
                    e
                })
                .ok()
                .and_then(|b| decode_png(&b).ok())
                .map(Rc::new);
        }
        if let Some(ref image) = img {
            let cost = image_cost(&key, image);
            let evicted = self.images.borrow_mut().insert(key, Rc::clone(image), cost);
            drop(evicted);
        }
        img
    }
    pub fn ani(&self, png_name: &str) -> Option<Rc<Ani>> {
        let key = canonical_resource_name(png_name)?;
        let ani_key = format!(
            "{}.ani", key.strip_suffix(".png").unwrap_or(key.as_str())
        );
        if let Some(hit) = self.anis.borrow_mut().get(&ani_key) {
            return Some(hit);
        }
        if self.background_patch.as_ref().is_some_and(|patch| patch.contains(&key))
            || (self.has_override_entry("bg", &key) && !self.has_override_entry("bg", &ani_key))
        {
            return None;
        }
        let ani = self
            .read_resource("bg", &ani_key)
            .or_else(|| self.read_resource("st", &ani_key))
            .and_then(|b| {
                Ani::parse(&b)
                    .map_err(|e| {
                        log::warn!("ani 解析失败 {ani_key}: {e}");
                    })
                    .ok()
            })
            .map(Rc::new);
        if let Some(ref parsed) = ani {
            let cost = ani_cost(&ani_key, parsed);
            let evicted = self.anis.borrow_mut().insert(ani_key, Rc::clone(parsed), cost);
            drop(evicted);
        }
        ani
    }
    pub fn store_image(&self, name: &str, img: Rc<Image>) {
        let key = name.to_ascii_lowercase();
        let cost = image_cost(&key, &img);
        let evicted = self.images.borrow_mut().insert(key, img, cost);
        drop(evicted);
    }
    pub fn invalidate_image(&self, name: &str) {
        let mut evicted = Vec::new();
        if let Some(key) = canonical_resource_name(name) {
            if let Some(old) = self.images.borrow_mut().remove(&key) {
                evicted.push(old);
            }
        }
        let path = Path::new(name);
        if path.is_absolute() {
            let key = format!(
                "~file:{}", path.to_string_lossy().replace('\\', "/")
                .to_ascii_lowercase()
            );
            if let Some(old) = self.images.borrow_mut().remove(&key) {
                evicted.push(old);
            }
        }
        drop(evicted);
    }
    pub fn ani_frame_image(
        &self,
        png_name: &str,
        ani: &Ani,
        frame: usize,
    ) -> Option<(String, f32, f32, f32, f32)> {
        let f = ani.frames.get(frame)?;
        let (density_x, density_y) = self
            .image(png_name)
            .map(|image| image.density())
            .unwrap_or((1.0, 1.0));
        let key = format!(
            "~anif:{}#{}", png_name.strip_suffix(".png").unwrap_or(png_name)
            .to_ascii_lowercase(), frame
        );
        if !self.images.borrow().contains_key(&key) {
            let img = Rc::new(Image {
                w: f.w as u32,
                h: f.h as u32,
                logical_w: f.w as f32 / density_x.max(1e-6),
                logical_h: f.h as f32 / density_y.max(1e-6),
                offsets: [0; 4],
                rgba: f.rgba.clone(),
            });
            let cost = image_cost(&key, &img);
            let evicted = self.images.borrow_mut().insert(key.clone(), img, cost);
            drop(evicted);
        }
        Some((
            key,
            f.x as f32 / density_x.max(1e-6),
            f.y as f32 / density_y.max(1e-6),
            f.w as f32 / density_x.max(1e-6),
            f.h as f32 / density_y.max(1e-6),
        ))
    }
    pub fn override_font(&self) -> Option<(Vec<u8>, String)> {
        let mount = self.override_mount.as_ref()?;
        for key in ["fonts/default.ttf", "fonts/default.otf"] {
            let Some(path) = mount.path_by_key(key) else {
                continue;
            };
            match fs::read(path) {
                Ok(bytes) => return Some((bytes, key.to_string())),
                Err(error) => {
                    log::warn!("读取补丁字体 {} 失败: {error}", path.display())
                }
            }
        }
        None
    }
}
pub fn decode_png(bytes: &[u8]) -> anyhow::Result<Image> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut offsets = [0i32; 4];
    for chunk in &reader.info().uncompressed_latin1_text {
        let idx = match chunk.keyword.as_str() {
            "ol" => 0,
            "or" => 1,
            "ot" => 2,
            "ob" => 3,
            _ => continue,
        };
        if let Ok(v) = chunk.text.trim().parse::<i32>() {
            offsets[idx] = v;
        }
    }
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf)?;
    let (w, h) = (info.width, info.height);
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => {
            let n = (w as usize) * (h as usize);
            let mut out = Vec::with_capacity(n * 4);
            for px in buf.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let n = (w as usize) * (h as usize);
            let mut out = Vec::with_capacity(n * 4);
            for px in &buf[..n] {
                out.extend_from_slice(&[*px, *px, *px, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let n = (w as usize) * (h as usize);
            let mut out = Vec::with_capacity(n * 4);
            for px in buf.chunks_exact(2) {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        other => anyhow::bail!("不支持的颜色类型 {other:?}"),
    };
    Ok(Image {
        w,
        h,
        logical_w: w as f32,
        logical_h: h as f32,
        offsets,
        rgba,
    })
}
pub fn composite_ani(img: &mut Image, ani: &Ani, frame: usize) -> bool {
    let Some(f) = ani.frames.get(frame) else {
        return false;
    };
    let (x0, y0) = (f.x as i64, f.y as i64);
    let mut wrote = false;
    for row in 0..f.h as i64 {
        let dy = y0 + row;
        if dy < 0 || dy >= img.h as i64 {
            continue;
        }
        for col in 0..f.w as i64 {
            let dx = x0 + col;
            if dx < 0 || dx >= img.w as i64 {
                continue;
            }
            let src = ((row * f.w as i64 + col) * 4) as usize;
            let dst = ((dy * img.w as i64 + dx) * 4) as usize;
            let a = f.rgba[src + 3] as u32;
            if a == 0 {
                continue;
            }
            if a == 255 {
                img.rgba[dst..dst + 4].copy_from_slice(&f.rgba[src..src + 4]);
            } else {
                for i in 0..3 {
                    let s = f.rgba[src + i] as u32;
                    let d = img.rgba[dst + i] as u32;
                    img.rgba[dst + i] = ((s * a + d * (255 - a)) / 255) as u8;
                }
                img.rgba[dst + 3] = 255u8.max(img.rgba[dst + 3]);
            }
            wrote = true;
        }
    }
    wrote
}

#[cfg(test)]
mod tests {
    use super::{is_native_chinese_sample, overlay_dir, ByteLru};

    #[test]
    fn native_chinese_sample_needs_many_gb_pairs_and_few_other_bytes() {
        assert!(is_native_chinese_sample(32562, 678));
        assert!(!is_native_chinese_sample(199, 0), "样本太少不下结论");
        assert!(!is_native_chinese_sample(1000, 400), "日文 CP932 的非 GB2312 字节多");
    }

    #[test]
    fn overlay_dir_picks_cn_subdir_with_group_archives_only() {
        let root = std::env::temp_dir().join(format!("minori-overlay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("r18_cn")).unwrap();
        std::fs::create_dir_all(root.join("docs_cn")).unwrap();
        std::fs::create_dir_all(root.join("extra")).unwrap();
        std::fs::write(root.join("r18_cn").join("scr.paz"), b"x").unwrap();
        std::fs::write(root.join("extra").join("scr.paz"), b"x").unwrap();
        assert_eq!(overlay_dir(&root), Some(root.join("r18_cn")));
        std::fs::remove_file(root.join("r18_cn").join("scr.paz")).unwrap();
        assert_eq!(overlay_dir(&root), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn byte_lru_evicts_oldest_over_budget() {
        let mut lru = ByteLru::new(120);
        assert!(lru.insert("a".into(), 1, 60).is_empty());
        assert!(lru.insert("b".into(), 2, 40).is_empty());
        assert_eq!(lru.get("a"), Some(1));
        let evicted = lru.insert("c".into(), 3, 50);
        assert_eq!(evicted, vec![2]);
        assert!(!lru.contains_key("b"));
        assert!(lru.contains_key("a"));
        assert!(lru.contains_key("c"));
        assert_eq!(lru.bytes, 110);
    }
}


