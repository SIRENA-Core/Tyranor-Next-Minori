//! 控件自绘：带抗锯齿的圆角面板、线性图标和文字，输出预乘 alpha 位图。
//! 图标全部由线段和圆弧描述，不引入任何图片素材。
use eden_engine::GlyphAtlas;

pub type Color = [f32; 4];

/// 图标图元，坐标在 [-1, 1] 的单位方框内，y 向下。
#[derive(Clone, Copy)]
pub enum Shape {
    Line(f32, f32, f32, f32),
    /// 圆心、半径、起止角（度，顺时针，0 指向右）。
    Arc(f32, f32, f32, f32, f32),
}
use Shape::{Arc, Line};

pub const SKIP: &[Shape] = &[
    Line(-0.75, -0.6, -0.1, 0.0),
    Line(-0.1, 0.0, -0.75, 0.6),
    Line(0.05, -0.6, 0.7, 0.0),
    Line(0.7, 0.0, 0.05, 0.6),
];
pub const AUTO: &[Shape] = &[
    Arc(0.0, 0.0, 0.85, -20.0, 285.0),
    Line(0.22, -0.82, 0.62, -0.92),
    Line(0.22, -0.82, 0.42, -0.45),
    Line(-0.24, -0.38, 0.40, 0.0),
    Line(0.40, 0.0, -0.24, 0.38),
    Line(-0.24, 0.38, -0.24, -0.38),
];
pub const EYE: &[Shape] = &[
    Arc(0.0, 0.46, 1.01, -153.0, -27.0),
    Arc(0.0, -0.46, 1.01, 27.0, 153.0),
    Arc(0.0, 0.0, 0.24, 0.0, 360.0),
];
pub const EYE_OFF: &[Shape] = &[
    Arc(0.0, 0.46, 1.01, -153.0, -27.0),
    Arc(0.0, -0.46, 1.01, 27.0, 153.0),
    Arc(0.0, 0.0, 0.24, 0.0, 360.0),
    Line(-0.7, 0.72, 0.7, -0.72),
];
pub const HISTORY: &[Shape] = &[
    Arc(0.05, 0.0, 0.82, -165.0, 140.0),
    Line(-0.74, -0.21, -0.98, -0.52),
    Line(-0.74, -0.21, -0.44, -0.40),
    Line(0.05, -0.45, 0.05, 0.02),
    Line(0.05, 0.02, 0.40, 0.22),
];
pub const QUICK_SAVE: &[Shape] = &[
    Line(-0.82, 0.30, -0.82, 0.80),
    Line(-0.82, 0.80, 0.82, 0.80),
    Line(0.82, 0.80, 0.82, 0.30),
    Line(0.0, -0.85, 0.0, 0.35),
    Line(-0.40, -0.05, 0.0, 0.37),
    Line(0.0, 0.37, 0.40, -0.05),
];
pub const QUICK_LOAD: &[Shape] = &[
    Line(-0.82, 0.30, -0.82, 0.80),
    Line(-0.82, 0.80, 0.82, 0.80),
    Line(0.82, 0.80, 0.82, 0.30),
    Line(0.0, -0.80, 0.0, 0.40),
    Line(-0.40, -0.40, 0.0, -0.82),
    Line(0.0, -0.82, 0.40, -0.40),
];
pub const SAVE: &[Shape] = &[
    Line(-0.8, -0.8, 0.45, -0.8),
    Line(0.45, -0.8, 0.8, -0.45),
    Line(0.8, -0.45, 0.8, 0.8),
    Line(0.8, 0.8, -0.8, 0.8),
    Line(-0.8, 0.8, -0.8, -0.8),
    Line(-0.42, -0.8, -0.42, -0.32),
    Line(-0.42, -0.32, 0.28, -0.32),
    Line(0.28, -0.32, 0.28, -0.8),
    Line(-0.45, 0.8, -0.45, 0.18),
    Line(-0.45, 0.18, 0.45, 0.18),
    Line(0.45, 0.18, 0.45, 0.8),
];
pub const LOAD: &[Shape] = &[
    Line(-0.85, 0.70, -0.85, -0.65),
    Line(-0.85, -0.65, -0.30, -0.65),
    Line(-0.30, -0.65, -0.05, -0.38),
    Line(-0.05, -0.38, 0.68, -0.38),
    Line(0.68, -0.38, 0.68, -0.08),
    Line(-0.55, -0.08, 0.95, -0.08),
    Line(0.95, -0.08, 0.65, 0.70),
    Line(0.65, 0.70, -0.85, 0.70),
    Line(-0.85, 0.70, -0.55, -0.08),
];
pub const GEAR: &[Shape] = &[
    Arc(0.0, 0.0, 0.24, 0.0, 360.0),
    Arc(0.0, 0.0, 0.60, 0.0, 360.0),
    Line(0.0, -0.62, 0.0, -0.90),
    Line(0.0, 0.62, 0.0, 0.90),
    Line(-0.62, 0.0, -0.90, 0.0),
    Line(0.62, 0.0, 0.90, 0.0),
    Line(-0.44, -0.44, -0.64, -0.64),
    Line(0.44, -0.44, 0.64, -0.64),
    Line(-0.44, 0.44, -0.64, 0.64),
    Line(0.44, 0.44, 0.64, 0.64),
];
pub const HOME: &[Shape] = &[
    Line(-0.88, -0.02, 0.0, -0.80),
    Line(0.0, -0.80, 0.88, -0.02),
    Line(-0.60, -0.22, -0.60, 0.80),
    Line(-0.60, 0.80, 0.60, 0.80),
    Line(0.60, 0.80, 0.60, -0.22),
    Line(-0.18, 0.80, -0.18, 0.32),
    Line(-0.18, 0.32, 0.18, 0.32),
    Line(0.18, 0.32, 0.18, 0.80),
];
pub const CROSS: &[Shape] = &[Line(-0.6, -0.6, 0.6, 0.6), Line(-0.6, 0.6, 0.6, -0.6)];
pub const CHEVRON_LEFT: &[Shape] = &[Line(0.28, -0.6, -0.30, 0.0), Line(-0.30, 0.0, 0.28, 0.6)];
pub const CHEVRON_RIGHT: &[Shape] = &[Line(-0.28, -0.6, 0.30, 0.0), Line(0.30, 0.0, -0.28, 0.6)];

fn distance(shape: Shape, x: f32, y: f32) -> f32 {
    match shape {
        Line(ax, ay, bx, by) => {
            let (dx, dy) = (bx - ax, by - ay);
            let t =
                (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
            (x - ax - dx * t).hypot(y - ay - dy * t)
        }
        Arc(cx, cy, r, from, to) => {
            let angle = (y - cy).atan2(x - cx).to_degrees();
            if (angle - from).rem_euclid(360.0) <= to - from {
                ((x - cx).hypot(y - cy) - r).abs()
            } else {
                let end = |a: f32| {
                    (x - cx - r * a.to_radians().cos()).hypot(y - cy - r * a.to_radians().sin())
                };
                end(from).min(end(to))
            }
        }
    }
}

/// 圆角矩形的有向距离，内部为负。
fn rrect_distance(rect: [f32; 4], radius: f32, x: f32, y: f32) -> f32 {
    let [left, top, w, h] = rect;
    let r = radius.min(w * 0.5).min(h * 0.5);
    let qx = (x - left - w * 0.5).abs() - (w * 0.5 - r);
    let qy = (y - top - h * 0.5).abs() - (h * 0.5 - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pixels: Vec<Color>,
}

impl Canvas {
    pub fn new(width: f32, height: f32) -> Self {
        let width = (width.ceil() as u32).clamp(1, 4096);
        let height = (height.ceil() as u32).clamp(1, 4096);
        Self {
            width,
            height,
            pixels: vec![[0.0; 4]; (width * height) as usize],
        }
    }
    fn blend(&mut self, x: u32, y: u32, color: Color, coverage: f32) {
        let a = color[3] * coverage.clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let pixel = &mut self.pixels[(y * self.width + x) as usize];
        for i in 0..3 {
            pixel[i] = color[i] * a + pixel[i] * (1.0 - a);
        }
        pixel[3] = a + pixel[3] * (1.0 - a);
    }
    /// 只扫描给定包围盒内的像素。
    fn shade(&mut self, bounds: [f32; 4], color: Color, coverage: impl Fn(f32, f32) -> f32) {
        let [left, top, w, h] = bounds;
        let (x0, y0) = (left.floor().max(0.0) as u32, top.floor().max(0.0) as u32);
        let x1 = ((left + w).ceil().max(0.0) as u32).min(self.width);
        let y1 = ((top + h).ceil().max(0.0) as u32).min(self.height);
        for y in y0..y1 {
            for x in x0..x1 {
                let c = coverage(x as f32 + 0.5, y as f32 + 0.5);
                self.blend(x, y, color, c);
            }
        }
    }
    pub fn rrect(&mut self, rect: [f32; 4], radius: f32, color: Color) {
        self.shade(rect, color, |x, y| 0.5 - rrect_distance(rect, radius, x, y));
    }
    pub fn outline(&mut self, rect: [f32; 4], radius: f32, width: f32, color: Color) {
        self.shade(rect, color, |x, y| {
            let d = rrect_distance(rect, radius, x, y);
            (0.5 - d).min(d + width + 0.5)
        });
    }
    /// 图元按到最近者的距离取并集，接缝处不会重复叠色。
    pub fn icon(
        &mut self,
        shapes: &[Shape],
        cx: f32,
        cy: f32,
        half: f32,
        stroke: f32,
        color: Color,
    ) {
        let reach = half * 1.25 + stroke;
        self.shade(
            [cx - reach, cy - reach, reach * 2.0, reach * 2.0],
            color,
            |x, y| {
                let (u, v) = ((x - cx) / half, (y - cy) / half);
                let nearest = shapes
                    .iter()
                    .map(|&s| distance(s, u, v))
                    .fold(f32::MAX, f32::min);
                stroke * 0.5 - nearest * half + 0.5
            },
        );
    }
    /// 以 `cx` 水平居中、`cy` 垂直居中绘制单行文字；超过 `max_width` 时缩小字号。
    pub fn text(
        &mut self,
        font: &GlyphAtlas,
        text: &str,
        cx: f32,
        cy: f32,
        size: f32,
        max_width: f32,
        color: Color,
    ) {
        let natural = text_width(font, text, size);
        let size = if natural > max_width {
            size * max_width / natural
        } else {
            size
        };
        let mut pen = cx - text_width(font, text, size) * 0.5;
        let baseline = cy + size * 0.36;
        for c in text.chars() {
            let (m, bitmap) = font.rasterize(c, size);
            let left = (pen + m.xmin as f32).round() as i64;
            let top = (baseline - (m.ymin as f32 + m.height as f32)).round() as i64;
            for row in 0..m.height {
                for col in 0..m.width {
                    let (x, y) = (left + col as i64, top + row as i64);
                    if x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height {
                        self.blend(
                            x as u32,
                            y as u32,
                            color,
                            bitmap[row * m.width + col] as f32 / 255.0,
                        );
                    }
                }
            }
            pen += m.advance_width;
        }
    }
    pub fn rgba(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|p| p.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8))
            .collect()
    }
}

pub fn text_width(font: &GlyphAtlas, text: &str, size: f32) -> f32 {
    text.chars()
        .map(|c| font.rasterize(c, size).0.advance_width)
        .sum()
}
