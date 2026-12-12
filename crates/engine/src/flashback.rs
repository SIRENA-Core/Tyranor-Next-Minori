//! Generic Memories Flashback / Scene Recall menu backed by script discovery.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashbackEntry {
    pub script: String,
    pub label: String,
    pub thumb: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashbackHit {
    Cell(usize),
    Prev,
    Next,
    Return,
    None,
}

pub const PER_PAGE: usize = 12;

pub fn discover_flashbacks(scripts: &[String], sys_entries: &[String]) -> Vec<FlashbackEntry> {
    let mut matched: Vec<String> = scripts
        .iter()
        .filter(|name| is_flashback_script(name))
        .cloned()
        .collect();
    matched.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
    matched.dedup_by(|a, b| a.eq_ignore_ascii_case(b));

    matched
        .into_iter()
        .map(|script| {
            let stem = script
                .strip_suffix(".sc")
                .or_else(|| script.strip_suffix(".SC"))
                .unwrap_or(&script);
            let short = stem
                .strip_prefix("fb_")
                .or_else(|| stem.strip_prefix("FB_"))
                .or_else(|| stem.strip_prefix("mem"))
                .or_else(|| stem.strip_prefix("MEM"))
                .unwrap_or(stem);
            let label = short.replace('_', " ").to_ascii_uppercase();
            let thumb = find_thumb(sys_entries, stem, short);
            FlashbackEntry {
                script,
                label,
                thumb,
            }
        })
        .collect()
}

pub(crate) fn is_flashback_script(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    if !low.ends_with(".sc") || low == "memop.sc" || low == "recall.sc" {
        return false;
    }
    low.starts_with("fb_") || low.starts_with("mem")
}

fn find_thumb(sys_entries: &[String], stem: &str, short: &str) -> Option<String> {
    let stem_png = format!("{}.png", stem.to_ascii_lowercase());
    let short_png = format!("{}.png", short.to_ascii_lowercase());
    sys_entries
        .iter()
        .find(|entry| {
            let low = entry.replace('\\', "/").to_ascii_lowercase();
            (low.contains("recall/thumb/") || low.contains("flash"))
                && (low.ends_with(&format!("/{stem_png}"))
                    || low.ends_with(&format!("/{short_png}"))
                    || low == stem_png
                    || low == short_png)
        })
        .cloned()
}

pub struct FlashbackMenu {
    pub entries: Vec<FlashbackEntry>,
    pub page: usize,
    pub pages: usize,
    pub hover: Option<usize>,
    pub hd: bool,
    pub fade: u8,
    closing: bool,
    pub dead: bool,
    /// 作品自带回想版面（`memories\\recall\\recall.png`）上的各块与脚本；为空时用通用列表。
    /// 版面模式下 `hover` 指块序号，等于块数时指 EXIT。
    pub board: Vec<([f32; 4], String)>,
    pub board_exit: [f32; 4],
}

impl FlashbackMenu {
    pub fn open(entries: Vec<FlashbackEntry>, hd: bool) -> Self {
        let pages = entries.len().div_ceil(PER_PAGE).max(1);
        Self {
            entries,
            page: 0,
            pages,
            hover: None,
            hd,
            fade: 0,
            closing: false,
            dead: false,
            board: Vec::new(),
            board_exit: [0.0; 4],
        }
    }
    pub fn open_board(board: Vec<([f32; 4], String)>, exit: [f32; 4], hd: bool) -> Self {
        Self { board, board_exit: exit, ..Self::open(Vec::new(), hd) }
    }
    /// 版面模式下指针所在的块（等于块数表示 EXIT）。
    pub fn board_at(&self, x: f32, y: f32) -> Option<usize> {
        let inside = |r: &[f32; 4]| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        self.board
            .iter()
            .position(|(r, _)| inside(r))
            .or_else(|| inside(&self.board_exit).then_some(self.board.len()))
    }

    pub fn page_entry(&self, cell: usize) -> Option<&FlashbackEntry> {
        self.entries.get(self.page * PER_PAGE + cell)
    }

    pub fn prev_page(&mut self) {
        self.page = if self.page == 0 {
            self.pages.saturating_sub(1)
        } else {
            self.page - 1
        };
    }

    pub fn next_page(&mut self) {
        self.page = (self.page + 1) % self.pages.max(1);
    }

    pub fn close(&mut self) {
        self.closing = true;
    }

    pub fn tick(&mut self) {
        if self.closing {
            self.fade = self.fade.saturating_sub(12);
            if self.fade == 0 {
                self.dead = true;
            }
        } else {
            self.fade = self.fade.saturating_add(12);
        }
    }

    pub fn alpha(&self) -> f32 {
        self.fade as f32 / 255.0
    }
}

pub fn cell_rects(lw: f32, lh: f32) -> [[f32; 4]; PER_PAGE] {
    let margin_x = lw * 0.08;
    let top_y = lh * 0.14;
    let bottom_y = lh * 0.84;
    let cols = 3usize;
    let rows = 4usize;
    let gap_x = 18.0;
    let gap_y = 14.0;
    let cell_w = ((lw - margin_x * 2.0) - gap_x * (cols - 1) as f32) / cols as f32;
    let cell_h = ((bottom_y - top_y) - gap_y * (rows - 1) as f32) / rows as f32;
    std::array::from_fn(|i| {
        let col = i % cols;
        let row = i / cols;
        let x0 = margin_x + col as f32 * (cell_w + gap_x);
        let y0 = top_y + row as f32 * (cell_h + gap_y);
        [x0, y0, x0 + cell_w, y0 + cell_h]
    })
}

pub fn control_rects(lw: f32, lh: f32) -> [[f32; 4]; 3] {
    let y0 = lh * 0.88;
    let y1 = lh * 0.96;
    let btn_w = (lw * 0.13).clamp(110.0, 160.0);
    let gap = 14.0;
    let total = btn_w * 3.0 + gap * 2.0;
    let x_start = lw - lw * 0.08 - total;
    [
        [x_start, y0, x_start + btn_w, y1],
        [x_start + btn_w + gap, y0, x_start + btn_w * 2.0 + gap, y1],
        [
            x_start + (btn_w + gap) * 2.0,
            y0,
            x_start + total,
            y1,
        ],
    ]
}

pub fn hit_test(lw: f32, lh: f32, x: f32, y: f32) -> FlashbackHit {
    for (i, r) in cell_rects(lw, lh).iter().enumerate() {
        if x >= r[0] && x < r[2] && y >= r[1] && y < r[3] {
            return FlashbackHit::Cell(i);
        }
    }
    let ctrls = control_rects(lw, lh);
    for (i, r) in ctrls.iter().enumerate() {
        if x >= r[0] && x < r[2] && y >= r[1] && y < r[3] {
            return match i {
                0 => FlashbackHit::Prev,
                1 => FlashbackHit::Next,
                _ => FlashbackHit::Return,
            };
        }
    }
    FlashbackHit::None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_flashbacks_generically_without_game_hardcoding() {
        let perseus_like: Vec<String> = ["test.sc", "memop.sc", "K01.sc", "fb_aya_04.sc", "fb_tou_12.sc"]
            .into_iter()
            .map(String::from)
            .collect();
        let found = discover_flashbacks(&perseus_like, &[]);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].script, "fb_aya_04.sc");
        assert_eq!(found[0].label, "AYA 04");
        assert_eq!(found[1].script, "fb_tou_12.sc");

        let yorino_like: Vec<String> = ["test.sc", "recall.sc", "memH00.sc", "memT01.sc", "A01.sc"]
            .into_iter()
            .map(String::from)
            .collect();
        let sys: Vec<String> = ["memories\\recall\\thumb\\H00.png".into()].into();
        let found2 = discover_flashbacks(&yorino_like, &sys);
        assert_eq!(found2.len(), 2);
        assert_eq!(found2[0].script, "memH00.sc");
        assert_eq!(found2[0].thumb.as_deref(), Some("memories\\recall\\thumb\\H00.png"));

        let eden_like: Vec<String> = ["A001.sc", "memOp.sc", "D001.sc"]
            .into_iter()
            .map(String::from)
            .collect();
        assert!(discover_flashbacks(&eden_like, &[]).is_empty());
    }
}
