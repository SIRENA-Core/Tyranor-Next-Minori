//! 由核心生成的逻辑绘制数据，不持有窗口或设备。
use super::text::GlyphQuad;
use crate::video::MovieFrame;
use std::sync::Arc;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpriteBlend {
    Normal,
    Screen,
    Multiply,
    Additive,
}

/// 按原程序 0x41cee0 规则根据资源文件名后缀判断混合模式：
/// `_sc.png` 滤色、`_ml.png` 正片叠底、`_ad.png` 加法。
pub fn sprite_blend(name: &str) -> SpriteBlend {
    let base = crate::image_fx::base_name(name);
    let len = base.len();
    if len < 7 || !base.is_char_boundary(len - 7) {
        return SpriteBlend::Normal;
    }
    let tail = &base[len - 7..];
    if tail.eq_ignore_ascii_case("_sc.png") {
        SpriteBlend::Screen
    } else if tail.eq_ignore_ascii_case("_ml.png") {
        SpriteBlend::Multiply
    } else if tail.eq_ignore_ascii_case("_ad.png") {
        SpriteBlend::Additive
    } else {
        SpriteBlend::Normal
    }
}
/// 舞台之外的面板、文字和叠加层不参与过渡。
#[derive(Clone)]
pub struct StageFade {
    pub old: std::ops::Range<usize>,
    pub new: std::ops::Range<usize>,
    pub kind: i64,
    pub progress: u32,
}
#[derive(Clone)]
pub struct FrameDraw {
    pub sprites: Vec<SpriteDraw>,
    pub glyphs: Vec<GlyphQuad>,
    pub sprites2: Vec<SpriteDraw>,
    pub glyphs2: Vec<GlyphQuad>,
    pub effects: Vec<EffectSpriteDraw>,
    pub movie: Option<MovieFrame>,
    pub layer_movies: Vec<(String, MovieFrame)>,
    /// 整屏绕画面中心的旋转角（弧度），用于 `.shakeScreen O`。
    pub rotation: f32,
    pub stage_fade: Option<StageFade>,
    pub fg_rotation: Option<(std::ops::Range<usize>, crate::stage_fx::FgRotation)>,
}
#[derive(Clone)]
pub struct SpriteDraw {
    pub image: String,
    pub rect: [f32; 4],
    pub uv: [f32; 4],
    pub color: [f32; 4],
}
impl SpriteDraw {
    pub fn full_sized(image: impl Into<String>, w: f32, h: f32) -> Self {
        SpriteDraw {
            image: image.into(),
            rect: [0.0, 0.0, w, h],
            uv: [0.0, 0.0, 1.0, 1.0],
            color: [1.0; 4],
        }
    }
    pub fn full(image: impl Into<String>) -> Self {
        Self::full_sized(image, 1024.0, 640.0)
    }
}
#[derive(Clone)]
pub struct EffectSpriteDraw {
    pub image: String,
    pub x: i32,
    pub y: i32,
    pub alpha: u16,
}
#[derive(Clone)]
pub struct MaskTransitionDraw {
    pub mask: String,
    pub rect: [f32; 4],
}
/// 宿主控件位图（预乘 alpha 的 RGBA8）。`id` 相同视为内容相同。
pub struct OverlayBitmap {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
/// 画在游戏画面之上的一层，`rect` 是物理像素 x/y/w/h，可落在黑边里。
#[derive(Clone)]
pub struct OverlayLayer {
    pub bitmap: Arc<OverlayBitmap>,
    pub rect: [f32; 4],
    pub alpha: f32,
}

impl StageFade {
    /// 返回舞台缩放过渡的归一化宽高，与默认渲染器使用同一条曲线。
    pub fn extent(&self, width: f32, height: f32) -> [f32; 2] {
        let [_, _, x, y] = crate::transition::params(self.kind, self.progress, width, height);
        [x, y]
    }
}
