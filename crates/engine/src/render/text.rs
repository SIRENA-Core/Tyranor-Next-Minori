use crate::font::GlyphAtlas;
use crate::render::Viewport;
use eden_vm::text::LineBreaker;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphQuad {
    pub atlas: [u32; 4],
    pub rect: [f32; 4],
    pub color: [f32; 4],
}
pub const SHADOW_ALPHA: f32 = 0xBF as f32 / 255.0;
pub const SHADOW_OFFSET: f32 = 2.0;
pub const TEXT_SHADOW: bool = true;
#[derive(Debug, Clone, Copy)]
pub struct TextBox {
    pub ox: f32,
    pub oy: f32,
    pub rect: [f32; 4],
}
pub const MSG_BOX_PANEL1: TextBox = TextBox {
    ox: 0.0,
    oy: 457.0,
    rect: [104.0, 39.0, 918.0, 183.0],
};
pub const NAME_BOX_PANEL1: TextBox = TextBox {
    ox: 0.0,
    oy: 457.0,
    rect: [104.0, 39.0, 918.0, 167.0],
};
pub const MSG_BOX_BAR: TextBox = TextBox {
    ox: 0.0,
    oy: 565.0,
    rect: [116.0, 5.0, 996.0, 85.0],
};
pub const NAME_BOX_BAR: TextBox = TextBox {
    ox: 0.0,
    oy: 565.0,
    rect: [28.0, 5.0, 116.0, 85.0],
};
pub const MSG_BOX_FULL: TextBox = TextBox {
    ox: 0.0,
    oy: 0.0,
    rect: [182.0, 32.0, 930.0, 608.0],
};
pub const NAME_BOX_FULL: TextBox = TextBox {
    ox: 0.0,
    oy: 0.0,
    rect: [94.0, 32.0, 182.0, 608.0],
};
pub const MSG_BOX_FULL2: TextBox = TextBox {
    ox: 0.0,
    oy: 0.0,
    rect: [138.0, 32.0, 886.0, 608.0],
};
pub const MSG_BOX_HD: TextBox = TextBox {
    ox: 0.0,
    oy: 478.0,
    rect: [116.0, 72.0, 1164.0, 232.0],
};
pub const NAME_BOX_HD: TextBox = TextBox {
    ox: 0.0,
    oy: 478.0,
    rect: [116.0, 24.0, 1164.0, 68.0],
};
pub const MSG_BOX_HD_FULL: TextBox = TextBox {
    ox: 0.0,
    oy: 0.0,
    rect: [160.0, 48.0, 1120.0, 672.0],
};
pub const NAME_BOX_HD_FULL: TextBox = TextBox {
    ox: 0.0,
    oy: 0.0,
    rect: [60.0, 48.0, 160.0, 672.0],
};
#[derive(Debug, Clone, PartialEq)]
struct BaseTok {
    c: char,
    ruby: Option<String>,
}
// 宿主文本仅承认实际换行，不解析脚本、停顿或注音。
fn literal_tokens(text: &str) -> Vec<Vec<BaseTok>> {
    text.split('\n')
        .map(|line| line.chars().map(|c| BaseTok { c, ruby: None }).collect())
        .collect()
}

#[test]
fn host_text_preserves_markup() {
    let text = r"￥n{ruby}\x{test}\w";
    let tokens = literal_tokens(&format!("{text}\nB"));
    assert_eq!(tokens.len(), 2);
    assert_eq!(tokens[0].iter().map(|t| t.c).collect::<String>(), text);
    assert!(tokens[0].iter().all(|t| t.ruby.is_none()));
}

fn body_tokens(body: &str) -> Vec<Vec<BaseTok>> {
    let mut out: Vec<Vec<BaseTok>> = vec![Vec::new()];
    let clean;
    let body = if body.contains(r"\x{") || body.contains("￥x{") {
        clean = eden_formats::script::split_inline(body).0;
        &clean
    } else { body };
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' || c == '￥' {
            if let Some(&ctrl) = chars.peek() {
                match ctrl {
                    'n' | 'N' => {
                        chars.next();
                        out.push(Vec::new());
                        continue;
                    }
                    'v' | 'a' | 'p' | 'w' | 'x' => {
                        chars.next();
                        continue;
                    }
                    _ => {}
                }
            }
        }
        if c == '{' {
            let mut ruby = String::new();
            for rc in chars.by_ref() {
                if rc == '}' {
                    break;
                }
                ruby.push(rc);
            }
            if let Some(last) = out.last_mut().unwrap().last_mut() {
                if last.ruby.is_none() {
                    last.ruby = Some(ruby);
                }
            }
            continue;
        }
        out.last_mut().unwrap().push(BaseTok { c, ruby: None });
    }
    out
}
pub fn layout(
    atlas: &mut GlyphAtlas,
    vp: &Viewport,
    text: &str,
    box_: &TextBox,
    size: f32,
    ruby_size: f32,
    color: [f32; 4],
) -> TextOut {
    layout_ex(atlas, vp, text, box_, size, ruby_size, color, TEXT_SHADOW, 0, None)
}
#[allow(clippy::too_many_arguments)]
pub fn layout_ex(
    atlas: &mut GlyphAtlas,
    vp: &Viewport,
    text: &str,
    box_: &TextBox,
    size: f32,
    ruby_size: f32,
    color: [f32; 4],
    shadow: bool,
    first_line: usize,
    reveal: Option<usize>,
) -> TextOut {
    layout_inner(atlas, vp, text, box_, size, ruby_size, color, shadow, first_line, reveal, true, false)
}
/// 姓名框：只排一行，不按框宽自动折行。
/// 窄的姓名框（字幕条、竖排模式）按正文的折行余量只放得下两个字，
/// 三个字的名字（含全角空格对齐的“優　子”）会被拆成两行。
#[allow(clippy::too_many_arguments)]
pub fn layout_name(
    atlas: &mut GlyphAtlas,
    vp: &Viewport,
    text: &str,
    box_: &TextBox,
    size: f32,
    ruby_size: f32,
    color: [f32; 4],
    shadow: bool,
) -> TextOut {
    layout_inner(atlas, vp, text, box_, size, ruby_size, color, shadow, 0, None, false, false)
}
/// 不折行时右边界取无穷远，整段排在一行。
fn line_breaker(box_: &TextBox, size: f32, shadow: bool, wrap: bool) -> LineBreaker {
    let [left, _, right, _] = box_.rect;
    LineBreaker::new(left, if wrap { right } else { f32::INFINITY }, size, shadow, true)
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_inner(
    atlas: &mut GlyphAtlas,
    vp: &Viewport,
    text: &str,
    box_: &TextBox,
    size: f32,
    ruby_size: f32,
    color: [f32; 4],
    shadow: bool,
    first_line: usize,
    reveal: Option<usize>,
    wrap: bool,
    literal: bool,
) -> TextOut {
    let segments = if literal { literal_tokens(text) } else { body_tokens(text) };
    let [_, top, right, _bottom] = box_.rect;
    let mut width_map = std::collections::HashMap::new();
    for t in segments.iter().flatten() {
        width_map
            .entry(t.c)
            .or_insert_with(|| atlas.advance_logical(t.c, size, vp.scale));
    }
    let mut breaker = line_breaker(box_, size, shadow, wrap);
    for (si, seg) in segments.iter().enumerate() {
        if si > 0 {
            breaker.push_break();
        }
        for t in seg {
            let w = width_map.get(&t.c).copied().unwrap_or(0.0);
            breaker.push_char(t.c, w);
        }
    }
    let lines = breaker.finish();
    let scale = vp.scale.max(1e-6);
    let ascent = atlas.ascent_logical(size, scale).round();
    let ruby_ascent = atlas.ascent_logical(ruby_size, scale).round();
    let line_height = size + ruby_size - 1.0;
    let ruby_span = ((size + 3.0) / 4.0).floor() * 4.0;
    let flat: Vec<&BaseTok> = segments.iter().flatten().collect();
    let mut tok_iter = flat.into_iter();
    let mut quads = Vec::new();
    let mut drawn = 0usize;
    let mut cursor: Option<(f32, f32)> = None;
    'outer: for (li, line) in lines.iter().enumerate() {
        let line_top = box_.oy + top + (li + first_line) as f32 * line_height;
        let baseline = line_top + ruby_size + ascent;
        let mut pen = box_.ox + line.start_x;
        for c in line.text.chars() {
            let mut ruby = None;
            if let Some(t) = tok_iter.next() {
                debug_assert_eq!(t.c, c, "折行序列与基元序列错位");
                ruby = t.ruby.clone();
            }
            let slot = atlas.glyph(c, size, scale);
            let adv = if slot.advance > 0.0 {
                slot.advance
            } else if c.is_ascii() {
                size * 0.5
            } else {
                size
            };
            let extra = if shadow && c != '￥' && c != '№' {
                SHADOW_OFFSET
            } else {
                0.0
            };
            if let Some(n) = reveal {
                if drawn >= n {
                    continue;
                }
            }
            if slot.px_glyph_w > 0 && slot.px_glyph_h > 0 {
                let gx = pen + slot.xoff;
                let gw = slot.px_glyph_w as f32 / scale;
                let gh = slot.px_glyph_h as f32 / scale;
                let gy = baseline - (slot.yoff + gh);
                if shadow {
                    quads
                        .push(GlyphQuad {
                            atlas: [
                                slot.x + 1,
                                slot.y + 1,
                                slot.px_glyph_w,
                                slot.px_glyph_h,
                            ],
                            rect: [gx + SHADOW_OFFSET, gy + SHADOW_OFFSET, gw, gh],
                            color: [0.0, 0.0, 0.0, SHADOW_ALPHA],
                        });
                }
                quads
                    .push(GlyphQuad {
                        atlas: [
                            slot.x + 1,
                            slot.y + 1,
                            slot.px_glyph_w,
                            slot.px_glyph_h,
                        ],
                        rect: [gx, gy, gw, gh],
                        color,
                    });
            }
            if let Some(r) = ruby {
                let est: f32 = r
                    .chars()
                    .map(|rc| if rc.is_ascii() { 0.5 } else { 1.0 })
                    .sum::<f32>() * ruby_size;
                let local_x = pen - box_.ox;
                let mut off = (ruby_span - est) * 0.5;
                if local_x + off < 0.0 {
                    off = 0.0;
                }
                let limit = right - est - local_x;
                if off > limit {
                    off = limit;
                }
                let rbaseline = line_top + ruby_ascent;
                let mut rpen = local_x + off + box_.ox;
                for rc in r.chars() {
                    let rs = atlas.glyph(rc, ruby_size, scale);
                    if rs.px_glyph_w > 0 && rs.px_glyph_h > 0 {
                        let rw = rs.px_glyph_w as f32 / scale;
                        let rh = rs.px_glyph_h as f32 / scale;
                        let (rx, ry) = (rpen + rs.xoff, rbaseline - (rs.yoff + rh));
                        if shadow {
                            quads
                                .push(GlyphQuad {
                                    atlas: [rs.x + 1, rs.y + 1, rs.px_glyph_w, rs.px_glyph_h],
                                    rect: [rx + SHADOW_OFFSET, ry + SHADOW_OFFSET, rw, rh],
                                    color: [0.0, 0.0, 0.0, SHADOW_ALPHA],
                                });
                        }
                        quads
                            .push(GlyphQuad {
                                atlas: [rs.x + 1, rs.y + 1, rs.px_glyph_w, rs.px_glyph_h],
                                rect: [rx, ry, rw, rh],
                                color,
                            });
                    }
                    rpen += if rc.is_ascii() { ruby_size * 0.5 } else { ruby_size };
                }
            }
            cursor = Some((pen + adv + extra, line_top));
            drawn += 1;
            if reveal.is_some_and(|n| drawn >= n) {
                break 'outer;
            }
            pen += adv + extra;
        }
    }
    TextOut { quads, cursor }
}
#[derive(Debug, Clone, Default)]
pub struct TextOut {
    pub quads: Vec<GlyphQuad>,
    pub cursor: Option<(f32, f32)>,
}
pub fn visible_chars(text: &str) -> usize {
    body_tokens(text).iter().map(|s| s.len()).sum()
}
/// 去掉控制符和注音后的正文，换行折成空格。
pub fn plain_text(text: &str) -> String {
    body_tokens(text)
        .iter()
        .map(|seg| seg.iter().map(|t| t.c).collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause { Click, Delay(u8), Voice }

pub fn pause_points(text: &str) -> Vec<(usize, Pause)> {
    let mut out = Vec::new();
    let mut chars = text.char_indices();
    while let Some((i,c)) = chars.next() {
        if !matches!(c, '\\' | '￥') { continue; }
        let pause = match chars.next() {
            Some((_, 'p')) => Pause::Click,
            Some((_, 'w')) => Pause::Delay(10),
            Some((_, 'v')) => Pause::Voice,
            _ => continue,
        };
        out.push((visible_chars(&text[..i]), pause));
    }
    out
}
pub fn layout_fixed(
    atlas: &mut GlyphAtlas,
    vp: &Viewport,
    text: &str,
    _box_: &TextBox,
    size: f32,
    color: [f32; 4],
) -> TextOut {
    layout(atlas, vp, text, &MSG_BOX_PANEL1, size, 10.0, color)
}
pub fn speaker_display_for_panel(speaker: &str, panel_mode: i64) -> Option<String> {
    if panel_mode == 4 {
        return None;
    }
    if let Some(rest) = speaker.strip_prefix('@') {
        let _ = rest;
        if panel_mode == 1 {
            Some("【？？？】".to_string())
        } else {
            Some("？？？".to_string())
        }
    } else if speaker.starts_with('#') || speaker.is_empty() {
        None
    } else if panel_mode == 1 {
        Some(format!("【{speaker}】"))
    } else {
        Some(speaker.to_string())
    }
}
pub fn speaker_display(speaker: &str) -> Option<String> {
    speaker_display_for_panel(speaker, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::classic_message_boxes;

    fn line_count(box_: &TextBox, text: &str, wrap: bool) -> usize {
        let size = 22.0;
        let mut breaker = line_breaker(box_, size, true, wrap);
        for c in text.chars() {
            breaker.push_char(c, size);
        }
        breaker.finish().len()
    }

    #[test]
    fn three_cell_names_stay_on_one_line_in_narrow_name_boxes() {
        // 800x600 字幕条（panel 3）的姓名框只有 78 像素宽。
        let (_, name_box) = classic_message_boxes(3, 75.0);
        let name_box = name_box.expect("panel 3 有姓名框");
        assert_eq!(line_count(&name_box, "優\u{3000}子", true), 2, "正文折行规则下会被拆开");
        assert_eq!(line_count(&name_box, "優\u{3000}子", false), 1);
        assert_eq!(line_count(&name_box, "\u{3000}夕\u{3000}", false), 1);
    }
}
