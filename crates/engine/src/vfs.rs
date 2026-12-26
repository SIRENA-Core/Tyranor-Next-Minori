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
fn sqz_frame_key(name: &str, frame: usize) -> Option<String> {
    // Keep the resource suffix: the renderer selects the blend pipeline from it.
    let name = canonical_resource_name(name)?;
    let stem = name.strip_suffix(".sqz").or_else(|| name.strip_suffix(".png"))?;
    Some(format!("~sqz/{frame}/{stem}.png"))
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
    /// 引擎自带的编号补丁包，按优先级从低到高。
    patches: HashMap<&'static str, Vec<PazArchive>>,
    /// 汉化覆盖层，按优先级从低到高。
    translations: HashMap<&'static str, Vec<PazArchive>>,
    background_patch: Option<crate::fuyinpak::BackgroundPatch>,
    speaker_patch: Option<crate::localization::SpeakerPatch>,
    /// 影片覆盖层（编号补丁与汉化），按优先级从低到高。
    movie_layers: Vec<PathBuf>,
    chinese: bool,
    native_chinese: bool,
    localization: Option<crate::localization::LocalizationMount>,
    localization_error: RefCell<Option<String>>,
    scripts: RefCell<HashMap<String, Option<Rc<ScriptIr>>>>,
    edition_lines: std::cell::Cell<Option<bool>>,
    images: RefCell<ByteLru<Rc<Image>>>,
    anis: RefCell<ByteLru<Rc<Ani>>>,
}
/// 引擎自带的编号补丁包 `{group}1.paz`..`{group}9.paz`，按编号升序。
/// 原版引擎打开 `{group}.paz` 后按编号依次叠加，同名条目由编号大的覆盖。
fn patch_paths(root: &Path, group: &str) -> Vec<PathBuf> {
    (1..=9)
        .map(|number| root.join(format!("{group}{number}.paz")))
        .filter(|path| path.is_file())
        .collect()
}

/// 汉化覆盖层，按优先级从低到高：`{group}_cn.paz` 或 `cn{group}.paz`，
/// 然后是对应引擎编号补丁包的 `{group}1_cn.paz`..`{group}9_cn.paz`（编号大的优先）。
fn translation_paths(root: &Path, group: &str) -> Vec<PathBuf> {
    let single = [format!("{group}_cn.paz"), format!("cn{group}.paz")]
        .into_iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file());
    single
        .into_iter()
        .chain((1..=9).map(|number| root.join(format!("{group}{number}_cn.paz"))).filter(|path| path.is_file()))
        .collect()
}

fn open_layers(paths: &[PathBuf], slot: usize, material: bool, strict: bool) -> anyhow::Result<Vec<PazArchive>> {
    let mut layers = Vec::with_capacity(paths.len());
    for path in paths {
        match PazArchive::open_auto(path, slot, material) {
            Ok(archive) => {
                if let Some(wrapper) = archive.wrapper_title() {
                    log::info!("{}：外层加密 {wrapper}，方案 {}", path.display(), archive.scheme_title());
                }
                layers.push(archive);
            }
            Err(error) if !strict => log::warn!("覆盖封包 {} 打不开，已跳过：{error}", path.display()),
            Err(error) => return Err(anyhow::anyhow!("覆盖封包 {} 打不开：{error}", path.display())),
        }
    }
    Ok(layers)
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
        let strict = crate::host::strict_mode_from_env() || language == "zh-CN";
        let mut patches = HashMap::new();
        for &(group, slot) in SLOT_NAMES {
            let layers = open_layers(&patch_paths(&root, group), slot, false, crate::host::strict_mode_from_env())?;
            if !layers.is_empty() {
                log::info!("Minori 编号补丁包 {group}：{} 个", layers.len());
                patches.insert(group, layers);
            }
        }
        let script_layers = if !native_chinese && language != "ja" {
            open_layers(&translation_paths(&root, "scr"), 0, false, strict)?
        } else { Vec::new() };
        let mut script_layers_valid = Vec::with_capacity(script_layers.len());
        for archive in script_layers {
            let belongs = scripts.iter().any(|name| archive.find(name).is_some());
            let decoded = archive.entries.iter().filter(|entry| entry.name.to_ascii_lowercase().ends_with(".sc")).try_for_each(|entry| {
                let mut bytes = archive.read(&entry.name)?;
                archive.decode_resource(&entry.name, entry.size, ResourceKind::Script, &mut bytes);
                ScriptIr::try_parse_chinese_bytes(&bytes)
                    .map(|_| ())
                    .map_err(anyhow::Error::msg)
                    .with_context(|| format!("汉化脚本解码失败：{}", entry.name))
            });
            let problem = if !belongs { Some(anyhow::anyhow!("汉化 PAZ 不包含当前游戏的脚本")) } else { decoded.err() };
            match problem {
                None => script_layers_valid.push(archive),
                Some(error) if strict => return Err(error),
                Some(error) => log::warn!("汉化脚本封包不可用，已跳过：{error:#}"),
            }
        }
        let paz_chinese = !script_layers_valid.is_empty();
        let localization = if language != "ja" && !paz_chinese && !native_chinese {
            crate::localization::LocalizationMount::discover(&root, &scripts)?
        } else { None };
        let chinese = native_chinese || paz_chinese || localization.is_some();
        ensure!(language != "zh-CN" || chinese, "未发现可验证的中文脚本数据（PAZ 或 MYS）");
        let mut translations: HashMap<&'static str, Vec<PazArchive>> = HashMap::new();
        let mut background_patch = None;
        let mut movie_layers = patch_paths(&root, "mov");
        if paz_chinese {
            translations.insert("scr", script_layers_valid);
            for &(group, slot) in SLOT_NAMES.iter().filter(|(group, _)| *group != "scr") {
                let mut paths = translation_paths(&root, group);
                if group == "bg" {
                    if let Some(first) = paths.first() {
                        background_patch = crate::fuyinpak::BackgroundPatch::open(first)?;
                        if background_patch.is_some() { paths.remove(0); }
                    }
                }
                let layers = open_layers(&paths, slot, false, strict)?;
                if !layers.is_empty() {
                    translations.insert(group, layers);
                }
            }
            for path in translation_paths(&root, "mov") {
                match PazArchive::open_auto(&path, 9, true) {
                    Ok(_) => movie_layers.push(path),
                    Err(error) if !strict => log::warn!("汉化影片封包 {} 打不开，已跳过：{error}", path.display()),
                    Err(error) => return Err(anyhow::anyhow!("汉化影片封包 {} 打不开：{error}", path.display())),
                }
            }
        }
        if native_chinese {
            if let Some(dir) = overlay_dir(&root) {
                for &(group, slot) in SLOT_NAMES {
                    let path = dir.join(format!("{group}.paz"));
                    if !path.is_file() { continue; }
                    match PazArchive::open_auto(&path, slot, false) {
                        Ok(archive) => { translations.insert(group, vec![archive]); }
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
            patches,
            translations,
            background_patch,
            speaker_patch,
            movie_layers,
            chinese,
            native_chinese,
            localization,
            localization_error: RefCell::new(None),
            scripts: RefCell::new(HashMap::new()),
            edition_lines: std::cell::Cell::new(None),
            images: RefCell::new(ByteLru::new(IMAGE_CACHE_BUDGET)),
            anis: RefCell::new(ByteLru::new(ANI_CACHE_BUDGET)),
        };
        if let Some(canvas) =
            crate::layout::detect_canvas(|name| vfs.image(name).map(|image| (image.w, image.h)))
        {
            vfs.profile.canvas = canvas;
            log::info!("Minori 画布 {}x{}", canvas[0], canvas[1]);
        }
        Ok(vfs)
    }
    /// 合并基础封包、编号补丁包和汉化覆盖层里的条目名（不区分大小写去重，保持首次出现的顺序）。
    pub fn entry_names(&self, group: &'static str) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let base = self.archive(group);
        base.iter()
            .map(|arc| arc.as_ref())
            .chain(self.patches.get(group).into_iter().flatten())
            .chain(self.translations.get(group).into_iter().flatten())
            .flat_map(|arc| arc.entries.iter())
            .filter(|entry| seen.insert(entry.name.to_ascii_lowercase()))
            .map(|entry| entry.name.clone())
            .collect()
    }
    /// 脚本里有没有 `[e]` / `[j]` 行首前缀（初版/优化演出脚本两套写法）。结果缓存，设置页据此
    /// 决定是否显示演出脚本选项。
    pub fn has_edition_lines(&self) -> bool {
        if let Some(hit) = self.edition_lines.get() {
            return hit;
        }
        let hit = self
            .script_names()
            .iter()
            .any(|name| self.read_entry("scr", name).is_some_and(|bytes| bytes_have_edition_lines(&bytes)));
        self.edition_lines.set(Some(hit));
        hit
    }
    pub fn script_names(&self) -> Vec<String> {
        self.entry_names("scr").into_iter().filter(|name| name.to_ascii_lowercase().ends_with(".sc")).collect()
    }
    fn translation_for(&self, group: &str, name: &str) -> Option<&PazArchive> {
        self.translations.get(group)?.iter().rev().find(|arc| arc.find(name).is_some())
    }
    fn patch_for(&self, group: &str, name: &str) -> Option<&PazArchive> {
        self.patches.get(group)?.iter().rev().find(|arc| arc.find(name).is_some())
    }
    pub fn profile(&self) -> &crate::profile::GameProfile { &self.profile }
    /// 游戏目录里的 exe（原程序），按文件大小从大到小，最多读 64 MiB 的文件。
    /// 只读，用来查原程序数据段里的脚本表、布局表；读不到时返回空。
    pub fn game_executables(&self) -> Vec<Vec<u8>> {
        let Ok(dir) = fs::read_dir(&self.root) else { return Vec::new() };
        let mut found: Vec<(u64, PathBuf)> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))
            .filter_map(|p| Some((fs::metadata(&p).ok()?.len(), p)))
            .filter(|(len, _)| *len <= 64 << 20)
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0));
        found.into_iter().filter_map(|(_, p)| fs::read(p).ok()).collect()
    }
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
        match self.translation_for(group, name) {
            Some(translated) => Self::read_from(translated, group, name),
            None => self.read_untranslated(group, name),
        }
    }
    /// 不看汉化覆盖层：编号补丁包优先，否则取基础封包。
    fn read_untranslated(&self, group: &'static str, name: &str) -> Option<Vec<u8>> {
        match self.patch_for(group, name) {
            Some(patch) => Self::read_from(patch, group, name),
            None => Self::read_from(self.archive(group)?.as_ref(), group, name),
        }
    }
    fn read_from(arc: &PazArchive, group: &str, name: &str) -> Option<Vec<u8>> {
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
                if let Some(arc) = self.translation_for(group, &ass_name) {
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
        for layer in self.movie_layers.iter().rev() {
            if let Ok(archive) = PazArchive::open_auto(layer, 9, true) {
                if archive.find(safe_name).is_some() {
                    return MovieSource::Archive { archive: layer.clone(), name: safe_name.to_ascii_lowercase(), xor_key: archive.xor_key };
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
    /// 读脚本但不放进缓存，供一次性全量扫描用（已缓存的直接复用）。
    pub fn script_uncached(&self, name: &str) -> Option<Rc<ScriptIr>> {
        let key = canonical_resource_name(name)?;
        if let Some(Some(hit)) = self.scripts.borrow().get(&key) {
            return Some(Rc::clone(hit));
        }
        self.script_raw(&key).map(Rc::new)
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
                    // `[e]` / `[j]` 版本前缀留在节点上，由 VM 按设置页的演出脚本选项筛选。
                    ScriptIr::parse_chinese_bytes(&bytes)
                } else if self.translation_for("scr", &key).is_some() {
                    let mut ir = ScriptIr::parse_chinese_bytes(&bytes);
                    crate::localization::restore_panel_lines(&mut ir, || {
                        self.read_untranslated("scr", &key).map(|original| ScriptIr::parse_bytes(&original))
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
        if name == "~white" {
            return Some(Rc::new(Image { w: 1, h: 1, logical_w: 1.0, logical_h: 1.0, offsets: [0; 4], rgba: vec![255; 4] }));
        }
        if name.eq_ignore_ascii_case("~select-bg") {
            return Some(Rc::new(Image { w: 1, h: 1, logical_w: 1.0, logical_h: 1.0, offsets: [0; 4], rgba: vec![20, 32, 56, 210] }));
        }
        if name.eq_ignore_ascii_case("~select-hover") {
            return Some(Rc::new(Image { w: 1, h: 1, logical_w: 1.0, logical_h: 1.0, offsets: [0; 4], rgba: vec![56, 108, 180, 235] }));
        }
        let name = if let Some(rest) = name.strip_prefix("[nolipsync:") {
            rest.split_once(']').map(|(_, tail)| tail).unwrap_or(name)
        } else {
            name
        };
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
    /// PNG is the static fallback even when a companion SQZ exists.
    pub(crate) fn sqz(&self, name: &str) -> Option<eden_formats::sqz::Sqz> {
        let key = canonical_resource_name(name)?;
        let stem = key.strip_suffix(".png").or_else(|| key.strip_suffix(".sqz"))?;
        let file = format!("{stem}.sqz");
        for group in ["st", "bg", "sys"] {
            if self.has_override_entry(group, &key) && !self.has_override_entry(group, &file) {
                return None;
            }
            if let Some(bytes) = self.read_resource(group, &file) {
                return eden_formats::sqz::Sqz::parse(bytes)
                    .map_err(|err| log::warn!("{file}: {err}")).ok();
            }
        }
        None
    }

    pub(crate) fn sqz_image(&self, name: &str, clip: &eden_formats::sqz::Sqz, frame: usize) -> Option<String> {
        let key = sqz_frame_key(name, frame)?;
        if self.images.borrow_mut().get(&key).is_none() {
            let rgba = clip.decode_frame(frame)
                .map_err(|err| log::warn!("{name}: {err}")).ok()?;
            self.store_image(&key, Rc::new(Image {
                w: clip.width, h: clip.height, rgba,
                logical_w: clip.width as f32, logical_h: clip.height as f32,
                offsets: [0; 4],
            }));
        }
        Some(key)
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
        let base = self.image(png_name)?;
        let (density_x, density_y) = base.density();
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
                // 差分沿用立绘渐变的行坐标，计入差分下方被裁掉的像素。
                offsets: [0, 0, 0, base.offsets[3] + (base.logical_h
                    - (f.y as f32 + f.h as f32) / density_y).round() as i32],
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
    /// 游戏目录 `plugin/` 下随游戏发行的字体（原程序用 `AddFontResourceEx` 载入 `plugin/*.font`）。
    /// 只认 TrueType/OpenType 文件头，按文件名排序取第一个能读的。
    pub fn game_font(&self) -> Option<(Vec<u8>, String)> {
        game_plugin_font(&self.root)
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
pub(crate) fn game_plugin_font(root: &Path) -> Option<(Vec<u8>, String)> {
    let dir = fs::read_dir(root.join("plugin")).ok()?;
    let mut paths: Vec<PathBuf> = dir
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("font"))
        })
        .collect();
    paths.sort();
    for path in paths {
        let Ok(bytes) = fs::read(&path) else { continue };
        let sfnt = bytes.len() > 12
            && matches!(&bytes[..4], [0, 1, 0, 0] | b"OTTO" | b"true" | b"ttcf");
        if !sfnt {
            log::warn!("游戏字体 {} 不是 TrueType/OpenType，跳过", path.display());
            continue;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        log::info!("使用游戏自带字体 plugin/{name}");
        return Some((bytes, format!("plugin/{name}")));
    }
    None
}
/// 行首是否出现 `[e]` 或 `[j]`（原程序只认这两个版本标记）。
pub fn bytes_have_edition_lines(bytes: &[u8]) -> bool {
    bytes.windows(3).enumerate().any(|(i, w)| {
        w[0] == b'[' && w[2] == b']' && matches!(w[1], b'e' | b'j') && (i == 0 || bytes[i - 1] == b'\n')
    })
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
    use super::{is_native_chinese_sample, overlay_dir, patch_paths, translation_paths, ByteLru};

    #[test]
    fn animation_cache_keys_preserve_blend_modes() {
        use crate::render::frame::sprite_blend;
        for name in ["ray_ad.png", "noise_ml.png", "light_sc.png", "hair.png"] {
            let key = super::sqz_frame_key(name, 3).unwrap();
            assert_eq!(sprite_blend(&key), sprite_blend(name));
            assert_ne!(key, super::sqz_frame_key(name, 4).unwrap());
        }
    }

    #[test]
    fn native_chinese_sample_needs_many_gb_pairs_and_few_other_bytes() {
        assert!(is_native_chinese_sample(32562, 678));
        assert!(!is_native_chinese_sample(199, 0), "样本太少不下结论");
        assert!(!is_native_chinese_sample(1000, 400), "日文 CP932 的非 GB2312 字节多");
    }

    #[test]
    fn numbered_layers_are_ordered_from_low_to_high_priority() {
        let root = std::env::temp_dir().join(format!("minori-layers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for name in ["scr.paz", "scr2.paz", "scr1.paz", "scr2_cn.paz", "scr1_cn.paz", "scr_cn.paz", "cnscr.paz", "bgm1_cn.paz", "scr10.paz", "scrx_cn.paz"] {
            std::fs::write(root.join(name), b"x").unwrap();
        }
        assert_eq!(patch_paths(&root, "scr"), vec![root.join("scr1.paz"), root.join("scr2.paz")]);
        assert_eq!(
            translation_paths(&root, "scr"),
            vec![root.join("scr_cn.paz"), root.join("scr1_cn.paz"), root.join("scr2_cn.paz")],
            "单个 `_cn` 包在前，编号包按编号升序，编号大的优先级最高"
        );
        assert_eq!(translation_paths(&root, "bgm"), vec![root.join("bgm1_cn.paz")]);
        assert!(translation_paths(&root, "sys").is_empty());
        std::fs::remove_file(root.join("scr_cn.paz")).unwrap();
        assert_eq!(translation_paths(&root, "scr")[0], root.join("cnscr.paz"));
        let _ = std::fs::remove_dir_all(&root);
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


