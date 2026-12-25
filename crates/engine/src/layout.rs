//! 画布分辨率与界面布局族。
//!
//! 分辨率取自游戏自带的整屏界面图，不按作品名判断；各界面按布局族选坐标。

use crate::render::text::TextBox;

/// 依次读取的整屏界面图，第一张存在的图决定画布尺寸。
/// 新增候选只能接在末尾：已支持作品靠靠前的几张识别，顺序不能变。
pub const CANVAS_PROBES: &[&str] = &[
    "topMenu0.png",
    "topMenu1.png",
    "topmenu/TopMenuA.png",
    "topmenu/topMenuMemories.png",
    "topmenu/topmenu.png",
    "topmenu.png",
    "configBase.png",
];

pub fn detect_canvas(size_of: impl Fn(&str) -> Option<(u32, u32)>) -> Option<[u32; 2]> {
    let (w, h) = CANVAS_PROBES.iter().find_map(|name| size_of(name))?;
    ((640..=3840).contains(&w) && (480..=2160).contains(&h)).then_some([w, h])
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UiFamily {
    /// eden 的 1024x640 界面；其它未识别尺寸也沿用。
    #[default]
    Standard,
    /// 1280x720。
    Hd,
    /// 800x600 的早期界面（素材同设计，位置不同）。
    Classic,
}

impl UiFamily {
    pub fn of(eden_ui: bool, logical_w: f32, logical_h: f32) -> Self {
        if eden_ui {
            Self::Standard
        } else if logical_w >= 1200.0 {
            Self::Hd
        } else if (logical_w - 800.0).abs() < 1.0 && (logical_h - 600.0).abs() < 1.0 {
            Self::Classic
        } else {
            Self::Standard
        }
    }
}

/// 按固定尺寸排版、再等比缩放居中的界面：宿主自绘的回退界面（1024x640，画布更小时缩小），
/// 以及大画布作品沿用的 800x600 存读档套件（放大）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    /// 排版区尺寸。
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
}

pub const STAGE_W: f32 = 1024.0;
pub const STAGE_H: f32 = 640.0;

impl Stage {
    pub fn for_canvas(logical_w: f32, logical_h: f32) -> Option<Self> {
        let stage = Self::fit(STAGE_W, STAGE_H, logical_w, logical_h);
        (stage.scale < 0.999).then_some(stage)
    }

    fn fit(w: f32, h: f32, logical_w: f32, logical_h: f32) -> Self {
        let scale = (logical_w / w).min(logical_h / h);
        Self { w, h, scale, dx: (logical_w - w * scale) * 0.5, dy: (logical_h - h * scale) * 0.5 }
    }

    /// 底图是 800x600、画布更大时的缩放参数；底图与画布配套时返回 None。
    pub fn for_classic_sheet(sheet: (f32, f32), logical_w: f32, logical_h: f32) -> Option<Self> {
        let classic = (sheet.0 - 800.0).abs() < 1.0 && (sheet.1 - 600.0).abs() < 1.0;
        (classic && logical_w > 801.0 && logical_h > 601.0).then(|| Self::fit(800.0, 600.0, logical_w, logical_h))
    }

    /// 整块画布在排版坐标里的矩形，用来铺满等比缩放留下的边。
    pub fn canvas_rect(&self) -> [f32; 4] {
        let (x, y) = self.to_stage(0.0, 0.0);
        [x, y, self.w - 2.0 * x, self.h - 2.0 * y]
    }

    /// 画布坐标 → 排版坐标（指针用）。
    pub fn to_stage(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.dx) / self.scale, (y - self.dy) / self.scale)
    }

    /// 排版矩形 [x, y, w, h] → 画布矩形。
    pub fn place(&self, rect: [f32; 4]) -> [f32; 4] {
        [
            self.dx + rect[0] * self.scale,
            self.dy + rect[1] * self.scale,
            rect[2] * self.scale,
            rect[3] * self.scale,
        ]
    }
}

/// 800x600 标题底图 `topmenu*.png` 自带菜单文字：NewGame、LoadGame、System、Memories、(空)、Exit。
pub const TITLE_HIT_CLASSIC: [[f32; 4]; 6] = [
    [680.0, 42.0, 800.0, 71.0],
    [680.0, 71.0, 800.0, 100.0],
    [680.0, 100.0, 800.0, 128.0],
    [680.0, 128.0, 800.0, 157.0],
    [0.0, 0.0, 0.0, 0.0],
    [680.0, 157.0, 800.0, 186.0],
];

/// 800x600 消息文字框。返回 (正文框, 姓名框)。
/// 消息窗贴底，不同作品高度不同（183 或 247），文字按窗顶定位。
pub fn classic_message_boxes(mode: i64, panel_h: f32) -> (TextBox, Option<TextBox>) {
    let at = |oy: f32, rect: [f32; 4]| TextBox { ox: 0.0, oy, rect };
    match mode {
        1 => {
            // 加高的消息窗上沿是一段透明渐变，文字相应下移。
            let top = if panel_h >= 220.0 { 70.0 } else { 39.0 };
            let boxed = || at(600.0 - panel_h, [52.0, top, 748.0, panel_h]);
            (boxed(), Some(boxed()))
        }
        2 => (
            at(0.0, [104.0, 32.0, 776.0, 590.0]),
            Some(at(0.0, [24.0, 32.0, 104.0, 590.0])),
        ),
        4 => (at(0.0, [40.0, 32.0, 760.0, 590.0]), None),
        _ => (
            at(525.0, [92.0, 5.0, 790.0, 75.0]),
            Some(at(525.0, [14.0, 5.0, 92.0, 75.0])),
        ),
    }
}

/// 800x600 设置页 FONT 区上下箭头（实心三角）内部各取一块 8x8 的点。
pub const CLASSIC_FONT_ARROWS: [(u32, u32); 2] = [(246, 437), (246, 460)];

/// 800x600 设置页底图上有没有字体切换箭头。有的汉化底图把 FONT 区换成了
/// 别的内容（如 STAFF 名单），这时宿主不画字体预览，也不响应箭头点击。
pub fn has_font_arrows(rgba: &[u8], width: u32, height: u32) -> bool {
    CLASSIC_FONT_ARROWS.iter().all(|&(x, y)| is_solid_block(rgba, width, height, x, y, 8))
}

/// `(x, y)` 起的 `side`x`side` 方块几乎全是亮色（文字笔画填不满）。
fn is_solid_block(rgba: &[u8], width: u32, height: u32, x: u32, y: u32, side: u32) -> bool {
    if x + side > width || y + side > height {
        return false;
    }
    let bright = (y..y + side)
        .flat_map(|py| (x..x + side).map(move |px| (px, py)))
        .filter(|&(px, py)| {
            let i = ((py * width + px) * 4) as usize;
            rgba.get(i..i + 3)
                .is_some_and(|p| (p[0] as u32 + p[1] as u32 + p[2] as u32) > 3 * 128)
        })
        .count() as u32;
    bright * 10 >= side * side * 9
}

/// 设置页底图上的勾选框是深底上的亮色细框。用它判断某一格有没有开关
/// （各作品的角色语音个数不同）。`(x, y)` 是 14x14 方框的左上角。
pub fn has_checkbox(rgba: &[u8], width: u32, height: u32, x: u32, y: u32) -> bool {
    const BOX: u32 = 14;
    if x == 0 || y == 0 || x + BOX >= width || y + BOX >= height {
        return false;
    }
    let bright = |px: u32, py: u32| {
        let i = ((py * width + px) * 4) as usize;
        rgba.get(i..i + 3)
            .is_some_and(|p| (p[0] as u32 + p[1] as u32 + p[2] as u32) > 3 * 128)
    };
    let count = |x0: u32, y0: u32, side: u32| {
        (y0..y0 + side)
            .flat_map(|py| (x0..x0 + side).map(move |px| (px, py)))
            .filter(|&(px, py)| bright(px, py))
            .count()
    };
    count(x - 1, y - 1, BOX + 2) >= 24 && count(x + 4, y + 4, BOX - 8) <= 4
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe<'a>(assets: &'a [(&'a str, (u32, u32))]) -> impl Fn(&str) -> Option<(u32, u32)> + 'a {
        move |name| assets.iter().find(|a| a.0 == name).map(|a| a.1)
    }

    #[test]
    fn canvas_follows_the_first_full_screen_art() {
        assert_eq!(
            detect_canvas(probe(&[("topmenu.png", (800, 600)), ("configBase.png", (800, 600))])),
            Some([800, 600])
        );
        assert_eq!(detect_canvas(probe(&[("configBase.png", (800, 600))])), Some([800, 600]));
        // 靠前的图优先，后接的候选不能改写已支持作品的尺寸。
        assert_eq!(
            detect_canvas(probe(&[("topMenu0.png", (1024, 640)), ("configBase.png", (800, 600))])),
            Some([1024, 640])
        );
        assert_eq!(
            detect_canvas(probe(&[
                ("topmenu/TopMenuA.png", (1280, 720)),
                ("topmenu.png", (800, 600)),
            ])),
            Some([1280, 720])
        );
        assert_eq!(detect_canvas(probe(&[("topmenu.png", (200, 100))])), None);
        assert_eq!(detect_canvas(probe(&[])), None);
    }

    #[test]
    fn ui_family_depends_on_canvas_not_title() {
        assert_eq!(UiFamily::of(true, 1024.0, 640.0), UiFamily::Standard);
        assert_eq!(UiFamily::of(false, 1024.0, 640.0), UiFamily::Standard);
        assert_eq!(UiFamily::of(false, 1280.0, 720.0), UiFamily::Hd);
        assert_eq!(UiFamily::of(false, 800.0, 600.0), UiFamily::Classic);
    }

    #[test]
    fn host_stage_only_shrinks_small_canvases() {
        assert_eq!(Stage::for_canvas(1024.0, 640.0), None);
        assert_eq!(Stage::for_canvas(1280.0, 720.0), None);
        let stage = Stage::for_canvas(800.0, 600.0).unwrap();
        // 排版区右下角缩进画布内，且指针换算与摆放互逆。
        let [x, y, w, h] = stage.place([0.0, 0.0, STAGE_W, STAGE_H]);
        assert!(x >= 0.0 && y >= 0.0 && x + w <= 800.01 && y + h <= 600.01);
        let (sx, sy) = stage.to_stage(x + w, y + h);
        assert!((sx - STAGE_W).abs() < 0.01 && (sy - STAGE_H).abs() < 0.01);
    }

    #[test]
    fn classic_sheet_on_a_larger_canvas_is_letterboxed() {
        assert_eq!(Stage::for_classic_sheet((1280.0, 720.0), 1280.0, 720.0), None);
        assert_eq!(Stage::for_classic_sheet((800.0, 600.0), 800.0, 600.0), None);
        let stage = Stage::for_classic_sheet((800.0, 600.0), 1280.0, 720.0).unwrap();
        for (got, want) in stage.place([0.0, 0.0, 800.0, 600.0]).into_iter().zip([160.0, 0.0, 960.0, 720.0]) {
            assert!((got - want).abs() < 0.01);
        }
        let (x, y) = stage.to_stage(160.0 + 38.4, 36.0);
        assert!((x - 32.0).abs() < 0.01 && (y - 30.0).abs() < 0.01);
        let canvas = stage.place(stage.canvas_rect());
        for (got, want) in canvas.into_iter().zip([0.0, 0.0, 1280.0, 720.0]) {
            assert!((got - want).abs() < 0.01);
        }
    }

    #[test]
    fn classic_layout_stays_inside_the_canvas() {
        for r in TITLE_HIT_CLASSIC {
            assert!(r[2] <= 800.0 && r[3] <= 600.0);
        }
        for (mode, panel_h) in [(1, 183.0), (1, 247.0), (2, 600.0), (3, 75.0), (4, 600.0)] {
            let (body, name) = classic_message_boxes(mode, panel_h);
            for b in std::iter::once(body).chain(name) {
                assert!(b.ox + b.rect[2] <= 800.0, "mode {mode}");
                assert!(b.oy + b.rect[1] >= 0.0 && b.oy + b.rect[1] < 600.0, "mode {mode}");
            }
        }
    }

    #[test]
    fn checkbox_probe_finds_outlines_only() {
        let (w, h) = (64u32, 32u32);
        let mut rgba = vec![20u8; (w * h * 4) as usize];
        for i in 0..14 {
            for (px, py) in [(8 + i, 8), (8 + i, 21), (8, 8 + i), (21, 8 + i)] {
                let at = ((py * w + px) * 4) as usize;
                rgba[at..at + 3].fill(240);
            }
        }
        assert!(has_checkbox(&rgba, w, h, 8, 8));
        assert!(!has_checkbox(&rgba, w, h, 36, 8));
        // 实心亮块不是方框。
        let solid = vec![240u8; (w * h * 4) as usize];
        assert!(!has_checkbox(&solid, w, h, 8, 8));
    }

    #[test]
    fn font_arrows_need_solid_blocks_at_both_positions() {
        let (w, h) = (800u32, 600u32);
        let mut rgba = vec![20u8; (w * h * 4) as usize];
        let fill = |rgba: &mut Vec<u8>, x0: u32, y0: u32, x1: u32, y1: u32| {
            for py in y0..y1 {
                for px in x0..x1 {
                    let at = ((py * w + px) * 4) as usize;
                    rgba[at..at + 3].fill(240);
                }
            }
        };
        assert!(!has_font_arrows(&rgba, w, h));
        // 只有一个箭头不算。
        fill(&mut rgba, 240, 430, 260, 446);
        assert!(!has_font_arrows(&rgba, w, h));
        fill(&mut rgba, 240, 458, 260, 470);
        assert!(has_font_arrows(&rgba, w, h));
        // 同一位置只有细笔画（隔行的横线）时不算。
        let mut strokes = vec![20u8; (w * h * 4) as usize];
        for y in (430..470).step_by(2) {
            fill(&mut strokes, 236, y, 264, y + 1);
        }
        assert!(!has_font_arrows(&strokes, w, h));
    }
}
