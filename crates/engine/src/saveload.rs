use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;
use crate::layout::UiFamily;
use crate::storage::StorageBackend;
pub const SLOT_RECTS: [[f32; 4]; 10] = [
    [144.0, 48.0, 488.0, 147.0],
    [144.0, 154.0, 488.0, 252.0],
    [144.0, 260.0, 488.0, 358.0],
    [144.0, 366.0, 488.0, 464.0],
    [144.0, 472.0, 488.0, 570.0],
    [538.0, 48.0, 882.0, 147.0],
    [538.0, 154.0, 882.0, 252.0],
    [538.0, 260.0, 882.0, 358.0],
    [538.0, 366.0, 882.0, 464.0],
    [538.0, 472.0, 882.0, 570.0],
];
pub const SLOT_RECTS_HD: [[f32; 4]; 10] = [
    [65.0, 81.0, 409.0, 176.0],
    [65.0, 189.0, 409.0, 284.0],
    [65.0, 297.0, 409.0, 392.0],
    [65.0, 405.0, 409.0, 500.0],
    [65.0, 513.0, 409.0, 608.0],
    [457.0, 81.0, 801.0, 176.0],
    [457.0, 189.0, 801.0, 284.0],
    [457.0, 297.0, 801.0, 392.0],
    [457.0, 405.0, 801.0, 500.0],
    [457.0, 513.0, 801.0, 608.0],
];
pub const DELETE_BTN_RECT: [f32; 4] = [20.0, 584.0, 140.0, 626.0];
pub const DELETE_BTN_RECT_HD: [f32; 4] = [290.0, 638.0, 420.0, 682.0];
pub const SLOT_RECTS_CLASSIC: [[f32; 4]; 10] = [
    [32.0, 29.0, 376.0, 126.0],
    [32.0, 135.0, 376.0, 232.0],
    [32.0, 241.0, 376.0, 338.0],
    [32.0, 347.0, 376.0, 444.0],
    [32.0, 453.0, 376.0, 550.0],
    [426.0, 29.0, 770.0, 126.0],
    [426.0, 135.0, 770.0, 232.0],
    [426.0, 241.0, 770.0, 338.0],
    [426.0, 347.0, 770.0, 444.0],
    [426.0, 453.0, 770.0, 550.0],
];

/// 整页底图 `saveloadBase.png` 式界面（HD、800x600）的几何。
pub struct SheetGeometry {
    /// 上一页、下一页、返回的热区。
    pub controls: [[f32; 4]; 3],
    /// 标题图、页码图、按钮条的 [x, y, w, h]。
    pub title: [f32; 4],
    pub page: [f32; 4],
    pub buttons: [f32; 4],
}

pub fn sheet_geometry(family: UiFamily) -> SheetGeometry {
    match family {
        UiFamily::Classic => SheetGeometry {
            controls: [
                [428.0, 556.0, 546.0, 595.0],
                [546.0, 556.0, 666.0, 595.0],
                [666.0, 556.0, 768.0, 595.0],
            ],
            title: [32.0, 553.0, 216.0, 42.0],
            page: [250.0, 565.0, 60.0, 20.0],
            buttons: [428.0, 562.0, 340.0, 27.0],
        },
        _ => SheetGeometry {
            controls: [
                [440.0, 628.0, 562.0, 692.0],
                [562.0, 628.0, 682.0, 692.0],
                [682.0, 628.0, 810.0, 692.0],
            ],
            title: [65.0, 20.0, 352.0, 48.0],
            page: [65.0, 636.0, 208.0, 48.0],
            buttons: [444.0, 636.0, 356.0, 48.0],
        },
    }
}

pub const DELETE_BTN_RECT_CLASSIC: [f32; 4] = [350.0, 558.0, 422.0, 594.0];

/// 子目录界面族（`saveload/loadScreen.png` 等，1280x720）：每页 8 格，第 1–19 页是普通存档，
/// 第 20 页（页码条上的放大镜，页码图为「PAGE Q」）是快速存档；读档页底部另有 5 格最近的菜单快存。
/// 坐标按素材量出：`thumbAreaBase.png` 叠在 y=119，`*ItemOver.png`、`loadAthumbBase.png` 为整屏定位。
pub mod subdir {
    pub const PER_PAGE: usize = 8;
    pub const USER_PAGES: usize = 19;
    pub const QUICK_PAGE: usize = 19;
    /// 普通存档从 10 号起编（0–9 留给 F5 快存等系统槽，与其它布局一致）。
    pub const USER_BASE: usize = 10;
    pub const MAX_ABS: usize = USER_BASE + USER_PAGES * PER_PAGE;
    // 以下坐标取自原程序数据段的布局表（1280x720）。
    pub const THUMB_AREA_Y: f32 = 120.0;
    pub const SLOT_X: [f32; 4] = [44.0, 344.0, 648.0, 948.0];
    pub const SLOT_Y: [f32; 2] = [120.0, 228.0];
    pub const SLOT_W: f32 = 292.0;
    pub const SLOT_H: f32 = 90.0;
    /// 缩略图左上角相对格子的偏移与大小（高亮框 `*ItemOver` 内缩 4/3 像素）。
    pub const THUMB_OFF: [f32; 2] = [7.0, 8.0];
    pub const THUMB_W: f32 = 134.0;
    pub const THUMB_H: f32 = 76.0;
    /// 文字左上角相对格子的偏移。
    pub const TEXT_OFF: [f32; 2] = [152.0, 12.0];
    pub const AUTO_X: [f32; 5] = [44.0, 288.0, 528.0, 772.0, 1016.0];
    pub const AUTO_Y: f32 = 576.0;
    pub const AUTO_W: f32 = 224.0;
    pub const AUTO_H: f32 = 72.0;
    pub const AUTO_THUMB_OFF: [f32; 2] = [7.0, 7.0];
    pub const AUTO_THUMB_W: f32 = 100.0;
    pub const AUTO_THUMB_H: f32 = 57.0;
    pub const AUTO_TEXT_OFF: [f32; 2] = [116.0, 12.0];
    /// 页码 1–10、11–19 与放大镜（快速存档页）的中心 x，行的 y 范围。
    pub fn page_rect(page: usize) -> [f32; 4] {
        let (cx, y0, y1) = if page < 10 {
            (887.0 + 38.5 * page as f32, 400.0, 440.0)
        } else {
            (879.5 + 38.8 * (page - 10) as f32, 449.0, 494.0)
        };
        [cx - 19.0, y0, cx + 19.0, y1]
    }
    pub const PREV: [f32; 4] = [296.0, 664.0, 544.0, 704.0];
    pub const RETURN: [f32; 4] = [584.0, 664.0, 696.0, 712.0];
    pub const NEXT: [f32; 4] = [744.0, 664.0, 928.0, 704.0];
    /// 读档页左上标签（`loadUser.png`/`loadQuick.png`）与自动存档标签（`loadAutoOver.png`）。
    pub const LABEL_POS: [f32; 2] = [32.0, 32.0];
    pub const LABEL_HIT: [f32; 4] = [32.0, 32.0, 640.0, 112.0];
    pub const AUTO_LABEL_POS: [f32; 2] = [32.0, 497.0];
    pub const PAGE_IMAGE_POS: [f32; 2] = [704.0, 352.0];
    pub fn slot_rect(i: usize) -> [f32; 4] {
        let x = SLOT_X[i % 4];
        let y = SLOT_Y[i / 4];
        [x, y, x + SLOT_W, y + SLOT_H]
    }
    pub fn auto_rect(i: usize) -> [f32; 4] {
        [AUTO_X[i], AUTO_Y, AUTO_X[i] + AUTO_W, AUTO_Y + AUTO_H]
    }
    /// 子目录布局的命令号：100+i 普通格，120+i 底部自动档格，40+n 页码，60 标签，2/3/4 翻页与返回，
    /// 确认框 200 是、201 否。
    pub fn hit(load: bool, confirm: bool, x: f32, y: f32) -> u8 {
        let inside = |r: [f32; 4]| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        if confirm {
            return if inside(super::dlg::YES) { 200 } else if inside(super::dlg::NO) { 201 } else { 0 };
        }
        if let Some(i) = (0..PER_PAGE).find(|&i| inside(slot_rect(i))) {
            return 100 + i as u8;
        }
        if load {
            if let Some(i) = (0..5).find(|&i| inside(auto_rect(i))) {
                return 120 + i as u8;
            }
            if inside(LABEL_HIT) {
                return 60;
            }
        }
        let pages = if load { USER_PAGES + 1 } else { USER_PAGES };
        if let Some(p) = (0..pages).find(|&p| inside(page_rect(p))) {
            return 40 + p as u8;
        }
        if inside(PREV) { 2 } else if inside(RETURN) { 4 } else if inside(NEXT) { 3 } else { 0 }
    }
    pub fn abs(page: usize, i: usize) -> usize {
        if page == QUICK_PAGE { i } else { USER_BASE + page * PER_PAGE + i }
    }
}

/// 子目录界面族的确认框 `dlg/dyn*.png`（258x120）与是/否按钮（59x59）。
pub mod dlg {
    /// 对话框居中；是/否按钮在框内 (40,52)/(164,52)，取自原程序数据段。
    pub const BOX: [f32; 4] = [511.0, 300.0, 769.0, 420.0];
    pub const YES: [f32; 4] = [551.0, 352.0, 610.0, 411.0];
    pub const NO: [f32; 4] = [675.0, 352.0, 734.0, 411.0];
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Save, Overwrite, Load, Title, Exit }
    impl Kind {
        pub fn image(self) -> &'static str {
            match self {
                Kind::Save => "dlg/dynSave.png",
                Kind::Overwrite => "dlg/dynOverwrite.png",
                Kind::Load => "dlg/dynLoad.png",
                Kind::Title => "dlg/dynTitle.png",
                Kind::Exit => "dlg/dynExit.png",
            }
        }
    }
    pub fn hit(x: f32, y: f32) -> Option<bool> {
        let inside = |r: [f32; 4]| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        if inside(YES) { Some(true) } else if inside(NO) { Some(false) } else { None }
    }
}

pub fn slot_rects(family: UiFamily) -> &'static [[f32; 4]; 10] {
    match family {
        UiFamily::Standard => &SLOT_RECTS,
        UiFamily::Hd => &SLOT_RECTS_HD,
        UiFamily::Classic => &SLOT_RECTS_CLASSIC,
    }
}
pub fn delete_btn_rect(family: UiFamily) -> [f32; 4] {
    match family {
        UiFamily::Standard => DELETE_BTN_RECT,
        UiFamily::Hd => DELETE_BTN_RECT_HD,
        UiFamily::Classic => DELETE_BTN_RECT_CLASSIC,
    }
}
const NAV_RIGHT: [i32; 10] = [5, 6, 7, 8, 9, 1, 2, 3, 4, 0];
const NAV_LEFT: [i32; 10] = [9, 5, 6, 7, 8, 0, 1, 2, 3, 4];
pub fn tab_x(mode: u8) -> f32 {
    if mode == 0 { 422.0 } else { 380.0 }
}
fn nav_hit(x: f32, y: f32) -> u8 {
    if x >= DELETE_BTN_RECT[0] && x < DELETE_BTN_RECT[2] && y >= DELETE_BTN_RECT[1] && y < DELETE_BTN_RECT[3] {
        return 5;
    }
    if y >= 580.0 && y < 612.0 && x >= 532.0 {
        if x < 662.0 { 2 } else if x < 800.0 { 3 } else if x < 894.0 { 4 } else { 0 }
    } else if (112.0..342.0).contains(&x) && (555.0..600.0).contains(&y) {
        2
    } else {
        0
    }
}
pub fn hit_cmd(x: f32, y: f32) -> u8 {
    hit_cmd_for(UiFamily::Standard, x, y)
}
pub fn hit_cmd_for(family: UiFamily, x: f32, y: f32) -> u8 {
    if family != UiFamily::Standard {
        let inside = |r: &[f32; 4]| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        if let Some(i) = slot_rects(family).iter().position(inside) {
            return 100 + i as u8;
        }
        if inside(&delete_btn_rect(family)) {
            return 5;
        }
        return sheet_geometry(family)
            .controls
            .iter()
            .position(inside)
            .map_or(0, |i| 2 + i as u8);
    }
    let col = if (143.0..487.0).contains(&x) {
        0
    } else if (537.0..881.0).contains(&x) {
        5
    } else {
        return nav_hit(x, y);
    };
    const ROWS: [f32; 5] = [27.0, 133.0, 239.0, 345.0, 451.0];
    for (r, &ry) in ROWS.iter().enumerate() {
        if (ry..ry + 99.0).contains(&y) {
            return 100 + (col + r) as u8;
        }
    }
    nav_hit(x, y)
}
pub fn slot_file(abs: usize, ext: &str) -> PathBuf {
    crate::engine::Engine::save_dir().join(format!("eden{abs:04}.{ext}"))
}
pub struct SaveSlot {
    pub exists: bool,
    pub timestamp: String,
    pub comment: String,
    pub mtime: Option<SystemTime>,
    pub thumb: PathBuf,
}
fn probe(abs: usize, storage: Option<&dyn StorageBackend>) -> SaveSlot {
    probe_path(slot_file(abs, "sav"), storage, &format!("eden{abs:04}"))
}
fn probe_path(sav: PathBuf, storage: Option<&dyn StorageBackend>, stem: &str) -> SaveSlot {
    let thumb = sav.with_extension("png");
    let mut s = SaveSlot {
        exists: false,
        timestamp: String::new(),
        comment: String::new(),
        mtime: None,
        thumb,
    };
    if let Some(storage) = storage {
        let sav_key = format!("saves/{stem}.sav");
        let thumb_key = format!("saves/{stem}.png");
        let Ok(Some(bytes)) = storage.read(&sav_key) else {
            return s;
        };
        if !matches!(storage.read(& thumb_key), Ok(Some(_))) {
            return s;
        }
        let Ok(file) = eden_formats::read_save_file(&bytes) else {
            return s;
        };
        s.exists = true;
        s.comment = file.header.comment;
        s.thumb = PathBuf::from(format!("~save/{stem}.png"));
        return s;
    }
    if !sav.is_file() || !s.thumb.is_file() {
        return s;
    }
    let Ok(meta) = std::fs::metadata(&sav) else {
        return s;
    };
    let Ok(bytes) = std::fs::read(&sav) else {
        return s;
    };
    let Ok(file) = eden_formats::read_save_file(&bytes) else {
        return s;
    };
    s.exists = true;
    s.comment = file.header.comment;
    if let Ok(m) = meta.modified() {
        s.mtime = Some(m);
        s.timestamp = crate::platform::timestamp_string(m);
    }
    s
}
pub struct SaveLoadMenu {
    pub mode: u8,
    pub from_game: bool,
    pub page: usize,
    pub slots: Vec<SaveSlot>,
    storage: Option<Rc<dyn StorageBackend>>,
    pub oldest: i32,
    pub newest: i32,
    pub selection: i32,
    pressed_cmd: u8,
    double_cmd: u8,
    state: u8,
    fade: u8,
    pub pending: Option<usize>,
    pub pending_delete: Option<usize>,
    pub family: UiFamily,
    /// 子目录界面族（`saveload/` 下的整屏素材）。
    pub subdir: bool,
    /// 子目录读档页底部：独立的自动存档。
    pub autos: Vec<(String, SaveSlot)>,
    quick: Vec<String>,
    quick_offset: usize,
    /// 自动档或菜单快存的文件名主干，不能按当前格号反推。

    pub pending_file: Option<String>,
    /// 子目录界面的确认框：(种类, 命令号)。
    pub confirm: Option<(dlg::Kind, u8)>,
    save_comment_request: Option<usize>,
    awaiting_save_comment: bool,
    pub pending_comment: Option<String>,
    pub dead: bool,
}
impl SaveLoadMenu {
    pub fn open(mode: u8, remembered_page: i32, from_game: bool) -> Self {
        Self::open_inner(mode, remembered_page, from_game, None)
    }
    pub fn open_with_storage(
        mode: u8,
        remembered_page: i32,
        from_game: bool,
        storage: Rc<dyn StorageBackend>,
    ) -> Self {
        Self::open_inner(mode, remembered_page, from_game, Some(storage))
    }
    fn open_inner(
        mode: u8,
        remembered_page: i32,
        from_game: bool,
        storage: Option<Rc<dyn StorageBackend>>,
    ) -> Self {
        let mut oldest = -1i32;
        let mut newest = -1i32;
        let (mut t_old, mut t_new) = (None, None);
        for abs in 0..100usize {
            let s = probe(abs, storage.as_deref());
            if !s.exists {
                continue;
            }
            let mt = s.mtime;
            if storage.is_some() && mt.is_none() {
                if oldest < 0 {
                    oldest = abs as i32;
                }
                newest = abs as i32;
                continue;
            }
            if t_old.map_or(true, |t| mt.map_or(false, |m| m < t)) && mt.is_some() {
                t_old = mt;
                oldest = abs as i32;
            }
            if t_new.map_or(true, |t| mt.map_or(false, |m| m >= t)) && mt.is_some() {
                t_new = mt;
                newest = abs as i32;
            }
        }
        let page = if mode == 0 {
            remembered_page.clamp(1, 9) as usize
        } else {
            (newest.max(0) as usize / 10).min(9)
        };
        let mut m = SaveLoadMenu {
            mode,
            from_game,
            page,
            slots: Vec::new(),
            storage,
            oldest,
            newest,
            selection: -1,
            pressed_cmd: 0,
            double_cmd: 0,
            state: 0,
            fade: 0,
            pending: None,
            pending_delete: None,
            family: UiFamily::Standard,
            subdir: false,
            autos: Vec::new(),
            quick: Vec::new(),
            quick_offset: 0,
            pending_file: None,
            confirm: None,
            save_comment_request: None,
            awaiting_save_comment: false,
            pending_comment: None,
            dead: false,
        };
        m.rebuild();
        m
    }
    fn quick_page(&self) -> bool {
        self.mode != 0 && self.page == if self.subdir { subdir::QUICK_PAGE } else { 0 }
    }

    fn quick_name(&self, i: usize) -> Option<&str> {
        if !self.quick_page() { return None; }
        self.quick.get(self.quick_offset + i).map(String::as_str)
    }

    fn load_target(&mut self, i: usize) {
        if let Some(stem) = self.quick_name(i) {
            self.pending_file = Some(stem.to_owned());
        } else {
            self.pending = Some(self.abs_of(i));
        }
        self.state = 2;
    }

    pub fn can_turn(&self, dir: i32) -> bool {
        let (min, max) = self.page_bounds();
        let extra = self.quick_page() && if (dir > 0) == self.subdir {
            self.quick_offset + self.per_page() < self.quick.len()
        } else { self.quick_offset != 0 };
        extra || if dir > 0 { self.page < max } else { self.page > min }
    }

    pub fn rebuild(&mut self) {
        if self.quick_page() {
            let dir = crate::engine::Engine::save_dir();
            let probe_name = |stem: &str| probe_path(dir.join(format!("{stem}.sav")), self.storage.as_deref(), stem);
            if self.quick.is_empty() {
                let mut files = (1..=100).map(|n| format!("edenPM{n:04}"))
                    .chain((0..10).map(|n| format!("eden{n:04}")))
                    .filter_map(|name| {
                        let slot = probe_name(&name);
                        slot.exists.then_some((slot.mtime, name))
                    }).collect::<Vec<_>>();
                files.sort_by(|a,b| b.0.cmp(&a.0));
                self.quick = files.into_iter().map(|(_,name)| name).collect();
                // 经典布局没有独立的自动档栏，追加到所有快存之后，不能挤掉旧档。
                if !self.subdir {
                    let autos = self.recent_auto_saves(AUTO_SLOTS);
                    self.quick.extend(autos.into_iter().map(|(stem, _)| stem));
                }
            }
            self.slots = (0..self.per_page()).map(|i| {
                if let Some(stem) = self.quick_name(i) {
                    let mut slot = probe_name(stem);
                    if stem.starts_with("edenAuto") {
                        slot.comment = format!("[Auto] {}", slot.comment);
                    }
                    return slot;
                }
                SaveSlot { exists:false, timestamp:String::new(), comment:String::new(), mtime:None, thumb:PathBuf::new() }
            }).collect();
            return;
        }
        self.quick_offset = 0;
        if self.subdir {
            self.slots = (0..subdir::PER_PAGE)
                .map(|i| probe(subdir::abs(self.page, i), self.storage.as_deref()))
                .collect();
            return;
        }
        self.slots = (0..10)
            .map(|i| probe(self.page * 10 + i, self.storage.as_deref()))
            .collect();
    }
    /// 切到子目录界面族：每页 8 格，底部另列自动档。
    pub fn use_subdir(&mut self) {
        self.subdir = true;
        self.quick.clear();
        self.quick_offset = 0;
        let newest_abs = (0..subdir::MAX_ABS)
            .filter_map(|abs| {
                let s = probe(abs, self.storage.as_deref());
                s.exists.then_some((s.mtime, abs))
            })
            .max_by_key(|(t, _)| *t)
            .map(|(_, abs)| abs);
        self.page = match (self.mode, newest_abs) {
            (0, _) => self.page.saturating_sub(1).min(subdir::USER_PAGES - 1),
            (_, Some(abs)) if abs < subdir::USER_BASE => subdir::QUICK_PAGE,
            (_, Some(abs)) => (abs - subdir::USER_BASE) / subdir::PER_PAGE,
            (_, None) => 0,
        };
        self.newest = newest_abs.map_or(-1, |a| a as i32);
        self.oldest = -1;
        self.selection = -1;
        if self.mode != 0 {
            self.autos = self.recent_auto_saves(AUTO_SLOTS);
        }
        self.rebuild();
    }
    /// 自动存档，按修改时间从新到旧。
    fn recent_auto_saves(&self, limit: usize) -> Vec<(String, SaveSlot)> {
        let mut found: Vec<(Option<SystemTime>, String, SaveSlot)> = (1..=AUTO_SLOTS)
            .filter_map(|n| {
                let stem = auto_stem(n);
                let path = crate::engine::Engine::save_dir().join(format!("{stem}.sav"));
                let slot = probe_path(path, self.storage.as_deref(), &stem);
                slot.exists.then(|| (slot.mtime, stem, slot))
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0));
        found.into_iter().take(limit).map(|(_, stem, slot)| (stem, slot)).collect()
    }
    fn page_bounds(&self) -> (usize, usize) {
        if self.subdir {
            (0, if self.mode == 0 { subdir::USER_PAGES - 1 } else { subdir::QUICK_PAGE })
        } else {
            (if self.mode == 0 { 1 } else { 0 }, 9)
        }
    }
    pub fn last_page(&self) -> usize {
        self.page_bounds().1
    }
    pub fn first_page(&self) -> usize {
        self.page_bounds().0
    }
    /// 当前页第 i 格对应的存档编号。
    pub fn abs_of(&self, i: usize) -> usize {
        if self.subdir { subdir::abs(self.page, i) } else { self.page * 10 + i }
    }
    pub fn turn_page(&mut self, dir: i32) {
        let (min, max) = self.page_bounds();
        if self.quick_page() {
            let outward = (dir > 0) == self.subdir;
            if outward && self.quick_offset + self.per_page() < self.quick.len() {
                self.quick_offset += self.per_page();
            } else if !outward && self.quick_offset > 0 {
                self.quick_offset -= self.per_page();
            } else if outward {
                return;
            } else {
                self.jump_page((self.page as i32 + dir) as usize);
                return;
            }
            self.selection = -1;
            self.rebuild();
            return;
        }
        let target = self.page as i32 + dir;
        if target >= min as i32 && target <= max as i32 {
            self.page = target as usize;
            self.selection = -1;
            self.rebuild();
        }
    }
    pub fn jump_page(&mut self, page: usize) {
        if self.page != page {
            self.page = page;
            self.selection = -1;
            self.rebuild();
        }
    }
    pub fn key_left(&mut self) {
        if self.subdir {
            let sel = self.selection.max(0);
            self.selection = if self.selection < 0 { 0 } else { (sel + 7) % 8 };
            return;
        }
        if self.selection < 0 {
            self.selection = 9;
        } else {
            self.selection = NAV_LEFT[self.selection as usize];
        }
    }
    pub fn key_right(&mut self) {
        if self.subdir {
            let sel = self.selection.max(0);
            self.selection = if self.selection < 0 { 0 } else { (sel + 1) % 8 };
            return;
        }
        if self.selection < 0 {
            self.selection = 0;
        } else {
            self.selection = NAV_RIGHT[self.selection as usize];
        }
    }
    pub fn key_up(&mut self) {
        if self.subdir {
            let sel = self.selection.max(0);
            self.selection = if self.selection < 0 { 0 } else { (sel + 4) % 8 };
            return;
        }
        if self.selection < 0 {
            self.selection = 9;
        } else if self.selection >= 5 {
            self.selection = if self.selection == 5 { 9 } else { self.selection - 1 };
        } else {
            self.selection = if self.selection == 0 { 4 } else { self.selection - 1 };
        }
    }
    pub fn key_down(&mut self) {
        if self.subdir {
            let sel = self.selection.max(0);
            self.selection = if self.selection < 0 { 0 } else { (sel + 4) % 8 };
            return;
        }
        if self.selection < 0 {
            self.selection = 0;
        } else if self.selection >= 5 {
            self.selection = if self.selection == 9 { 5 } else { self.selection + 1 };
        } else {
            self.selection = if self.selection == 4 { 0 } else { self.selection + 1 };
        }
    }
    pub fn per_page(&self) -> usize {
        if self.subdir { subdir::PER_PAGE } else { 10 }
    }
    pub fn pointer_press(&mut self, cmd: u8, click_count: u8) {
        self.pressed_cmd = cmd;
        if click_count >= 2 {
            self.double_cmd = cmd;
        }
    }
    pub fn pointer_release(&mut self, cmd: u8) {
        let pressed = std::mem::take(&mut self.pressed_cmd);
        if pressed != 0 && pressed == cmd {
            self.command(cmd);
        }
    }
    fn command(&mut self, cmd: u8) {
        if self.subdir {
            self.subdir_command(cmd);
            return;
        }
        match cmd {
            2 => self.turn_page(-1),
            3 => self.turn_page(1),
            4 => self.state = 2,
            5 => {
                if self.selection >= 0 {
                    let i = self.selection as usize;
                    if self.slots.get(i).is_some_and(|s| s.exists) {
                        // 菜单档不得误删同格的旧编号档。
                        if let Some(name) = self.quick_name(i) {
                            self.pending_delete = name.strip_prefix("eden").and_then(|s| s.parse().ok());
                        } else {
                            self.pending_delete = Some(self.page * 10 + i);
                        }
                    }
                }
            }
            c if (100..110).contains(&c) => {
                let i = (c - 100) as usize;
                let activate = self.selection == i as i32 && self.double_cmd == cmd;
                self.selection = i as i32;
                if activate && (self.mode == 0 || self.slots[i].exists) {
                    self.double_cmd = 0;
                    let abs = self.page * 10 + i;
                    if self.mode == 0 {
                        self.save_comment_request = Some(abs);
                        self.awaiting_save_comment = true;
                    } else {
                        self.load_target(i);
                    }
                }
            }
            _ => {}
        }
    }
    /// 子目录界面：点格子先弹原生确认框（保存/覆盖/读取），选“是”才执行。
    fn subdir_command(&mut self, cmd: u8) {
        if let Some((kind, target)) = self.confirm {
            match cmd {
                200 => {
                    self.confirm = None;
                    match (kind, target) {
                        (dlg::Kind::Load, t) if (120..125).contains(&t) => {
                            if let Some((stem, _)) = self.autos.get(usize::from(t - 120)) {
                                self.pending_file = Some(stem.clone());
                                self.state = 2;
                            }
                        }
                        (_, t) if (100..108).contains(&t) => {
                            self.load_target(usize::from(t - 100));
                        }
                        _ => {}
                    }
                }
                201 => self.confirm = None,
                _ => {}
            }
            return;
        }
        match cmd {
            2 => self.turn_page(-1),
            3 => self.turn_page(1),
            4 => self.state = 2,
            60 => {
                let target = if self.page == subdir::QUICK_PAGE { 0 } else { subdir::QUICK_PAGE };
                self.jump_page(target);
            }
            c if (40..60).contains(&c) => {
                let page = usize::from(c - 40);
                if page <= self.last_page() {
                    self.jump_page(page);
                }
            }
            c if (100..108).contains(&c) => {
                let i = usize::from(c - 100);
                self.selection = i as i32;
                let exists = self.slots.get(i).is_some_and(|s| s.exists);
                if self.mode == 0 {
                    self.confirm = Some((if exists { dlg::Kind::Overwrite } else { dlg::Kind::Save }, c));
                } else if exists {
                    self.confirm = Some((dlg::Kind::Load, c));
                }
            }
            c if (120..125).contains(&c) => {
                if self.mode != 0 && self.autos.get(usize::from(c - 120)).is_some() {
                    self.confirm = Some((dlg::Kind::Load, c));
                }
            }
            _ => {}
        }
    }
    pub fn confirm(&mut self) {
        if self.subdir {
            if self.confirm.is_some() {
                self.subdir_command(200);
            } else if self.selection >= 0 {
                self.subdir_command(100 + self.selection as u8);
            }
            return;
        }
        if self.selection >= 0 {
            let c = 100 + self.selection as u8;
            self.double_cmd = c;
            self.command(c);
        }
    }
    pub fn tick(&mut self) {
        match self.state {
            0 => {
                self.fade = (self.fade as u16 + 4).min(255) as u8;
                if self.fade == 255 {
                    self.state = 1;
                }
            }
            2 => {
                self.fade = self.fade.saturating_sub(4);
                if self.fade == 0 {
                    self.dead = true;
                }
            }
            _ => {}
        }
    }
    pub fn close(&mut self) {
        if self.confirm.take().is_some() {
            return;
        }
        if !self.awaiting_save_comment {
            self.state = 2;
        }
    }
    pub fn is_active(&self) -> bool {
        self.state == 1 && !self.awaiting_save_comment
    }
    pub fn take_delete_request(&mut self) -> Option<usize> {
        self.pending_delete.take()
    }
    pub fn refresh_summary(&mut self) {
        let mut oldest = -1i32;
        let mut newest = -1i32;
        let (mut t_old, mut t_new) = (None, None);
        for abs in 0..100usize {
            let s = probe(abs, self.storage.as_deref());
            if !s.exists {
                continue;
            }
            let mt = s.mtime;
            if self.storage.is_some() && mt.is_none() {
                if oldest < 0 { oldest = abs as i32; }
                newest = abs as i32;
                continue;
            }
            if t_old.map_or(true, |t| mt.map_or(false, |m| m < t)) && mt.is_some() {
                t_old = mt;
                oldest = abs as i32;
            }
            if t_new.map_or(true, |t| mt.map_or(false, |m| m >= t)) && mt.is_some() {
                t_new = mt;
                newest = abs as i32;
            }
        }
        self.quick.clear();
        self.quick_offset = 0;
        self.oldest = oldest;
        self.newest = newest;
        self.rebuild();
    }
    pub fn take_save_comment_request(&mut self) -> Option<usize> {
        self.save_comment_request.take()
    }
    pub fn resolve_save_comment(&mut self, abs: usize, comment: Option<String>) -> bool {
        if !self.awaiting_save_comment || self.mode != 0 {
            return false;
        }
        self.awaiting_save_comment = false;
        if let Some(comment) = comment {
            self.pending = Some(abs);
            self.pending_comment = Some(comment);
            self.state = 2;
        }
        true
    }
    pub fn alpha(&self) -> f32 {
        self.fade as f32 / 255.0
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn classic_sheet_hits_slots_and_buttons_inside_800x600() {
        for (i, r) in SLOT_RECTS_CLASSIC.iter().enumerate() {
            assert_eq!(hit_cmd_for(UiFamily::Classic, r[0] + 1.0, r[1] + 1.0), 100 + i as u8);
            assert!(r[2] <= 800.0 && r[3] <= 600.0);
        }
        let geometry = sheet_geometry(UiFamily::Classic);
        for (i, r) in geometry.controls.iter().enumerate() {
            assert!(r[2] <= 800.0 && r[3] <= 600.0);
            assert_eq!(hit_cmd_for(UiFamily::Classic, r[0] + 4.0, r[1] + 4.0), 2 + i as u8);
        }
        let delete = DELETE_BTN_RECT_CLASSIC;
        assert_eq!(hit_cmd_for(UiFamily::Classic, delete[0] + 1.0, delete[1] + 1.0), 5);
        assert!(delete[2] <= geometry.controls[0][0]);
    }

    #[test]
    fn hd_hit_regions_are_unchanged() {
        assert_eq!(hit_cmd_for(UiFamily::Hd, 70.0, 90.0), 100);
        assert_eq!(hit_cmd_for(UiFamily::Hd, 450.0, 650.0), 2);
        assert_eq!(hit_cmd_for(UiFamily::Hd, 700.0, 650.0), 4);
        assert_eq!(hit_cmd_for(UiFamily::Hd, 300.0, 650.0), 5);
    }
}

pub(crate) const AUTO_SLOTS: usize = subdir::AUTO_X.len();
pub(crate) fn auto_stem(slot: usize) -> String {
    format!("edenAuto{slot:04}")
}

#[derive(Default)]
pub(crate) struct AutoSlots(usize);
impl AutoSlots {
    pub fn next(&mut self, dir: &std::path::Path, storage: Option<&dyn StorageBackend>) -> String {
        if self.0 == 0 {
            // 重新启动后先补空位，满时替换最旧的自动档。
            self.0 = (1..=AUTO_SLOTS)
                .min_by_key(|&i| {
                    let name = format!("{}.sav", auto_stem(i));
                    if let Some(store) = storage {
                        return store
                            .read(&format!("saves/{name}"))
                            .ok()
                            .flatten()
                            .map(|_| SystemTime::UNIX_EPOCH);
                    }
                    dir.join(name).metadata().and_then(|m| m.modified()).ok()
                })
                .unwrap_or(1);
        }
        auto_stem(self.0)
    }
    pub fn accepted(&mut self) {
        self.0 = self.0 % AUTO_SLOTS + 1;
    }
}

#[test]
fn automatic_slots_never_alias_menu_or_manual_slots() {
    let mut slots = AutoSlots::default();
    let storage = crate::storage::MemoryStorage::default();
    let names: Vec<_> = (0..6)
        .map(|_| {
            let stem = slots.next(std::path::Path::new(""), Some(&storage));
            // 拒绝提交（例如队列已满）后重试仍是同一格。
            assert_eq!(stem,slots.next(std::path::Path::new(""), Some(&storage)));
            slots.accepted();
            stem
        })
        .collect();
    assert_eq!(names[0], names[5]);
    assert_eq!(
        names.iter().collect::<std::collections::HashSet<_>>().len(),
        5
    );
    assert!(names.iter().all(|n| n.starts_with("edenAuto")));
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod auto_writer {
    use super::*;
    pub struct Job {
        pub path: PathBuf,
        pub file: eden_formats::SaveFile,
        pub port: bool,
        pub pixels: Vec<u8>,
    }
    pub fn preview(image: Option<&crate::vfs::Image>) -> Vec<u8> {
        let mut bytes = vec![0; 100 * 57 * 4];
        for (i, p) in bytes.chunks_exact_mut(4).enumerate() {
            p[3] = 255;
            if let Some(img) = image {
                let x = i % 100 * img.w as usize / 100;
                let y = i / 100 * img.h as usize / 57;
                let pos = (y * img.w as usize + x) * 4;
                if let Some(src) = img.rgba.get(pos..pos + 4) {
                    p.copy_from_slice(src);
                }
            }
        }
        bytes
    }
    impl Job {
        pub fn encode(&self) -> anyhow::Result<(Vec<u8>, Vec<u8>)> {
            let mut thumb = Vec::new();
            {
                let mut enc = png::Encoder::new(&mut thumb, 100, 57);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header()?.write_image_data(&self.pixels)?;
            }
            let data = if self.port {
                eden_formats::write_port_sav(&self.file)
            } else {
                eden_formats::write_sav(&self.file)
            };
            Ok((data, thumb))
        }
        fn write(self) -> anyhow::Result<()> {
            let (data, png) = self.encode()?;
            if let Some(dir) = self.path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            for (ext, bytes) in [("png", png), ("sav", data)] {
                crate::storage::atomic_write(&self.path.with_extension(ext), &bytes)?;
            }
            Ok(())
        }
    }

    use std::sync::mpsc::{self, Receiver, SyncSender};
    use std::time::{Duration, Instant};

    struct Worker {
        send: SyncSender<Job>,
        done: Receiver<()>,
        join: std::thread::JoinHandle<()>,
        pending: usize,
    }
    #[derive(Default)]
    pub struct Queue(Option<Worker>);
    impl Queue {
        pub fn submit(&mut self, job: Job) -> anyhow::Result<()> {
            if self.0.is_none() {
                let (send, rx) = mpsc::sync_channel::<Job>(2);
                let (ack, done) = mpsc::channel();
                let join = std::thread::Builder::new().name("auto-save".into()).spawn(move || {
                    for job in rx {
                        if let Err(e) = job.write() { log::warn!("自动存档写入失败: {e}"); }
                        let _ = ack.send(());
                    }
                })?;
                self.0 = Some(Worker { send, done, join, pending: 0 });
            }
            let w = self.0.as_mut().unwrap();
            while w.done.try_recv().is_ok() { w.pending -= 1; }
            w.send.try_send(job).map_err(|e| anyhow::anyhow!("{e}"))?;
            w.pending += 1;
            Ok(())
        }

        pub fn flush(&mut self, budget: Duration) -> bool {
            let Some(w) = self.0.as_mut() else { return true };
            let start = Instant::now();
            while w.pending > 0 {
                if w.done.recv_timeout(budget.saturating_sub(start.elapsed())).is_err() {
                    return false;
                }
                w.pending -= 1;
            }
            true
        }

        pub fn finish(&mut self) {
            if let Some(w) = self.0.take() {
                drop(w.send);
                if w.join.join().is_err() { log::warn!("自动存档线程异常终止"); }
            }
        }
    }
    impl Drop for Queue {
        fn drop(&mut self) { self.finish(); }
    }

    #[test]
    fn stalled_worker_times_out_and_exit_drains_accepted_work() {
        let (send, rx) = mpsc::sync_channel(1);
        let (ack, done) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let join = std::thread::spawn(move || {
            wait.recv().unwrap();
            for _ in rx { ack.send(()).unwrap(); }
        });
        let mut queue = Queue(Some(Worker { send, done, join, pending: 0 }));
        let job = || Job { path: PathBuf::new(),file: Default::default(),port:false,pixels:vec![] };
        queue.submit(job()).unwrap();
        assert!(queue.submit(job()).is_err());
        assert!(!queue.flush(Duration::from_millis(2)));
        release.send(()).unwrap();
        assert!(queue.flush(Duration::from_secs(2)));
        queue.submit(job()).unwrap();
        queue.finish();
        assert!(queue.0.is_none());
    }

    #[test]
    fn write_error_returns_without_panicking() {
        let bad = Job {
            path: PathBuf::from("\0").join("edenAuto0001.sav"),
            file: Default::default(),
            port: false,
            pixels: preview(None),
        };
        assert!(bad.write().is_err());
    }
}

#[test]
fn quick_pages_route_menu_numbered_and_auto_files_separately() {
    let store = crate::storage::MemoryStorage::shared();
    let mut file = eden_formats::SaveFile::default();
    file.body.variables.push(("script_Pointer".into(),"1".into()));
    for stem in (1..=10).map(|n|format!("edenPM{n:04}")).chain(["eden0009".into(),auto_stem(1)]) {
        store.write(&format!("saves/{stem}.sav"), &eden_formats::write_port_sav(&file)).unwrap();
        store.write(&format!("saves/{stem}.png"), &[1]).unwrap();
    }
    for sub in [false,true] {
        let mut menu = SaveLoadMenu::open_with_storage(1,0,true,store.clone());
        if sub { menu.use_subdir(); }
        assert_eq!(menu.quick.len(), if sub { 11 } else { 12 });
        menu.selection = 0;
        menu.confirm();
        if sub { menu.confirm(); }
        assert_eq!(menu.pending_file.as_deref(),Some("edenPM0001"));
        assert!(menu.pending.is_none());
        menu.turn_page(if sub {1} else {-1});
        assert_eq!(menu.quick_name(10-menu.per_page()),Some("eden0009"));
        if sub {
            menu.command(120);
            menu.confirm();
            assert_eq!(menu.pending_file.as_deref(),Some("edenAuto0001"));
        } else {
            assert!(menu.slots[1].comment.starts_with("[Auto]"));
            menu.selection = 1;
            menu.command(5);
            assert!(menu.pending_delete.is_none());
            menu.confirm();
            assert_eq!(menu.pending_file.as_deref(),Some("edenAuto0001"));
        }
    }
}
