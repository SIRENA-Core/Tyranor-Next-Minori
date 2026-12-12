use crate::cgdata::{CG_LIST_MODE0, CG_LIST_MODE1, CG_UNLOCK_PAIRS};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
pub const GRID_XS: [f32; 5] = [96.0, 272.0, 448.0, 624.0, 800.0];
pub const GRID_YS: [f32; 5] = [32.0, 144.0, 256.0, 368.0, 480.0];
pub const GRID_XS_HD: [f32; 5] = [64.0, 214.0, 364.0, 514.0, 664.0];
pub const GRID_YS_HD: [f32; 3] = [110.0, 260.0, 410.0];
/// 宿主自绘（没有 `cgmode*.png` 底图）的非 HD 版面：顶上留给标题，底下留给翻页按钮。
pub const GRID_YS_HOST: [f32; 5] = [88.0, 182.0, 276.0, 370.0, 464.0];
pub const CELL_W: f32 = 140.0;
pub const CELL_H: f32 = 90.0;
pub const THUMB_W: f32 = 128.0;
pub const THUMB_H: f32 = 80.0;
pub const BTN_MODE: [f32; 4] = [96.0, 570.0, 448.0, 612.0];
pub const BTN_BACK: [f32; 4] = [600.0, 570.0, 720.0, 612.0];
pub const BTN_NEXT: [f32; 4] = [720.0, 570.0, 844.0, 612.0];
pub const BTN_RETURN: [f32; 4] = [844.0, 570.0, 946.0, 612.0];
pub const BTN_BACK_HD: [f32; 4] = [896.0, 650.0, 1024.0, 718.0];
pub const BTN_NEXT_HD: [f32; 4] = [1024.0, 650.0, 1152.0, 718.0];
pub const BTN_RETURN_HD: [f32; 4] = [1152.0, 650.0, 1280.0, 718.0];
/// 子目录界面族（`memories/cg/`）：7x3 格贴在画面顶部的 `thumbBase.png`（1280x360）上，
/// 页码圆点 `select.png` 在 y=400 居中排一行，底栏按钮取 `baseOver.png` 的局部。坐标取自原程序数据段。
pub mod subdir {
    pub const PER_PAGE: usize = 21;
    pub const COLS: usize = 7;
    pub const CELL_X: [f32; 7] = [36.0, 212.0, 384.0, 560.0, 732.0, 908.0, 1080.0];
    pub const CELL_X1: [f32; 7] = [200.0, 376.0, 552.0, 724.0, 900.0, 1072.0, 1248.0];
    pub const CELL_Y: [f32; 3] = [36.0, 140.0, 244.0];
    pub const CELL_H: f32 = 96.0;
    pub const THUMB_X: [f32; 7] = [43.0, 217.0, 392.0, 566.0, 740.0, 914.0, 1088.0];
    pub const THUMB_Y: [f32; 3] = [41.0, 145.0, 248.0];
    pub const DOT_Y: f32 = 400.0;
    pub const DOT_SIZE: f32 = 48.0;
    pub const BTN_PREV: [f32; 4] = [334.0, 579.0, 537.0, 671.0];
    pub const BTN_EXIT: [f32; 4] = [571.0, 579.0, 707.0, 671.0];
    pub const BTN_NEXT: [f32; 4] = [746.0, 579.0, 886.0, 671.0];
    pub fn cell_rect(cell: usize) -> [f32; 4] {
        let (c, r) = (cell % COLS, cell / COLS);
        [CELL_X[c], CELL_Y[r], CELL_X1[c], CELL_Y[r] + CELL_H]
    }
    /// 缩略图画在格子里，四边按原程序的左上偏移对称内缩。
    pub fn thumb_rect(cell: usize) -> [f32; 4] {
        let cr = cell_rect(cell);
        let (c, r) = (cell % COLS, cell / COLS);
        let (dx, dy) = (THUMB_X[c] - cr[0], THUMB_Y[r] - cr[1]);
        [THUMB_X[c], THUMB_Y[r], cr[2] - dx, cr[3] - dy]
    }
    pub fn dot_rect(page: usize, pages: usize, lw: f32) -> [f32; 4] {
        let x0 = ((lw - pages as f32 * DOT_SIZE) / 2.0).floor();
        let x = x0 + page as f32 * DOT_SIZE;
        [x, DOT_Y, x + DOT_SIZE, DOT_Y + DOT_SIZE]
    }
}
/// 缩略图按原比例缩放到 `THUMB_W x THUMB_H` 以内。
pub fn fit_thumb(w: u32, h: u32) -> (f32, f32) {
    if w == 0 || h == 0 {
        return (THUMB_W, THUMB_H);
    }
    let scale = (THUMB_W / w as f32).min(THUMB_H / h as f32);
    (w as f32 * scale, h as f32 * scale)
}
pub fn cg_list(mode: usize) -> &'static [&'static str] {
    if mode == 0 { CG_LIST_MODE0 } else { CG_LIST_MODE1 }
}
#[derive(Default)]
pub struct CgSeen {
    pub seen: HashSet<String>,
}
impl CgSeen {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut seen = Self::default();
        for line in String::from_utf8_lossy(bytes).lines() {
            let name = line.trim();
            if !name.is_empty() {
                seen.insert(name);
            }
        }
        seen
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut names: Vec<&String> = self.seen.iter().collect();
        names.sort();
        names
            .into_iter()
            .flat_map(|name| name.bytes().chain(std::iter::once(b'\n')))
            .collect()
    }
    pub fn contains(&self, name: &str) -> bool {
        self.seen.contains(&name.to_ascii_lowercase())
    }
    pub fn insert(&mut self, name: &str) {
        self.seen.insert(name.to_ascii_lowercase());
    }
    pub fn apply_pairs(&mut self) {
        for &(a, b) in CG_UNLOCK_PAIRS {
            if self.contains(a) && !self.contains(b) {
                self.insert(b);
            }
        }
    }
}
pub fn cgseen_path() -> PathBuf {
    crate::engine::Engine::save_dir().join("cgseen.tsv")
}
pub fn load_cgseen() -> CgSeen {
    std::fs::read(cgseen_path())
        .ok()
        .map_or_else(CgSeen::default, |bytes| CgSeen::from_bytes(&bytes))
}
pub fn persist_cgseen(seen: &CgSeen) {
    let p = cgseen_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&p, seen.to_bytes()) {
        log::warn!("CG 解锁集持久化失败 {}: {e:?}", p.display());
    }
}
/// 按游戏封包自动整理出的一张 CG：原图、缩略图和同组差分（含原图本身，原图排第一）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicCg {
    pub name: String,
    pub thumb: String,
    pub variants: Vec<String>,
}
/// `ev001a01.png` → (`ev001`, Some('a'))；没有 `[a-z]NN` 差分后缀的返回 (`ev001`, None)。
fn variant_base(name: &str) -> Option<(&str, Option<u8>)> {
    let stem = name.strip_suffix(".png")?;
    let bytes = stem.as_bytes();
    let n = bytes.len();
    let has_suffix = n > 3
        && bytes[n - 3].is_ascii_lowercase()
        && bytes[n - 2].is_ascii_digit()
        && bytes[n - 1].is_ascii_digit();
    Some(if has_suffix { (&stem[..n - 3], Some(bytes[n - 3])) } else { (stem, None) })
}
/// 缩略图条目对应的原图名：`…\thumb\X.png`、`…\cgthumb\X.png`（目录名不区分大小写）
/// 或根目录下的 `th_X.png`。只认 png。
fn thumb_target(sys_name: &str) -> Option<String> {
    let low = sys_name.to_ascii_lowercase().replace('/', "\\");
    if !low.ends_with(".png") {
        return None;
    }
    match low.rsplit_once('\\') {
        Some((dir, file)) => {
            let last = dir.rsplit('\\').next().unwrap_or(dir);
            matches!(last, "thumb" | "cgthumb").then(|| file.to_string())
        }
        None => low.strip_prefix("th_").map(str::to_string),
    }
}
/// 从 sys 封包的缩略图和 bg 封包的原图整理 CG 鉴赏列表。
///
/// 各作品缩略图的放法不同（eden\*、夏空用 `cgthumb\`，前奏诗用 `memories\cg\thumb\`，
/// ef - the first tale 用 `thumb\`，the latter tale 用根目录 `th_` 前缀），这里统一按
/// “缩略图去掉前缀后在 bg 里有同名原图”来认，没有原图的（章节图、回想缩略图）不算 CG。
/// 同一主干、只差 `[a-z]NN` 后缀的原图归为一组差分，已有自己缩略图的不重复归组。
pub fn discover_dynamic_cgs(sys_names: &[String], bg_names: &[String]) -> Vec<DynamicCg> {
    use std::collections::{BTreeMap, HashSet};
    let bg: HashSet<String> = bg_names.iter().map(|n| n.to_ascii_lowercase()).collect();
    let mut thumbs: BTreeMap<String, String> = BTreeMap::new();
    for sys_name in sys_names {
        if let Some(target) = thumb_target(sys_name).filter(|t| bg.contains(t)) {
            thumbs.entry(target).or_insert_with(|| sys_name.to_ascii_lowercase());
        }
    }
    // 同一主干下的差分：有同字母缩略图的归它，否则归这一主干排第一的缩略图。
    let mut thumbs_by_base: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for name in thumbs.keys() {
        if let Some((base, _)) = variant_base(name) {
            thumbs_by_base.entry(base).or_default().push(name.as_str());
        }
    }
    let mut extra: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for name in &bg {
        let Some((base, Some(letter))) = variant_base(name) else { continue };
        if thumbs.contains_key(name) {
            continue;
        }
        let Some(candidates) = thumbs_by_base.get(base) else { continue };
        let owner = candidates
            .iter()
            .copied()
            .find(|thumb| variant_base(thumb).is_some_and(|(_, l)| l == Some(letter)))
            .unwrap_or(candidates[0]);
        extra.entry(owner).or_default().push(name.as_str());
    }
    thumbs
        .iter()
        .map(|(name, thumb)| {
            let mut others = extra.remove(name.as_str()).unwrap_or_default();
            others.sort_unstable();
            let mut variants = vec![name.clone()];
            variants.extend(others.into_iter().map(str::to_string));
            DynamicCg { name: name.clone(), thumb: thumb.clone(), variants }
        })
        .collect()
}
pub struct CgGallery {
    pub mode: usize,
    pub page: usize,
    pub pages: usize,
    pub display: Vec<usize>,
    pub dynamic_entries: Option<Vec<DynamicCg>>,
    pub unlock_all: bool,
    pub hd: bool,
    /// 宿主自绘的非 HD 版面，格子下移给标题让位；有底图时按原作美术坐标。
    pub host_layout: bool,
    /// 子目录界面族 `memories/cg/` 版面。
    pub subdir: bool,
    pub viewer: Option<CgViewer>,
    pub fade: u8,
    closing: bool,
    pub dead: bool,
}
impl CgGallery {
    pub fn open(seen: &Rc<RefCell<CgSeen>>) -> Self {
        {
            let mut s = seen.borrow_mut();
            s.apply_pairs();
        }
        persist_cgseen(&seen.borrow());
        let mut g = CgGallery {
            mode: 0,
            page: 0,
            pages: 0,
            display: Vec::new(),
            dynamic_entries: None,
            unlock_all: false,
            hd: false,
            host_layout: false,
            subdir: false,
            viewer: None,
            fade: 0,
            closing: false,
            dead: false,
        };
        g.rebuild();
        g
    }
    pub fn open_dynamic(entries: Vec<DynamicCg>, unlock_all: bool, hd: bool) -> Self {
        let mut g = CgGallery {
            mode: 0,
            page: 0,
            pages: 0,
            display: Vec::new(),
            dynamic_entries: Some(entries),
            unlock_all,
            hd,
            host_layout: false,
            subdir: false,
            viewer: None,
            fade: 0,
            closing: false,
            dead: false,
        };
        g.rebuild();
        g
    }
    pub fn per_page(&self) -> usize {
        if self.subdir { subdir::PER_PAGE } else if self.hd { 15 } else { 25 }
    }
    /// 子目录版面换成 21 格一页，并按新页数重排。
    pub fn use_subdir(&mut self) {
        self.subdir = true;
        self.rebuild();
    }
    pub fn cell_xy(&self, cell: usize) -> (f32, f32) {
        if self.hd {
            (GRID_XS_HD[cell % 5], GRID_YS_HD[cell / 5])
        } else if self.host_layout {
            (GRID_XS[cell % 5], GRID_YS_HOST[cell / 5])
        } else {
            (GRID_XS[cell % 5], GRID_YS[cell / 5])
        }
    }
    pub fn rebuild(&mut self) {
        if let Some(entries) = &self.dynamic_entries {
            self.display = (0..entries.len()).collect();
        } else {
            let list = cg_list(self.mode);
            self.display = list
                .iter()
                .enumerate()
                .filter(|(_, n)| n.starts_with('*'))
                .map(|(i, _)| i)
                .collect();
        }
        self.pages = self.display.len().div_ceil(self.per_page()).max(1);
        self.page = self.page.min(self.pages.saturating_sub(1));
    }
    pub fn cell_entry(&self, cell: usize) -> Option<&str> {
        let abs = cell + self.per_page() * self.page;
        let &idx = self.display.get(abs)?;
        if let Some(entries) = &self.dynamic_entries {
            entries.get(idx).map(|cg| cg.name.as_str())
        } else {
            cg_list(self.mode).get(idx).copied()
        }
    }
    fn cell_dynamic(&self, cell: usize) -> Option<&DynamicCg> {
        let abs = cell + self.per_page() * self.page;
        let &idx = self.display.get(abs)?;
        self.dynamic_entries.as_ref()?.get(idx)
    }
    /// 格子里要画的缩略图资源名。
    pub fn cell_thumb(&self, cell: usize) -> Option<String> {
        match self.cell_dynamic(cell) {
            Some(cg) => Some(cg.thumb.clone()),
            None => self.cell_entry(cell).map(|entry| format!("cgthumb\\{}", Self::display_name(entry))),
        }
    }
    /// 这一格是否已解锁：全解锁，或原图 / 任一差分看过。
    pub fn cell_unlocked(&self, cell: usize, seen: &CgSeen) -> bool {
        if self.unlock_all {
            return self.cell_entry(cell).is_some();
        }
        match self.cell_dynamic(cell) {
            Some(cg) => cg.variants.iter().any(|name| seen.contains(name)),
            None => self.cell_entry(cell).is_some_and(|entry| seen.contains(Self::display_name(entry))),
        }
    }
    pub fn display_name(entry: &str) -> &str {
        entry.strip_prefix('*').unwrap_or(entry)
    }
    pub fn viewer_names(&self, cell: usize, seen: &CgSeen) -> Vec<String> {
        let Some(entry) = self.cell_entry(cell) else {
            return Vec::new();
        };
        if let Some(cg) = self.cell_dynamic(cell) {
            // 只给看过的差分；全解锁时全部可看。
            return cg
                .variants
                .iter()
                .filter(|name| self.unlock_all || seen.contains(name))
                .cloned()
                .collect();
        }
        let list = cg_list(self.mode);
        let start = self.per_page() * self.page + cell;
        let Some(&idx) = self.display.get(start) else {
            return Vec::new();
        };
        let mut names = vec![Self::display_name(entry).to_string()];
        let mut i = idx + 1;
        while let Some(name) = list.get(i) {
            if name.starts_with('*') {
                break;
            }
            names.push((*name).to_string());
            i += 1;
        }
        names
    }
    pub fn command(&mut self, cmd: u8) {
        match cmd {
            2 => {
                self.page = if self.page == 0 {
                    self.pages.saturating_sub(1)
                } else {
                    self.page - 1
                };
            }
            3 => {
                self.page = (self.page + 1) % self.pages.max(1);
            }
            4 => self.close(),
            _ => {}
        }
    }
    pub fn close(&mut self) {
        self.closing = true;
    }
    pub fn tick(&mut self) {
        if self.closing {
            self.fade = self.fade.saturating_sub(10);
            if self.fade == 0 {
                self.dead = true;
            }
        } else {
            self.fade = (self.fade as u16 + 10).min(255) as u8;
        }
    }
    pub fn alpha(&self) -> f32 {
        self.fade as f32 / 255.0
    }
}
pub struct CgViewer {
    pub names: Vec<String>,
    pub idx: usize,
    pub fade: u16,
    pub closing: bool,
    pub win_x: i32,
    pub win_y: i32,
}
impl CgViewer {
    pub fn new(names: Vec<String>) -> Self {
        CgViewer {
            names,
            idx: 0,
            fade: 0,
            closing: false,
            win_x: 0,
            win_y: 0,
        }
    }
    pub fn current(&self) -> Option<&str> {
        self.names.get(self.idx).map(|s| s.as_str())
    }
    pub fn advance(&mut self) -> bool {
        if self.fade < 50 {
            self.fade = 50;
            return true;
        }
        if self.idx + 1 < self.names.len() {
            self.idx += 1;
            self.fade = 0;
            self.win_x = 0;
            self.win_y = 0;
            true
        } else {
            self.closing = true;
            false
        }
    }
    pub fn scroll(&mut self, dx: i32, dy: i32) {
        self.win_x += dx;
        self.win_y += dy;
    }
    pub fn tick(&mut self) -> bool {
        if self.closing {
            return self.fade > 0
                && {
                    self.fade = self.fade.saturating_sub(2);
                    self.fade == 0
                };
        }
        if self.fade < 50 {
            self.fade += 1;
        }
        false
    }
    pub fn alpha(&self) -> f32 {
        if self.closing { self.fade as f32 / 50.0 } else { self.fade as f32 / 50.0 }
    }
}


#[cfg(test)]
mod dynamic_cg_tests {
    use super::*;
    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn host_layout_keeps_grid_clear_of_title_and_buttons() {
        let mut g = CgGallery::open_dynamic(Vec::new(), false, false);
        // 原作美术坐标不变。
        assert_eq!(g.cell_xy(0), (GRID_XS[0], GRID_YS[0]));
        g.host_layout = true;
        // 标题占 y 24..76，翻页按钮从 y 570 起。
        assert!(g.cell_xy(0).1 >= 80.0);
        assert!(g.cell_xy(24).1 + CELL_H <= BTN_BACK[1]);
        assert_eq!(g.cell_xy(6).0, GRID_XS[1]);
        // HD 版面不受影响。
        g.hd = true;
        assert_eq!(g.cell_xy(0), (GRID_XS_HD[0], GRID_YS_HD[0]));
    }
    #[test]
    fn discovers_thumbnails_under_known_layouts_and_requires_the_original() {
        let sys = names(&[
            "cgthumb\\ev001.png",
            "memories\\cg\\thumb\\ev002a01.png",
            "THUMB\\EV003.png",
            "th_ev004a01.png",
            "th_602_02.png",
            "memories\\recall\\thumb\\T01.png",
            "thumbBase.png",
            "th_ev005.ani",
        ]);
        let bg = names(&["ev001.png", "ev002a01.png", "ev003.png", "ev004a01.png", "ev005.png"]);
        let found = discover_dynamic_cgs(&sys, &bg);
        let got: Vec<(&str, &str)> = found.iter().map(|cg| (cg.name.as_str(), cg.thumb.as_str())).collect();
        assert_eq!(
            got,
            vec![
                ("ev001.png", "cgthumb\\ev001.png"),
                ("ev002a01.png", "memories\\cg\\thumb\\ev002a01.png"),
                ("ev003.png", "thumb\\ev003.png"),
                ("ev004a01.png", "th_ev004a01.png"),
            ]
        );
    }
    #[test]
    fn groups_variants_without_stealing_ones_that_have_their_own_thumbnail() {
        let sys = names(&["thumb\\ev010a01.png", "thumb\\ev010b01.png", "thumb\\ev011.png"]);
        let bg = names(&[
            "ev010a03.png", "ev010a01.png", "ev010a02.png", "ev010b01.png", "ev010b02.png",
            "ev010a01_mugai.png", "ev011.png", "ev011a01.png", "ev0100a01.png",
        ]);
        let found = discover_dynamic_cgs(&sys, &bg);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].variants, names(&["ev010a01.png", "ev010a02.png", "ev010a03.png"]));
        assert_eq!(found[1].variants, names(&["ev010b01.png", "ev010b02.png"]));
        assert_eq!(found[2].variants, names(&["ev011.png", "ev011a01.png"]));
    }
    #[test]
    fn dynamic_gallery_unlocks_by_any_seen_variant_and_only_shows_seen_ones() {
        let cg = DynamicCg {
            name: "ev020a01.png".into(),
            thumb: "th_ev020a01.png".into(),
            variants: names(&["ev020a01.png", "ev020a02.png", "ev020a03.png"]),
        };
        let mut seen = CgSeen::default();
        let gallery = CgGallery::open_dynamic(vec![cg.clone()], false, false);
        assert!(!gallery.cell_unlocked(0, &seen));
        seen.insert("EV020A02.png");
        assert!(gallery.cell_unlocked(0, &seen));
        assert_eq!(gallery.viewer_names(0, &seen), names(&["ev020a02.png"]));
        assert_eq!(gallery.cell_thumb(0).as_deref(), Some("th_ev020a01.png"));
        let all = CgGallery::open_dynamic(vec![cg], true, false);
        assert_eq!(all.viewer_names(0, &CgSeen::default()).len(), 3);
        assert!(!all.cell_unlocked(1, &seen));
    }
    #[test]
    fn thumbnails_keep_their_aspect_ratio() {
        let (w, h) = fit_thumb(107, 80);
        assert!((h - THUMB_H).abs() < 0.01 && (w - 107.0).abs() < 0.01);
        assert_eq!(fit_thumb(128, 80), (THUMB_W, THUMB_H));
    }
}
