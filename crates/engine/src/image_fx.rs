//! `.HSVfilter` / `.overlay` / `.screen` 的图层烘焙。
//!
//! 依据 ef - the first tale 的 exe：三条指令只改保存的参数（并预载渐变图），真正生效是在
//! `.stage` 载入图层时把效果烘焙进图片（0x504260）。处理顺序固定为 HSV（0x51f430）→
//! overlay（0x5202c0）→ screen（0x51ff70）；前景只套 overlay/screen 的前景值、不做 HSV，
//! 背景（含事件 CG）套背景值，立绘套立绘值。
//!
//! 实现方式：舞台层的图名在 `.stage` 时换成带参数的派生名（[`decorate`]），
//! [`FxResourceStore`] 收到派生名时取原图按原程序公式在 CPU 上算一遍并缓存。这样转场时旧画面
//! 保持旧效果、读档重建舞台也能得到同样的图，渲染端不需要知道滤镜的存在。
use crate::resource::{ResourceGroup, ResourceState, ResourceStore};
use crate::vfs::Image;
use eden_formats::script::ScriptIr;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// 派生图名里分隔原图名与滤镜参数的字符；正常资源名里不会出现。
const MARK: char = '\u{1}';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    Foreground,
    Background,
    Stand,
}

/// 一张舞台图层要烘焙的滤镜。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerFx {
    pub kind: LayerKind,
    /// `.HSVfilter` 的 S、V（H 被原程序忽略，见 [`apply_hsv`]）。
    pub sat: i32,
    pub val: i32,
    pub overlay: String,
    pub screen: String,
}

impl LayerFx {
    fn is_identity(&self) -> bool {
        self.overlay.is_empty()
            && self.screen.is_empty()
            && (self.kind == LayerKind::Foreground || (self.sat == 0 && self.val == 0))
    }
    fn encode(&self) -> String {
        let k = match self.kind {
            LayerKind::Foreground => 'F',
            LayerKind::Background => 'B',
            LayerKind::Stand => 'S',
        };
        format!(
            "{k}|{}|{}|{}|{}",
            self.sat, self.val, self.overlay, self.screen
        )
    }
    fn decode(spec: &str) -> Option<Self> {
        let mut it = spec.split('|');
        let kind = match it.next()? {
            "F" => LayerKind::Foreground,
            "B" => LayerKind::Background,
            "S" => LayerKind::Stand,
            _ => return None,
        };
        let sat = it.next()?.parse().ok()?;
        let val = it.next()?.parse().ok()?;
        let overlay = it.next()?.to_owned();
        let screen = it.next()?.to_owned();
        Some(LayerFx {
            kind,
            sat,
            val,
            overlay,
            screen,
        })
    }
}

/// 有滤镜时返回派生图名，没有就原样返回。
pub fn decorate(base: &str, fx: &LayerFx) -> String {
    if base.is_empty() || fx.is_identity() {
        base.to_owned()
    } else {
        format!("{base}{MARK}{}", fx.encode())
    }
}

/// 拆出派生图名里的原图名与滤镜。
pub fn split(name: &str) -> Option<(&str, LayerFx)> {
    let (base, spec) = name.split_once(MARK)?;
    Some((base, LayerFx::decode(spec)?))
}

/// 派生图名对应的原图名（普通图名原样返回）。
pub fn base_name(name: &str) -> &str {
    name.split_once(MARK).map_or(name, |(base, _)| base)
}

/// HSV（0x51f430，16.16 定点）。原程序只接收 S、V：H 无论多少都不起作用。
/// 系数用 32 位整数乘法计算，与原程序一样在 S 很低时会回绕。
pub fn apply_hsv(rgba: &mut [u8], sat: i32, val: i32) {
    if sat == 0 && val == 0 {
        return;
    }
    let s = sat.clamp(-100, 100) + 100;
    let k = (s << 16) / 100;
    let a = 0x10000 - k;
    let vv = val.clamp(-100, 100) << 8;
    let wr = a.wrapping_mul(0x4c8b) >> 16;
    let wg = a.wrapping_mul(0x9646) >> 16;
    let wb = a.wrapping_mul(0x1d2f) >> 16;
    let (cr, cg, cb) = (wr + vv, wg + vv, wb + vv);
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let (r, g, b) = (px[0] as i32, px[1] as i32, px[2] as i32);
        let base = r
            .wrapping_mul(cr)
            .wrapping_add(g.wrapping_mul(cg))
            .wrapping_add(b.wrapping_mul(cb));
        px[0] = ((base.wrapping_add(r.wrapping_mul(k))) >> 16).clamp(0, 255) as u8;
        px[1] = ((base.wrapping_add(g.wrapping_mul(k))) >> 16).clamp(0, 255) as u8;
        px[2] = ((base.wrapping_add(b.wrapping_mul(k))) >> 16).clamp(0, 255) as u8;
    }
}

/// 渐变素材（`sc_*.png` / `or_*.png`，1 像素宽）按扫描线取色。渐变比图层矮时，原程序先建一张
/// 与图层等高的临时渐变，上方用渐变第 (0,0) 像素补齐。取色按底端对齐：图层最后一行对应渐变
/// 最后一行；立绘再减去底边裁切量。原程序对 600 高以内的图正是这样取的；更高的图
/// （800x1200 的竖长背景配 `_1200p` 渐变）字面公式会越界，素材另配了 611/621/1201 高的渐变，
/// 说明本意就是底端对齐，这里统一按底端对齐处理。
struct Gradient<'a> {
    img: &'a Image,
}

impl Gradient<'_> {
    fn pixel(&self, row: i64) -> [u8; 3] {
        let h = self.img.h as i64;
        let w = self.img.w as usize;
        let row = row.clamp(0, h - 1) as usize;
        let i = row * w * 4;
        [self.img.rgba[i], self.img.rgba[i + 1], self.img.rgba[i + 2]]
    }
    /// 图层第 `r` 行（共 `h` 行，底边裁切 `ob`）对应的渐变颜色。
    fn row_color(&self, r: i64, h: i64, ob: i64) -> [u8; 3] {
        let t = self.img.h as i64;
        let tmp_h = t.max(h);
        let pad = tmp_h - t;
        let g = tmp_h - h - ob + r;
        if g < pad {
            self.pixel(0)
        } else {
            self.pixel(g - pad)
        }
    }
}

fn blend_rows(img: &mut Image, grad: &Image, ob: i64, f: impl Fn(u8, u8) -> u8) {
    if grad.w == 0 || grad.h == 0 {
        return;
    }
    let gradient = Gradient { img: grad };
    let (w, h) = (img.w as usize, img.h as usize);
    let dens = img.h as f32 / img.logical_h.max(1.0);
    let logical_h = img.logical_h.round() as i64;
    for y in 0..h {
        let r = (y as f32 / dens.max(0.01)) as i64;
        let c = gradient.row_color(r, logical_h, ob);
        let row = &mut img.rgba[y * w * 4..(y + 1) * w * 4];
        for px in row.chunks_exact_mut(4) {
            if px[3] == 0 {
                continue;
            }
            px[0] = f(c[0], px[0]);
            px[1] = f(c[1], px[1]);
            px[2] = f(c[2], px[2]);
        }
    }
}

/// screen 混合（0x51ff70）：`255 - ((255-s)*(255-d) >> 8) - 1`。
pub fn screen_channel(s: u8, d: u8) -> u8 {
    let v = 255 - (((255 - s as i32) * (255 - d as i32)) >> 8) - 1;
    v.clamp(0, 255) as u8
}

/// overlay 混合（0x5202c0）。
pub fn overlay_channel(s: u8, d: u8) -> u8 {
    let (s, d) = (s as i32, d as i32);
    if d < 128 {
        let v = ((s * d + 255) >> 8) & 0xff;
        (2 * v).min(255) as u8
    } else {
        let v = (((255 - s) * (255 - d) + 255) >> 8) & 0xff;
        (255 - (2 * v).min(255)) as u8
    }
}

/// 按原程序顺序烘焙一张图层。`gradient` 取渐变素材，缺图时跳过对应一步。
pub fn bake(
    base: &Image,
    fx: &LayerFx,
    mut gradient: impl FnMut(&str) -> Option<Rc<Image>>,
) -> Image {
    let mut img = base.clone();
    if fx.kind != LayerKind::Foreground {
        apply_hsv(&mut img.rgba, fx.sat, fx.val);
    }
    let ob = if fx.kind == LayerKind::Stand {
        base.offsets[3] as i64
    } else {
        0
    };
    if !fx.overlay.is_empty() {
        if let Some(g) = gradient(&fx.overlay) {
            blend_rows(&mut img, &g, ob, overlay_channel);
        }
    }
    if !fx.screen.is_empty() {
        if let Some(g) = gradient(&fx.screen) {
            blend_rows(&mut img, &g, ob, screen_channel);
        }
    }
    img
}

/// 处理派生图名的资源包装层，其余请求原样转给内层。
pub struct FxResourceStore {
    inner: Rc<dyn ResourceStore>,
    cache: RefCell<FxCache>,
}

#[derive(Default)]
struct FxCache {
    images: HashMap<String, (Rc<Image>, u64)>,
    clock: u64,
    bytes: usize,
}

/// 派生图缓存上限（字节）。一屏通常只有几张派生图，超出时丢弃最久没用的。
const CACHE_LIMIT: usize = 160 << 20;

impl FxResourceStore {
    pub fn new(inner: Rc<dyn ResourceStore>) -> Self {
        Self {
            inner,
            cache: RefCell::new(FxCache::default()),
        }
    }
}

impl ResourceStore for FxResourceStore {
    fn request_bytes(&self, group: ResourceGroup, name: &str) -> ResourceState<Rc<[u8]>> {
        self.inner.request_bytes(group, name)
    }
    fn request_image(&self, name: &str) -> ResourceState<Rc<Image>> {
        let Some((base, fx)) = split(name) else {
            return self.inner.request_image(name);
        };
        {
            let mut cache = self.cache.borrow_mut();
            cache.clock += 1;
            let clock = cache.clock;
            if let Some((img, used)) = cache.images.get_mut(name) {
                *used = clock;
                return ResourceState::Ready(Rc::clone(img));
            }
        }
        let src = match self.inner.request_image(base) {
            ResourceState::Ready(img) => img,
            other => return other,
        };
        let mut pending = false;
        for g in [&fx.overlay, &fx.screen] {
            if !g.is_empty() && matches!(self.inner.request_image(g), ResourceState::Pending) {
                pending = true;
            }
        }
        if pending {
            return ResourceState::Pending;
        }
        let img = Rc::new(bake(&src, &fx, |g| self.inner.request_image(g).ready()));
        let mut cache = self.cache.borrow_mut();
        let clock = cache.clock;
        cache.bytes += img.rgba.len();
        cache
            .images
            .insert(name.to_owned(), (Rc::clone(&img), clock));
        while cache.bytes > CACHE_LIMIT && cache.images.len() > 1 {
            let Some(oldest) = cache
                .images
                .iter()
                .filter(|(k, _)| k.as_str() != name)
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some((old, _)) = cache.images.remove(&oldest) {
                cache.bytes -= old.rgba.len();
            }
        }
        ResourceState::Ready(img)
    }
    fn script(&self, name: &str) -> Option<Rc<ScriptIr>> {
        self.inner.script(name)
    }
    fn pump(&self) {
        self.inner.pump();
    }
    fn invalidate_image(&self, name: &str) {
        let base = base_name(name).to_owned();
        self.inner.invalidate_image(&base);
        let mut cache = self.cache.borrow_mut();
        let stale: Vec<String> = cache
            .images
            .keys()
            .filter(|k| {
                base_name(k) == base
                    || split(k).is_some_and(|(_, fx)| fx.overlay == base || fx.screen == base)
            })
            .cloned()
            .collect();
        for key in stale {
            if let Some((old, _)) = cache.images.remove(&key) {
                cache.bytes -= old.rgba.len();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(w: u32, h: u32, px: [u8; 4]) -> Image {
        Image {
            w,
            h,
            logical_w: w as f32,
            logical_h: h as f32,
            offsets: [0; 4],
            rgba: px.repeat((w * h) as usize),
        }
    }

    #[test]
    fn decorated_names_round_trip_and_identity_keeps_the_name() {
        let fx = LayerFx {
            kind: LayerKind::Stand,
            sat: 5,
            val: -5,
            overlay: "or_a.png".into(),
            screen: String::new(),
        };
        let name = decorate("st_a.png", &fx);
        assert_ne!(name, "st_a.png");
        assert_eq!(split(&name), Some(("st_a.png", fx)));
        assert_eq!(base_name(&name), "st_a.png");
        let plain = LayerFx {
            kind: LayerKind::Foreground,
            sat: 9,
            val: 9,
            overlay: String::new(),
            screen: String::new(),
        };
        assert_eq!(decorate("fg.png", &plain), "fg.png");
    }

    #[test]
    fn hsv_matches_fixed_point_formula() {
        // S=0,V=-8：k=65536，a=0，各通道减去 (R+G+B)*8/256。
        let mut px = vec![100, 50, 25, 255, 9, 9, 9, 0];
        apply_hsv(&mut px, 0, -8);
        let dec = (100 + 50 + 25) * (-8 << 8) >> 16;
        assert_eq!(
            &px[..4],
            &[(100 + dec) as u8, (50 + dec) as u8, (25 + dec) as u8, 255]
        );
        assert_eq!(&px[4..], &[9, 9, 9, 0], "透明像素不处理");
        // S=-100：完全去饱和后三通道相等。
        let mut gray = vec![200, 40, 10, 255];
        apply_hsv(&mut gray, -100, 0);
        assert!(
            gray[0].abs_diff(gray[1]) <= 1 && gray[1].abs_diff(gray[2]) <= 1,
            "{gray:?}"
        );
        // 只有 H 时原程序等于没做。
        let mut same = vec![1, 2, 3, 255];
        apply_hsv(&mut same, 0, 0);
        assert_eq!(same, vec![1, 2, 3, 255]);
    }

    #[test]
    fn screen_and_overlay_channels_follow_original_integer_math() {
        assert_eq!(screen_channel(0, 0), 0);
        assert_eq!(screen_channel(255, 10), 254);
        assert_eq!(screen_channel(128, 128), 191);
        assert_eq!(overlay_channel(255, 0), 0);
        assert_eq!(
            overlay_channel(128, 64),
            (2 * ((128 * 64 + 255) >> 8)) as u8
        );
        assert_eq!(
            overlay_channel(128, 200),
            255 - (2 * ((127 * 55 + 255) >> 8)).min(255) as u8
        );
    }

    #[test]
    fn gradient_rows_are_bottom_aligned_and_padded_with_first_pixel() {
        // 1x4 渐变：第 0 行白色标记，其后 10/20/30。
        let mut grad = image(1, 4, [0, 0, 0, 255]);
        for (row, v) in [255u8, 10, 20, 30].into_iter().enumerate() {
            grad.rgba[row * 4..row * 4 + 3].copy_from_slice(&[v, v, v]);
        }
        let g = Gradient { img: &grad };
        // 3 行图层：取渐变第 1..=3 行，跳过标记行。
        assert_eq!([0, 1, 2].map(|r| g.row_color(r, 3, 0)[0]), [10, 20, 30]);
        // 5 行图层：上方一行用 (0,0) 补齐。
        assert_eq!([0, 1, 4].map(|r| g.row_color(r, 5, 0)[0]), [255, 255, 30]);
        // 立绘底边裁切 1 行：整体上移一行。
        assert_eq!([0, 1].map(|r| g.row_color(r, 2, 1)[0]), [10, 20]);
    }

    #[test]
    fn bake_skips_hsv_for_foreground_and_applies_overlay_then_screen() {
        let base = image(2, 2, [100, 100, 100, 255]);
        let mut grad = image(1, 3, [128, 128, 128, 255]);
        grad.rgba[..3].copy_from_slice(&[255, 255, 255]);
        let lookup = |_: &str| Some(Rc::new(grad.clone()));
        let fg = LayerFx {
            kind: LayerKind::Foreground,
            sat: 0,
            val: -50,
            overlay: String::new(),
            screen: "sc.png".into(),
        };
        let out = bake(&base, &fg, lookup);
        assert_eq!(out.rgba[0], screen_channel(128, 100));
        let bg = LayerFx {
            kind: LayerKind::Background,
            sat: 0,
            val: 0,
            overlay: "or.png".into(),
            screen: "sc.png".into(),
        };
        let out = bake(&base, &bg, lookup);
        assert_eq!(out.rgba[0], screen_channel(128, overlay_channel(128, 100)));
    }
}
