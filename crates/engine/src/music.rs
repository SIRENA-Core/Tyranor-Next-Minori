use crate::cgdata::MUSIC_TRACKS;
pub const MODE_TRACKS: usize = 16;
pub const MODES: usize = 3;
pub const TRACK_HIT: [f32; 4] = [110.0, 34.0, 584.0, 546.0];
pub const ROW_H: f32 = 32.0;
pub const BTN_PREV: [f32; 4] = [688.0, 160.0, 736.0, 208.0];
pub const BTN_PLAY: [f32; 4] = [752.0, 160.0, 800.0, 208.0];
pub const BTN_STOP: [f32; 4] = [816.0, 160.0, 864.0, 208.0];
pub const BTN_NEXT: [f32; 4] = [880.0, 160.0, 928.0, 208.0];
pub const BTN_MODE: [f32; 4] = [96.0, 570.0, 448.0, 612.0];
pub const BTN_PREVPAGE: [f32; 4] = [600.0, 570.0, 720.0, 612.0];
pub const BTN_NEXTPAGE: [f32; 4] = [720.0, 570.0, 844.0, 612.0];
pub const BTN_EXIT: [f32; 4] = [844.0, 570.0, 946.0, 612.0];
pub const TRACK_HIT_HD: [f32; 4] = [148.0, 96.0, 560.0, 608.0];
pub const BTN_PREV_HD: [f32; 4] = [576.0, 560.0, 640.0, 624.0];
pub const BTN_PLAY_HD: [f32; 4] = [656.0, 560.0, 720.0, 624.0];
pub const BTN_STOP_HD: [f32; 4] = [736.0, 560.0, 800.0, 624.0];
pub const BTN_NEXT_HD: [f32; 4] = [816.0, 560.0, 880.0, 624.0];
pub const BTN_NEXTPAGE_HD: [f32; 4] = [680.0, 648.0, 810.0, 700.0];
pub const BTN_EXIT_HD: [f32; 4] = [816.0, 648.0, 930.0, 700.0];
pub const TIME_MIN_AT: [f32; 2] = [769.0, 81.0];
pub const TIME_SEC_AT: [f32; 2] = [865.0, 81.0];
pub const TRACK_NO_AT: [f32; 2] = [896.0, 39.0];
pub const METER_RECT: [f32; 4] = [760.0, 270.0, 920.0, 345.0];
pub const METER_BARS: usize = 20;
pub const APPEND_INSTALLED: bool = false;
pub fn track_name(abs: usize) -> Option<&'static str> {
    let n = MUSIC_TRACKS.get(abs)?;
    (!n.is_empty()).then_some(n)
}
pub struct MusicMenu {
    pub mode: usize,
    pub selected: i32,
    pub playing: bool,
    pub playing_abs: i32,
    pub highlight: i32,
    pub elapsed: u32,
    pub spectrum: Vec<f32>,
    pub last_click: Option<(i32, web_time::Instant)>,
    pub dynamic_tracks: Option<Vec<String>>,
    pub hd: bool,
    pub fade: u8,
    closing: bool,
    pub dead: bool,
}
impl MusicMenu {
    pub fn open() -> Self {
        MusicMenu {
            mode: 0,
            selected: -1,
            playing: false,
            playing_abs: -1,
            highlight: -1,
            elapsed: 0,
            spectrum: vec![0.0; METER_BARS],
            last_click: None,
            dynamic_tracks: None,
            hd: false,
            fade: 0,
            closing: false,
            dead: false,
        }
    }
    pub fn open_dynamic(tracks: Vec<String>, hd: bool) -> Self {
        MusicMenu {
            mode: 0,
            selected: -1,
            playing: false,
            playing_abs: -1,
            highlight: -1,
            elapsed: 0,
            spectrum: vec![0.0; METER_BARS],
            last_click: None,
            dynamic_tracks: Some(tracks),
            hd,
            fade: 0,
            closing: false,
            dead: false,
        }
    }
    pub fn page_count(&self) -> usize {
        if let Some(tracks) = &self.dynamic_tracks {
            tracks.len().div_ceil(MODE_TRACKS).max(1)
        } else if APPEND_INSTALLED {
            3
        } else {
            2
        }
    }
    pub fn track_at(&self, abs: usize) -> Option<&str> {
        if let Some(tracks) = &self.dynamic_tracks {
            tracks.get(abs).map(|s| s.as_str()).filter(|s| !s.is_empty())
        } else {
            track_name(abs)
        }
    }
    pub fn base(&self) -> String {
        if self.hd {
            format!("musicPage{}.png", self.mode + 1)
        } else {
            format!("music{}.png", self.mode + 1)
        }
    }
    pub fn row_track(&self, row: i32) -> Option<usize> {
        if !(0..MODE_TRACKS as i32).contains(&row) {
            return None;
        }
        let abs = self.mode * MODE_TRACKS + row as usize;
        self.track_at(abs).map(|_| row as usize)
    }
    pub fn play(&mut self, row: i32) -> Option<String> {
        let row = self.row_track(row)?;
        let abs = self.mode * MODE_TRACKS + row;
        let name = self.track_at(abs)?.to_string();
        self.playing_abs = abs as i32;
        self.playing = true;
        self.elapsed = 0;
        Some(name)
    }
    pub fn stop(&mut self) {
        self.playing = false;
        self.playing_abs = -1;
        self.highlight = -1;
    }
    pub fn advance(&mut self) -> Option<String> {
        let mut idx = (self.playing_abs + 1).max(0) as usize;
        let limit = self.page_count() * MODE_TRACKS;
        if idx >= limit || self.track_at(idx).is_none() {
            idx = 0;
        }
        let Some(name) = self.track_at(idx).map(str::to_string) else {
            self.stop();
            return None;
        };
        self.playing_abs = idx as i32;
        self.elapsed = 0;
        Some(name)
    }
    pub fn step(&mut self, dir: i32) -> Option<String> {
        let total = self
            .dynamic_tracks
            .as_ref()
            .map(|t| t.len().max(1))
            .unwrap_or(48);
        let cur = if self.selected >= 0 { self.selected } else { 0 };
        let abs_cur = self.mode * MODE_TRACKS + cur as usize;
        let mut abs_next = (abs_cur as i64 + dir as i64).rem_euclid(total as i64) as usize;
        if self.track_at(abs_next).is_none() {
            abs_next = 0;
        }
        let (m, t) = (abs_next / MODE_TRACKS, (abs_next % MODE_TRACKS) as i32);
        if m != self.mode {
            self.mode = m;
            self.selected = -1;
        }
        self.selected = t;
        if self.playing {
            let name = self.track_at(abs_next)?.to_string();
            self.playing_abs = abs_next as i32;
            self.elapsed = 0;
            Some(name)
        } else {
            None
        }
    }
    pub fn toggle_mode(&mut self) -> bool {
        if self.dynamic_tracks.is_some() || !APPEND_INSTALLED {
            return false;
        }
        self.mode = if self.mode == 2 { 0 } else { 2 };
        self.selected = 0;
        self.mode_changed()
    }
    pub fn turn_mode(&mut self, dir: i32) -> bool {
        let pages = self.page_count();
        let next = (self.mode as i32 + dir).rem_euclid(pages as i32) as usize;
        self.mode = next;
        self.selected = 0;
        self.mode_changed()
    }
    fn mode_changed(&mut self) -> bool {
        self.playing = false;
        self.playing_abs = -1;
        self.highlight = 0;
        true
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
        if self.playing_abs >= 0 {
            let abs = self.playing_abs as usize;
            if abs / MODE_TRACKS == self.mode {
                self.highlight = (abs % MODE_TRACKS) as i32;
            }
        }
    }
    pub fn alpha(&self) -> f32 {
        self.fade as f32 / 255.0
    }
}

