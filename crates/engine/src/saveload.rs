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
    let sav = slot_file(abs, "sav");
    let thumb = slot_file(abs, "png");
    let mut s = SaveSlot {
        exists: false,
        timestamp: String::new(),
        comment: String::new(),
        mtime: None,
        thumb,
    };
    if let Some(storage) = storage {
        let sav_key = format!("saves/eden{abs:04}.sav");
        let thumb_key = format!("saves/eden{abs:04}.png");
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
        s.thumb = PathBuf::from(format!("~save/eden{abs:04}.png"));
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
            save_comment_request: None,
            awaiting_save_comment: false,
            pending_comment: None,
            dead: false,
        };
        m.rebuild();
        m
    }
    pub fn rebuild(&mut self) {
        self.slots = (0..10)
            .map(|i| probe(self.page * 10 + i, self.storage.as_deref()))
            .collect();
    }
    pub fn turn_page(&mut self, dir: i32) {
        let min = if self.mode == 0 { 1 } else { 0 };
        let target = self.page as i32 + dir;
        if target >= min && target <= 9 {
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
        if self.selection < 0 {
            self.selection = 9;
        } else {
            self.selection = NAV_LEFT[self.selection as usize];
        }
    }
    pub fn key_right(&mut self) {
        if self.selection < 0 {
            self.selection = 0;
        } else {
            self.selection = NAV_RIGHT[self.selection as usize];
        }
    }
    pub fn key_up(&mut self) {
        if self.selection < 0 {
            self.selection = 9;
        } else if self.selection >= 5 {
            self.selection = if self.selection == 5 { 9 } else { self.selection - 1 };
        } else {
            self.selection = if self.selection == 0 { 4 } else { self.selection - 1 };
        }
    }
    pub fn key_down(&mut self) {
        if self.selection < 0 {
            self.selection = 0;
        } else if self.selection >= 5 {
            self.selection = if self.selection == 9 { 5 } else { self.selection + 1 };
        } else {
            self.selection = if self.selection == 4 { 0 } else { self.selection + 1 };
        }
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
        match cmd {
            2 => self.turn_page(-1),
            3 => self.turn_page(1),
            4 => self.state = 2,
            5 => {
                if self.selection >= 0 {
                    let i = self.selection as usize;
                    if self.slots.get(i).is_some_and(|s| s.exists) {
                        self.pending_delete = Some(self.page * 10 + i);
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
                        self.pending = Some(abs);
                        self.state = 2;
                    }
                }
            }
            _ => {}
        }
    }
    pub fn confirm(&mut self) {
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
