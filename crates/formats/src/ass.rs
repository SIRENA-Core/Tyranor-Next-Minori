//! SubStation Alpha (`.ass` / ASS v4+) 影片字幕解析与时间轴求值。
//!
//! 只做两件事：
//! 1. 把 `.ass` 文本解析成 [`AssSubtitle`] / [`AssCue`]；
//! 2. 按播放位置查询当前生效的字幕（[`AssSubtitle::active_cues`]）。
//!
//! 设计约束：
//! - 只依赖 `std` 与 `encoding_rs`，不引入正则或外部解析库。
//! - 只求值「渲染必需」的少量覆盖标签（`\an`、`\pos`、`\c`/`\1c`、`\fs`、`\p`），
//!   其余标签（`\fad`、`\move`、`\k`、`\clip` 等）在解析阶段整体剥离。
//! - 任何畸形输入都安全跳过，绝不 panic；未知行、未知列、未知标签一律忽略。
//!
//! 文本编码：UTF-8（自动去 BOM）、UTF-16LE/BE（必须带 BOM）、其余按 GBK 解码。

use encoding_rs::GBK;

/// PlayResX 缺省值（缺失或非法时使用）。
const DEFAULT_PLAY_RES_X: f32 = 1280.0;
/// PlayResY 缺省值（缺失或非法时使用）。
const DEFAULT_PLAY_RES_Y: f32 = 720.0;

/// 没有 `[V4+ Styles]` 的 `Format:` 行时使用的兜底列名。
const DEFAULT_STYLE_COLUMNS: [&str; 23] = [
    "name",
    "fontname",
    "fontsize",
    "primarycolour",
    "secondarycolour",
    "outlinecolour",
    "backcolour",
    "bold",
    "italic",
    "underline",
    "strikeout",
    "scalex",
    "scaley",
    "spacing",
    "angle",
    "borderstyle",
    "outline",
    "shadow",
    "alignment",
    "marginl",
    "marginr",
    "marginv",
    "encoding",
];

/// 没有 `[Events]` 的 `Format:` 行时使用的兜底列名。
const DEFAULT_EVENT_COLUMNS: [&str; 10] = [
    "layer", "start", "end", "style", "name", "marginl", "marginr", "marginv", "effect", "text",
];

/// ASS 的对齐方式（`Alignment` / `\an` 的 1..=9）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssAlignment {
    BottomLeft = 1,
    BottomCenter = 2,
    BottomRight = 3,
    MiddleLeft = 4,
    MiddleCenter = 5,
    MiddleRight = 6,
    TopLeft = 7,
    TopCenter = 8,
    TopRight = 9,
}

impl AssAlignment {
    /// 从 ASS 的 1..=9 取值映射；越界或非法值退回 `BottomCenter`（ASS 默认）。
    pub fn from_code(code: i32) -> Self {
        match code {
            1 => Self::BottomLeft,
            3 => Self::BottomRight,
            4 => Self::MiddleLeft,
            5 => Self::MiddleCenter,
            6 => Self::MiddleRight,
            7 => Self::TopLeft,
            8 => Self::TopCenter,
            9 => Self::TopRight,
            // 2、非法值、SSA v4 的 10/11（旧式对齐）都退回默认。
            _ => Self::BottomCenter,
        }
    }

    /// 反向映射回 ASS 的 1..=9 数值。
    pub fn code(self) -> i32 {
        self as i32
    }
}

/// 一条字幕事件（`Dialogue:` 行求值结果）。
#[derive(Debug, Clone, PartialEq)]
pub struct AssCue {
    /// 起始时间（毫秒，含）。
    pub start_ms: u64,
    /// 结束时间（毫秒，不含）。
    pub end_ms: u64,
    /// 已剥离覆盖标签、展开 `\N`/`\n`/`\h` 后的纯文本。
    pub text: String,
    /// 对齐方式（style 的 `Alignment` 被 `\an` 覆盖后的结果）。
    pub alignment: AssAlignment,
    /// `\pos(x, y)` 指定的绝对位置（脚本坐标系像素）。
    pub pos: Option<(f32, f32)>,
    /// 字号（style 的 `Fontsize`，可被 `\fs` 覆盖）。
    pub font_size: Option<f32>,
    /// 主色，RGBA 归一化到 `[0.0, 1.0]`；ASS 的 alpha 已反转为「1.0 = 不透明」。
    pub color: [f32; 4],
    /// ASS `Layer` 列（缺省 0），用于同屏叠放顺序。
    pub layer: i32,
}

/// 解析后的整份字幕文件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AssSubtitle {
    /// 脚本坐标系宽度。
    pub play_res_x: f32,
    /// 脚本坐标系高度。
    pub play_res_y: f32,
    /// 所有有效字幕事件，保持文件内顺序。
    pub cues: Vec<AssCue>,
}

impl AssSubtitle {
    /// 从原始字节解析：UTF-8（自动去 BOM）、UTF-16LE/BE（带 BOM），否则按 GBK 解码。
    pub fn parse_bytes(bytes: &[u8]) -> Self {
        Self::parse(&decode_bytes(bytes))
    }

    /// 从已解码文本解析；畸形行安全跳过。
    pub fn parse(text: &str) -> Self {
        let mut parser = Parser::new();
        for line in text.lines() {
            parser.feed_line(line);
        }
        parser.finish()
    }

    /// 返回在 `position_ms` 时刻生效的 cue（`start_ms <= position_ms < end_ms`），
    /// 按 `layer` 升序（升序稳定的同层保持文件顺序）。
    pub fn active_cues(&self, position_ms: u64) -> Vec<&AssCue> {
        let mut active: Vec<&AssCue> = self
            .cues
            .iter()
            .filter(|cue| cue.start_ms <= position_ms && position_ms < cue.end_ms)
            .collect();
        active.sort_by_key(|cue| cue.layer);
        active
    }
}

// ---------------------------------------------------------------- 文本解码

fn decode_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16(&bytes[2..], true);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(&bytes[2..], false);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        // 不是合法 UTF-8：按 GBK（eden* 简体字幕最可能的编码）尽力解码。
        Err(_) => GBK.decode_without_bom_handling(bytes).0.into_owned(),
    }
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        units.push(if little_endian {
            u16::from_le_bytes([pair[0], pair[1]])
        } else {
            u16::from_be_bytes([pair[0], pair[1]])
        });
    }
    String::from_utf16_lossy(&units)
}

// ---------------------------------------------------------------- 表达式求值

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Preamble,
    ScriptInfo,
    Styles,
    Events,
}

/// 样式求值结果（`[V4+ Styles]` 中我们关心的三列）。
#[derive(Debug, Clone, Copy)]
struct StyleDef {
    font_size: Option<f32>,
    color: [f32; 4],
    alignment: AssAlignment,
}

impl Default for StyleDef {
    fn default() -> Self {
        Self {
            font_size: None,
            color: [1.0, 1.0, 1.0, 1.0],
            alignment: AssAlignment::BottomCenter,
        }
    }
}

/// 一行 `Text` 里求出的覆盖项。
#[derive(Debug, Clone, Copy, Default)]
struct TextOverrides {
    alignment: Option<AssAlignment>,
    pos: Option<(f32, f32)>,
    color: Option<[f32; 4]>,
    font_size: Option<f32>,
}

struct Parser {
    section: Section,
    play_res_x: Option<f32>,
    play_res_y: Option<f32>,
    styles: Vec<(String, StyleDef)>,
    style_columns: Vec<String>,
    event_columns: Vec<String>,
    cues: Vec<AssCue>,
}

impl Parser {
    fn new() -> Self {
        Self {
            section: Section::Preamble,
            play_res_x: None,
            play_res_y: None,
            styles: Vec::new(),
            style_columns: default_columns(&DEFAULT_STYLE_COLUMNS),
            event_columns: default_columns(&DEFAULT_EVENT_COLUMNS),
            cues: Vec::new(),
        }
    }

    fn finish(self) -> AssSubtitle {
        AssSubtitle {
            play_res_x: self.play_res_x.unwrap_or(DEFAULT_PLAY_RES_X),
            play_res_y: self.play_res_y.unwrap_or(DEFAULT_PLAY_RES_Y),
            cues: self.cues,
        }
    }

    fn feed_line(&mut self, raw: &str) {
        // 去掉可能的残留 BOM 与行尾 '\r'（`str::lines` 已处理 "\r\n"，这里兜底 '\r'）。
        let line = raw.trim_matches(|c: char| c == '\u{feff}' || c == '\r' || c.is_whitespace());
        if line.is_empty() || line.starts_with(';') {
            return;
        }
        if line.starts_with('[') {
            if let Some(end) = line.find(']') {
                self.section = section_of(&line[1..end]);
            }
            return;
        }
        let Some(colon) = line.find(':') else {
            return;
        };
        let key = line[..colon].trim().to_ascii_lowercase();
        let value = line[colon + 1..].trim();
        match self.section {
            Section::ScriptInfo => match key.as_str() {
                "playresx" => self.play_res_x = parse_dimension(value),
                "playresy" => self.play_res_y = parse_dimension(value),
                _ => {}
            },
            Section::Styles => match key.as_str() {
                "format" => self.style_columns = split_columns(value),
                "style" => self.push_style(value),
                _ => {}
            },
            Section::Events => match key.as_str() {
                "format" => self.event_columns = split_columns(value),
                // `Comment:` / `Picture:` / `Sound:` 等其它事件类型直接忽略。
                "dialogue" => self.push_dialogue(value),
                _ => {}
            },
            Section::Preamble => {}
        }
    }

    fn push_style(&mut self, value: &str) {
        let (name, def) = parse_style_line(&self.style_columns, value);
        if let Some(existing) = self.styles.iter_mut().find(|(n, _)| *n == name) {
            existing.1 = def;
        } else {
            self.styles.push((name, def));
        }
    }

    fn push_dialogue(&mut self, value: &str) {
        let Some((layer, start_ms, end_ms, style_name, raw_text)) =
            parse_dialogue_line(&self.event_columns, value)
        else {
            return;
        };
        // 反向（end < start）或零长度的事件没有可显示的时间区间，视为损坏行丢弃。
        if end_ms <= start_ms {
            return;
        }
        let style = self.lookup_style(&style_name);
        let (text, overrides) = process_text(raw_text, style.color[3]);
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.cues.push(AssCue {
            start_ms,
            end_ms,
            text,
            alignment: overrides.alignment.unwrap_or(style.alignment),
            pos: overrides.pos,
            font_size: overrides.font_size.or(style.font_size),
            color: overrides.color.unwrap_or(style.color),
            layer,
        });
    }

    fn lookup_style(&self, name: &str) -> StyleDef {
        let key = normalize_name(name);
        if key.is_empty() {
            return StyleDef::default();
        }
        self.styles
            .iter()
            .find(|(n, _)| *n == key)
            .map(|(_, def)| *def)
            .unwrap_or_default()
    }
}

// ---------------------------------------------------------------- 行解析

fn section_of(name: &str) -> Section {
    let name = name.trim().to_ascii_lowercase();
    match name.as_str() {
        "script info" => Section::ScriptInfo,
        "events" => Section::Events,
        // 兼容 "[V4+ Styles]"、"[V4 Styles]"、"[Styles]"。
        _ if name.contains("styles") => Section::Styles,
        _ => Section::Preamble,
    }
}

fn default_columns(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn split_columns(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|column| column.trim().to_ascii_lowercase())
        .collect()
}

/// 按列数切分，最后一列保留剩余逗号（`Text` 允许内嵌逗号）。
fn split_fields(value: &str, columns: usize) -> Vec<&str> {
    value.splitn(columns.max(1), ',').collect()
}

fn normalize_name(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

fn parse_style_line(columns: &[String], value: &str) -> (String, StyleDef) {
    let fields = split_fields(value, columns.len());
    let mut name = String::new();
    let mut def = StyleDef::default();
    for (column, field) in columns.iter().zip(fields.iter()) {
        match column.as_str() {
            "name" => name = field.trim().to_string(),
            "fontsize" => def.font_size = parse_dimension(field),
            "primarycolour" | "primarycolor" => {
                if let Some(color) = parse_ass_color(field) {
                    def.color = color;
                }
            }
            "alignment" => {
                if let Ok(code) = field.trim().parse::<f32>() {
                    def.alignment = AssAlignment::from_code(code as i32);
                }
            }
            _ => {}
        }
    }
    let name = normalize_name(&name);
    let name = if name.is_empty() {
        "default".to_string()
    } else {
        name
    };
    (name, def)
}

/// 抽出 `Dialogue:` 行中我们关心的列：(layer, start_ms, end_ms, style, raw_text)。
fn parse_dialogue_line<'a>(
    columns: &[String],
    value: &'a str,
) -> Option<(i32, u64, u64, String, &'a str)> {
    let fields = split_fields(value, columns.len());
    let mut layer = 0i32;
    let mut start_ms: Option<u64> = None;
    let mut end_ms: Option<u64> = None;
    let mut style = String::new();
    for (column, field) in columns.iter().zip(fields.iter()) {
        match column.as_str() {
            "layer" => layer = field.trim().parse::<i32>().unwrap_or(0),
            "start" => start_ms = parse_time_ms(field),
            "end" => end_ms = parse_time_ms(field),
            "style" => style = field.trim().to_string(),
            _ => {}
        }
    }
    let text_index = columns.iter().position(|column| column == "text")?;
    // 严格按 Format 列数切分：行内字段不足时视为损坏行（宁可丢掉也不把错误列当文本）。
    let raw_text = *fields.get(text_index)?;
    Some((layer, start_ms?, end_ms?, style, raw_text))
}

// ---------------------------------------------------------------- 数值解析

fn parse_dimension(value: &str) -> Option<f32> {
    let parsed = value.trim().parse::<f32>().ok()?;
    (parsed.is_finite() && parsed > 0.0).then_some(parsed)
}

/// `H:MM:SS.cc` / `H:MM:SS.ccc`（也容忍逗号作小数分隔符）→ 毫秒。
fn parse_time_ms(value: &str) -> Option<u64> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let parts: Vec<&str> = value.split(':').collect();
    let (hours, minutes, seconds) = match parts.len() {
        3 => (parts[0], parts[1], parts[2]),
        2 => ("0", parts[0], parts[1]),
        _ => return None,
    };
    let hours = parse_unsigned(hours)?;
    let minutes = parse_unsigned(minutes)?;
    let (seconds, fraction) = match seconds.find(|c: char| c == '.' || c == ',') {
        Some(index) => (&seconds[..index], &seconds[index + 1..]),
        None => (seconds, ""),
    };
    let seconds = parse_unsigned(seconds)?;
    let millis = parse_fraction_ms(fraction);
    hours
        .checked_mul(60)?
        .checked_add(minutes)?
        .checked_mul(60)?
        .checked_add(seconds)?
        .checked_mul(1000)?
        .checked_add(millis)
}

fn parse_unsigned(value: &str) -> Option<u64> {
    let digits: String = value.trim().chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 12 {
        return None;
    }
    digits.parse::<u64>().ok()
}

fn parse_fraction_ms(fraction: &str) -> u64 {
    let digits: String = fraction
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let Ok(value) = digits.parse::<u64>() else {
        return 0;
    };
    match digits.len() {
        0 => 0,
        1 => value * 100,
        2 => value * 10,
        3 => value,
        _ => value / 10u64.pow(digits.len() as u32 - 3),
    }
}

/// `&HAABBGGRR&` / `&HBBGGRR&` / 十进制 BGR → `([r, g, b], 可选不透明度)`。
///
/// ASS 的 alpha 字节 `0x00` 表示不透明、`0xFF` 表示全透明，这里直接反转为「1.0 = 不透明」。
fn parse_color(value: &str) -> Option<([f32; 3], Option<f32>)> {
    let trimmed = value.trim();
    let trimmed = trimmed.trim_end_matches('&');
    let trimmed = trimmed.trim_start_matches('&').trim();
    if trimmed.is_empty() {
        return None;
    }
    let is_hex = trimmed.starts_with('h') || trimmed.starts_with('H');
    let digits = if is_hex { &trimmed[1..] } else { trimmed };
    if digits.is_empty() {
        return None;
    }
    let raw = if is_hex {
        u32::from_str_radix(digits, 16).ok()?
    } else {
        digits.parse::<u32>().ok()?
    };
    let blue = ((raw >> 16) & 0xFF) as f32 / 255.0;
    let green = ((raw >> 8) & 0xFF) as f32 / 255.0;
    let red = (raw & 0xFF) as f32 / 255.0;
    let alpha = if is_hex && digits.len() > 6 {
        Some(1.0 - (((raw >> 24) & 0xFF) as f32 / 255.0))
    } else {
        None
    };
    Some(([red, green, blue], alpha))
}

/// 样式列里的完整颜色（缺 alpha 时按不透明处理）。
fn parse_ass_color(value: &str) -> Option<[f32; 4]> {
    let (rgb, alpha) = parse_color(value)?;
    Some([rgb[0], rgb[1], rgb[2], alpha.unwrap_or(1.0)])
}

fn parse_pos(args: &str) -> Option<(f32, f32)> {
    let (x, y) = args.split_once(',')?;
    let x = x.trim().parse::<f32>().ok()?;
    let y = y.trim().parse::<f32>().ok()?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

// ---------------------------------------------------------------- 文本与覆盖标签

/// 剥离 `{...}` 覆盖标签，展开 `\N`/`\n`/`\h`，丢弃矢量绘图坐标。
fn process_text(raw: &str, base_alpha: f32) -> (String, TextOverrides) {
    let mut out = String::with_capacity(raw.len());
    let mut overrides = TextOverrides::default();
    let mut drawing = false;
    let mut chars = raw.chars().peekable();
    while let Some(current) = chars.next() {
        match current {
            '{' => {
                let mut block = String::new();
                for next in chars.by_ref() {
                    if next == '}' {
                        break;
                    }
                    block.push(next);
                }
                apply_override_block(&block, base_alpha, &mut overrides, &mut drawing);
            }
            // 孤立的右花括号：丢弃。
            '}' => {}
            '\\' => match chars.next() {
                Some('N') | Some('n') => {
                    if !drawing {
                        out.push('\n');
                    }
                }
                Some('h') => {
                    if !drawing {
                        out.push(' ');
                    }
                }
                // 其它转义原样保留（ASS 未定义，但比丢字符安全）。
                Some(other) => {
                    if !drawing {
                        out.push('\\');
                        out.push(other);
                    }
                }
                None => {
                    if !drawing {
                        out.push('\\');
                    }
                }
            },
            _ => {
                if !drawing {
                    out.push(current);
                }
            }
        }
    }
    (out, overrides)
}

/// 解析一个 `{...}` 块内的标签串（块内以 `\` 分隔）。
fn apply_override_block(
    block: &str,
    base_alpha: f32,
    overrides: &mut TextOverrides,
    drawing: &mut bool,
) {
    for tag in block.split('\\') {
        let tag = tag.trim();
        if tag.is_empty() {
            continue;
        }
        let lower = tag.to_ascii_lowercase();
        let tag = lower.as_str();

        if let Some(rest) = tag.strip_prefix("an") {
            if let Ok(code) = rest.trim().parse::<i32>() {
                if (1..=9).contains(&code) {
                    overrides.alignment = Some(AssAlignment::from_code(code));
                    continue;
                }
            }
        }
        if let Some(rest) = tag.strip_prefix("pos(") {
            if let Some(args) = rest.strip_suffix(')') {
                if let Some(pos) = parse_pos(args) {
                    overrides.pos = Some(pos);
                    continue;
                }
            }
        }
        // `\p1`..`\p9` 进入矢量绘图模式，`\p0` 退出。
        if let Some(rest) = tag.strip_prefix('p') {
            if let Ok(mode) = rest.trim().parse::<i32>() {
                *drawing = mode > 0;
                continue;
            }
        }
        if let Some(rest) = tag.strip_prefix("fs") {
            if let Some(size) = parse_dimension(rest) {
                overrides.font_size = Some(size);
                continue;
            }
        }
        // 仅处理主色 `\c&HBBGGRR&` 或 `\1c&HBBGGRR&`（忽略 `\2c`/`\3c`/`\4c` 描边与阴影色）。
        if let Some(rest) = tag.strip_prefix("1c").or_else(|| tag.strip_prefix('c')) {
            if let Some((rgb, alpha)) = parse_color(rest) {
                overrides.color = Some([rgb[0], rgb[1], rgb[2], alpha.unwrap_or(base_alpha)]);
            }
        }
    }
}

// ---------------------------------------------------------------- 单元测试

#[cfg(test)]
mod tests {
    use super::*;

    /// 只含 `[Events]` 的最小脚本，复用 `Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text`。
    const EVENT_HEADER: &str = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";

    fn single_cue(text: &str) -> AssCue {
        let script = format!("{EVENT_HEADER}Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{text}\n");
        let subtitle = AssSubtitle::parse(&script);
        assert_eq!(subtitle.cues.len(), 1, "expected exactly one cue for {text:?}");
        subtitle.cues.into_iter().next().unwrap()
    }

    #[test]
    fn parses_bom_script_info_styles_and_events() {
        let script = r#"[Script Info]
Title: Synthetic
ScriptType: v4.00+
PlayResX: 1280
PlayResY: 720

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1
Style: Top,Arial,36,&H0000FF00,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,8,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,Hello, world
Dialogue: 1,0:00:02.00,0:00:04.00,Top,,0,0,0,,Second line
"#;
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(script.as_bytes());
        let subtitle = AssSubtitle::parse_bytes(&bytes);

        assert_eq!(subtitle.play_res_x, 1280.0);
        assert_eq!(subtitle.play_res_y, 720.0);
        assert_eq!(subtitle.cues.len(), 2);

        let first = &subtitle.cues[0];
        assert_eq!(first.start_ms, 1000);
        assert_eq!(first.end_ms, 3500);
        // Text 列内嵌逗号必须保留。
        assert_eq!(first.text, "Hello, world");
        assert_eq!(first.alignment, AssAlignment::BottomCenter);
        assert_eq!(first.font_size, Some(48.0));
        // &H00FFFFFF → 白色、alpha 0x00 → 不透明。
        assert_eq!(first.color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(first.layer, 0);
        assert_eq!(first.pos, None);

        let second = &subtitle.cues[1];
        assert_eq!(second.layer, 1);
        assert_eq!(second.alignment, AssAlignment::TopCenter);
        assert_eq!(second.font_size, Some(36.0));
        // &H0000FF00 → BBGGRR = 00 FF 00 → 绿色。
        assert_eq!(second.color, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(second.text, "Second line");
    }

    #[test]
    fn style_alpha_is_inverted_and_short_style_format_is_respected() {
        let script = r#"[Script Info]
PlayResX: 640
PlayResY: 360

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, Alignment
Style: Default,Arial,32,&H800000FF,7

[Events]
Format: Layer, Start, End, Style, Text
Dialogue: 0,0:00:00.50,0:00:02.00,Default,{\an9}Top
"#;
        let subtitle = AssSubtitle::parse(script);
        assert_eq!(subtitle.play_res_x, 640.0);
        assert_eq!(subtitle.play_res_y, 360.0);
        assert_eq!(subtitle.cues.len(), 1);
        let cue = &subtitle.cues[0];
        assert_eq!(cue.start_ms, 500);
        assert_eq!(cue.text, "Top");
        // &H800000FF → 红色，alpha 0x80 → 不透明度 1 - 128/255。
        assert!((cue.color[0] - 1.0).abs() < 1e-6);
        assert!(cue.color[1].abs() < 1e-6);
        assert!(cue.color[2].abs() < 1e-6);
        assert!((cue.color[3] - (1.0 - 128.0 / 255.0)).abs() < 1e-6);
        // style 的 Alignment 是 7，但 \an9 覆盖为 TopRight。
        assert_eq!(cue.alignment, AssAlignment::TopRight);
    }

    #[test]
    fn strips_override_tags_and_expands_escapes() {
        let script = format!(
            "{EVENT_HEADER}\
Dialogue: 0,0:00:00.00,0:00:10.00,Default,,0,0,0,,{{\\an8}}{{\\pos(640,100)}}{{\\1c&H0000FF&}}{{\\fad(200,200)}}Line one\\NLine two\\nLine three\\h!\n\
Dialogue: 0,0:00:11.00,0:00:12.00,Default,,0,0,0,,{{\\fad(100,100)}}\n\
Dialogue: 0,0:00:13.00,0:00:14.00,Default,,0,0,0,,{{\\c&HFF0000&}}bare colour\n"
        );
        let subtitle = AssSubtitle::parse(&script);
        // 只有标签、没有可见文本的事件被丢弃。
        assert_eq!(subtitle.cues.len(), 2);

        let first = &subtitle.cues[0];
        assert_eq!(first.text, "Line one\nLine two\nLine three !");
        assert_eq!(first.alignment, AssAlignment::TopCenter);
        assert_eq!(first.pos, Some((640.0, 100.0)));
        // \1c&H0000FF& → 红色。
        assert_eq!(first.color, [1.0, 0.0, 0.0, 1.0]);

        let second = &subtitle.cues[1];
        assert_eq!(second.text, "bare colour");
        // \c&HFF0000& → BBGGRR = FF 00 00 → 蓝色。
        assert_eq!(second.color, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(second.alignment, AssAlignment::BottomCenter);
        assert_eq!(second.pos, None);
    }

    #[test]
    fn filters_vector_drawing_lines() {
        let script = format!(
            "{EVENT_HEADER}\
Dialogue: 0,0:00:00.00,0:00:05.00,Default,,0,0,0,,{{\\p1}}m 0 0 l 100 0 100 100 0 100{{\\p0}}After draw\n\
Dialogue: 0,0:00:05.00,0:00:06.00,Default,,0,0,0,,{{\\p1}}m 0 0 l 10 10\n"
        );
        let subtitle = AssSubtitle::parse(&script);
        assert_eq!(subtitle.cues.len(), 1);
        assert_eq!(subtitle.cues[0].text, "After draw");
    }

    #[test]
    fn decodes_gbk_bytes() {
        let script = "[Script Info]\nPlayResX: 640\nPlayResY: 480\n\
[Events]\nFormat: Layer, Start, End, Style, Text\n\
Dialogue: 0,0:00:01.00,0:00:03.00,Default,中文字幕\n";
        let (gbk, _, had_errors) = encoding_rs::GBK.encode(script);
        assert!(!had_errors, "synthetic GBK text must be encodable");
        let subtitle = AssSubtitle::parse_bytes(&gbk);
        assert_eq!(subtitle.play_res_x, 640.0);
        assert_eq!(subtitle.play_res_y, 480.0);
        assert_eq!(subtitle.cues.len(), 1);
        assert_eq!(subtitle.cues[0].text, "中文字幕");
        // 同一份内容以无 BOM 的 UTF-8 传入，结果一致。
        let utf8 = AssSubtitle::parse_bytes(script.as_bytes());
        assert_eq!(utf8.cues, subtitle.cues);
    }

    #[test]
    fn decodes_utf16_with_bom() {
        let script = "[Script Info]\nPlayResX: 800\nPlayResY: 600\n\
[Events]\nFormat: Layer, Start, End, Style, Text\n\
Dialogue: 0,0:00:00.00,0:00:01.00,Default,十六位标题\n";
        for little_endian in [true, false] {
            let bom: &[u8] = if little_endian {
                &[0xFF, 0xFE]
            } else {
                &[0xFE, 0xFF]
            };
            let mut bytes = bom.to_vec();
            for unit in script.encode_utf16() {
                let pair = if little_endian {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                };
                bytes.extend_from_slice(&pair);
            }
            let subtitle = AssSubtitle::parse_bytes(&bytes);
            assert_eq!(subtitle.play_res_x, 800.0);
            assert_eq!(subtitle.cues.len(), 1);
            assert_eq!(subtitle.cues[0].text, "十六位标题");
        }
    }

    #[test]
    fn parses_time_formats() {
        let script = format!(
            "{EVENT_HEADER}\
Dialogue: 0,1:02:03.45,1:02:04.50,Default,,0,0,0,,centis\n\
Dialogue: 0,0:00:00.123,0:00:01.000,Default,,0,0,0,,millis\n"
        );
        let subtitle = AssSubtitle::parse(&script);
        assert_eq!(subtitle.cues.len(), 2);
        assert_eq!(subtitle.cues[0].start_ms, 3_723_450);
        assert_eq!(subtitle.cues[0].end_ms, 3_724_500);
        assert_eq!(subtitle.cues[1].start_ms, 123);
        assert_eq!(subtitle.cues[1].end_ms, 1000);
    }

    #[test]
    fn active_cues_bounds_and_layer_order() {
        let script = format!(
            "{EVENT_HEADER}\
Dialogue: 2,0:00:00.00,0:00:01.00,Default,,0,0,0,,A\n\
Dialogue: 0,0:00:00.50,0:00:01.50,Default,,0,0,0,,B\n\
Dialogue: 1,0:00:01.00,0:00:02.00,Default,,0,0,0,,C\n"
        );
        let subtitle = AssSubtitle::parse(&script);
        // 没有 [Script Info]，回落到默认分辨率。
        assert_eq!(subtitle.play_res_x, 1280.0);
        assert_eq!(subtitle.play_res_y, 720.0);

        let texts = |position: u64| -> Vec<String> {
            subtitle
                .active_cues(position)
                .into_iter()
                .map(|cue| cue.text.clone())
                .collect()
        };
        // start 含、end 不含。
        assert_eq!(texts(0), vec!["A".to_string()]);
        assert_eq!(texts(499), vec!["A".to_string()]);
        // 同屏多条按 layer 升序（B 是 layer 0，A 是 layer 2）。
        assert_eq!(texts(500), vec!["B".to_string(), "A".to_string()]);
        assert_eq!(texts(999), vec!["B".to_string(), "A".to_string()]);
        // 1000 是 A 的 end（排除）与 C 的 start（包含）。
        assert_eq!(texts(1000), vec!["B".to_string(), "C".to_string()]);
        // 1500 是 B 的 end，只剩 C。
        assert_eq!(texts(1500), vec!["C".to_string()]);
        // 2000 是 C 的 end。
        assert!(texts(2000).is_empty());
        assert!(subtitle.active_cues(u64::MAX).is_empty());
    }

    #[test]
    fn malformed_input_never_panics() {
        let script = r#"
; a comment line
[Script Info]
PlayResX: abc
PlayResY: -5

[V4+ Styles]
Format:
Style: ,,,,
Style:

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: garbage
Dialogue: 0,not-a-time,0:00:01.00,Default,,0,0,0,,bad start
Dialogue: 0,0:00:05.00,0:00:02.00,Default,,0,0,0,,reversed
Dialogue: 0,0:00:01.00,0:00:02.00
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{}
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\p3}m 0 0 l 5 5
Dialogue: 0,0:00:01.00,0:00:02.00,NoSuchStyle,,0,0,0,,unknown style
::::
[[[
[Events
"#;
        let subtitle = AssSubtitle::parse(script);
        // 非法 PlayRes 回落到默认值。
        assert_eq!(subtitle.play_res_x, 1280.0);
        assert_eq!(subtitle.play_res_y, 720.0);
        // 只有未知样式那条是合法事件（其余缺列、时间坏、反向、空文本或纯绘图）。
        assert_eq!(subtitle.cues.len(), 1);
        assert_eq!(subtitle.cues[0].text, "unknown style");
        assert_eq!(subtitle.cues[0].alignment, AssAlignment::BottomCenter);
        assert_eq!(subtitle.cues[0].font_size, None);
        assert!(subtitle.active_cues(1500).len() == 1);
        assert!(subtitle.active_cues(2000).is_empty());

        // 空输入与只有 BOM 的输入也不 panic。
        assert!(AssSubtitle::parse("").cues.is_empty());
        assert!(AssSubtitle::parse_bytes(b"").cues.is_empty());
        assert!(AssSubtitle::parse_bytes(&[0xFF, 0xFE]).cues.is_empty());
        assert!(AssSubtitle::parse_bytes(&[0xFE, 0xFF]).cues.is_empty());
        assert!(AssSubtitle::parse_bytes(&[0xEF, 0xBB, 0xBF]).cues.is_empty());
        assert!(AssSubtitle::parse_bytes(&[0x00, 0x01, 0x02]).cues.is_empty());
    }

    #[test]
    fn tag_overrides_apply_to_single_cue() {
        // \an1..\an9、\pos、\c、\fs 与空标签块的组合。
        let cue = single_cue(r"{\an1\pos(10.5,20)}{\fs24}corner");
        assert_eq!(cue.text, "corner");
        assert_eq!(cue.alignment, AssAlignment::BottomLeft);
        assert_eq!(cue.pos, Some((10.5, 20.0)));
        assert_eq!(cue.font_size, Some(24.0));

        // 非法 pos 与越界 \an 不影响其它字段。
        let cue = single_cue(r"{\an0}{\pos(a,b)}{\fs}plain");
        assert_eq!(cue.text, "plain");
        assert_eq!(cue.alignment, AssAlignment::BottomCenter);
        assert_eq!(cue.pos, None);
        assert_eq!(cue.font_size, None);

        // 花括号未闭合时按整段标签处理，不丢失也不 panic。
        let cue = single_cue(r"{\an2{\an5}text");
        assert_eq!(cue.text, "text");
        assert_eq!(cue.alignment, AssAlignment::MiddleCenter);
    }
}
