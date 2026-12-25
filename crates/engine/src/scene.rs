#[derive(Debug, Clone, PartialEq)]
pub struct BgSlot {
    pub name: String,
    pub win_x: i64,
    pub win_y: i64,
}
fn default_alpha() -> u8 { 255 }
fn default_true() -> bool { true }
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SceneStand {
    pub resource: String,
    pub x: i32,
    pub y_off: i32,
    pub z: i64,
    #[serde(default = "default_alpha")]
    pub alpha: u8,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub movie: Option<String>,
    #[serde(default)]
    pub seq: Option<FrameSeq>,
}
#[derive(Debug, Clone, PartialEq)]
struct InlineFade {
    id: i64,
    start: u8,
    target: u8,
    elapsed: u32,
    duration: u32,
    replacement: Option<String>,
}

/// `.char seq` 的连号逐帧动画状态。`resource` 第一帧取自 `.char load` 给的文件名
/// （`xxx_0001.png`），之后按 `{prefix}{帧号:04}{ext}` 换图，帧号从 1 起循环。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FrameSeq {
    pub prefix: String,
    pub ext: String,
    pub count: i64,
    pub fps: i64,
    pub playing: bool,
    pub frame: i64,
    pub elapsed_ms: f64,
}
impl FrameSeq {
    /// 文件名主干末尾的 4 位数字是帧号；没有就不成立。
    pub fn from_resource(resource: &str, count: i64, fps: i64) -> Option<Self> {
        let dot = resource.rfind('.')?;
        let (stem, ext) = resource.split_at(dot);
        let digits = stem.len().checked_sub(4)?;
        if !stem.is_char_boundary(digits) || !stem[digits..].bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let frame = stem[digits..].parse::<i64>().ok()?.saturating_sub(1).clamp(0, count.max(1) - 1);
        Some(Self { prefix: stem[..digits].to_string(), ext: ext.to_string(), count: count.max(1), fps: fps.max(1), playing: true, frame, elapsed_ms: 0.0 })
    }
    pub fn resource(&self) -> String {
        format!("{}{:04}{}", self.prefix, self.frame + 1, self.ext)
    }
    /// 前进一个 VM 时钟单位；换帧时返回新文件名。
    pub fn tick(&mut self) -> Option<String> {
        if !self.playing {
            return None;
        }
        self.elapsed_ms += 1000.0 / eden_vm::Scheduler::DEFAULT_TPS as f64;
        let period = 1000.0 / self.fps.max(1) as f64;
        let steps = (self.elapsed_ms / period + 1e-9).floor();
        if steps < 1.0 {
            return None;
        }
        self.elapsed_ms -= steps * period;
        self.frame = (self.frame + steps as i64).rem_euclid(self.count.max(1));
        Some(self.resource())
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct PendingChar {
    pub resource: Option<String>,
    pub x: i32,
    pub y_off: i32,
    pub z_override: Option<i64>,
    pub alpha: u8,
    pub visible: bool,
    pub movie: Option<String>,
    pub seq: Option<FrameSeq>,
}
impl Default for PendingChar {
    fn default() -> Self {
        Self {
            resource: None,
            x: 0,
            y_off: 0,
            z_override: None,
            alpha: 255,
            visible: true,
            movie: None,
            seq: None,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LayerTarget {
    Named(String),
    Char(i64),
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LayerMoveAnim {
    target: LayerTarget,
    start_x: i32,
    start_y: i32,
    end_x: i32,
    end_y: i32,
    start_alpha: u8,
    end_alpha: Option<u8>,
    duration: u32,
    elapsed: u32,
}
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct NamedLayers {
    pending: std::collections::BTreeMap<String, SceneStand>,
    visible: Vec<SceneStand>,
}

impl NamedLayers {
    pub(crate) const SAVE_KEY: &'static str = "host_NamedLayers";

    pub(crate) fn is_empty(&self) -> bool {
        self.pending.is_empty() && self.visible.is_empty()
    }

    fn commit(&mut self) {
        self.visible = self
            .pending
            .values()
            .filter(|layer| !layer.resource.is_empty() || layer.movie.is_some())
            .cloned()
            .collect();
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StageLayers {
    pub bg: Option<BgSlot>,
    pub stands: Vec<SceneStand>,
    pub fg_layers: Vec<String>,
    pub fg_prefix: Option<String>,
    pub fg_x: i64,
    pub fg_y: i64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct TrSpec {
    pub kind: i64,
    pub mask: Option<String>,
    pub frames: u32,
}
/// Background effect operands describe a cyclic image list, opacity step and
/// interval in milliseconds. A missing image in a pair fades to/from the stage.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BackgroundCrossFade {
    files: Vec<Option<String>>,
    current: usize,
    alpha: u16,
    step: u16,
    interval_ms: u32,
    elapsed_ms: u32,
}

impl BackgroundCrossFade {
    pub(crate) fn parse(list: &str, step: i64, interval: i64) -> Option<Self> {
        let files: Vec<_> = list.split(':').take(65)
            .map(|name| (name != "*").then(|| name.to_owned())).collect();
        if !(2..=64).contains(&files.len())
            || files.iter().all(Option::is_none)
            || files.iter().flatten().any(|name| name.is_empty())
            || step <= 0 || interval <= 0
        {
            return None;
        }
        let interval_ms = u32::try_from(interval).ok()?;
        Some(Self { files, current: 0, alpha: 0, step: step.min(255) as u16, interval_ms, elapsed_ms: 0 })
    }

    fn tick(&mut self) {
        self.elapsed_ms = self.elapsed_ms.saturating_add(10);
        if self.elapsed_ms < self.interval_ms {
            return;
        }
        self.elapsed_ms = 0;
        self.alpha += self.step;
        if self.alpha >= 255 {
            self.alpha = 0;
            self.current = (self.current + 1) % self.files.len();
        }
    }

    pub(crate) fn layers(&self) -> [(Option<&str>, f32); 2] {
        let next = self.files[(self.current + 1) % self.files.len()].as_deref();
        let alpha = f32::from(self.alpha) / 255.0;
        [(self.files[self.current].as_deref(), if next.is_some() { 1.0 } else { 1.0 - alpha }), (next, alpha)]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveTr {
    pub speed: u32,
    pub spec: TrSpec,
    pub t: u32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct PanelTr {
    pub from: i64,
    pub to: i64,
    pub t: u32,
    pub speed: u32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct MessageState {
    pub message_no: u32,
    pub speaker: Option<String>,
    pub body: String,
    pub voice: Option<String>,
    pub revealed: usize,
    pub char_timer: u32,
    pub visible_total: usize,
    pub is_read: bool,
    pub char_interval: u32,
    /// 可见字数和放行条件；允许同一位置有多个停顿。
    pub pauses: Vec<(usize, crate::render::text::Pause)>,
    /// 已经点过的断点个数。
    pub pause_cursor: usize,
}
impl MessageState {
    pub fn append_text(
        &mut self,
        body: &str,
        visible: usize,
        speaker: Option<String>,
        voice: Option<String>,
    ) {
        let base = self.visible_total;
        self.pauses.extend(crate::render::text::pause_points(body).into_iter().map(|(p,kind)| (base + p,kind)));
        self.body.push_str(body);
        self.visible_total = self.visible_total.saturating_add(visible);
        if speaker.is_some() {
            self.speaker = speaker;
        }
        self.voice = voice;
    }
    pub fn done(&self) -> bool {
        self.revealed >= self.visible_total && self.pause_cursor >= self.pauses.len()
    }
    /// 当前这一段能显示到的字数。
    fn segment_limit(&self) -> usize {
        self.pauses.get(self.pause_cursor).map(|p| p.0).unwrap_or(self.visible_total).min(self.visible_total)
    }
    /// 停在 `\p` 断点上等点击。
    pub fn paused(&self) -> bool {
        self.at_pause() && matches!(self.pauses[self.pause_cursor].1, crate::render::text::Pause::Click)
    }
    fn at_pause(&self) -> bool {
        self.pause_cursor < self.pauses.len() && self.revealed >= self.segment_limit()
    }
    pub(crate) fn release_voice(&mut self) {
        if self.at_pause() && matches!(self.pauses[self.pause_cursor].1, crate::render::text::Pause::Voice) {
            self.pause_cursor += 1;
            self.char_timer = 0;
        }
    }
    pub(crate) fn skip_text(&mut self) {
        self.pause_cursor = self.pauses.len();
        self.revealed = self.visible_total;
        self.char_timer = 0;
    }
    fn type_tick(&mut self) {
        if self.at_pause() {
            if let crate::render::text::Pause::Delay(remaining) = &mut self.pauses[self.pause_cursor].1 {
                *remaining = remaining.saturating_sub(1);
                if *remaining == 0 {
                    self.pause_cursor += 1;
                    self.char_timer = 0;
                }
            }
            return;
        }
        if self.done() { return; }
        if self.char_timer > 0 {
            self.char_timer -= 1;
            return;
        }
        self.revealed += 1;
        self.char_timer = self.char_interval;
    }
    /// 点击：正在打字就补完当前段；停在 `\p` 断点上就接着显示下一段。
    pub fn reveal_all(&mut self) {
        if self.paused() {
            self.pause_cursor += 1;
            self.char_timer = 0;
            return;
        }
        self.revealed = self.segment_limit();
        self.char_timer = 0;
    }
}
pub const MESSAGE_SPEED_DEFAULT: u32 = 50;
pub const MESSAGE_SPEED_DIV: u32 = 5;
pub const EYE_SEQ: [&[(i16, u16)]; 6] = [
    &[
        (0, 40),
        (1, 40),
        (2, 80),
        (1, 40),
        (0, 400),
        (1, 40),
        (2, 80),
        (1, 40),
        (0, 3600),
        (1, 40),
        (2, 80),
        (1, 40),
        (0, 1200),
        (-1, 0),
    ],
    &[
        (0, 10),
        (1, 20),
        (2, 40),
        (1, 20),
        (0, 200),
        (1, 20),
        (2, 40),
        (1, 20),
        (0, 1800),
        (1, 20),
        (2, 40),
        (1, 20),
        (0, 600),
        (-1, 0),
    ],
    &[
        (0, 10),
        (1, 10),
        (2, 20),
        (1, 10),
        (0, 100),
        (1, 10),
        (2, 20),
        (1, 10),
        (0, 900),
        (1, 10),
        (2, 20),
        (1, 10),
        (0, 300),
        (-1, 0),
    ],
    &[
        (0, 5),
        (1, 5),
        (2, 10),
        (1, 5),
        (0, 100),
        (1, 5),
        (2, 10),
        (1, 5),
        (0, 450),
        (1, 5),
        (2, 10),
        (1, 5),
        (0, 150),
        (-1, 0),
    ],
    &[
        (0, 3),
        (1, 3),
        (2, 7),
        (1, 3),
        (0, 33),
        (1, 3),
        (2, 7),
        (1, 3),
        (0, 225),
        (1, 3),
        (2, 7),
        (1, 3),
        (0, 75),
        (-1, 0),
    ],
    &[(0, 30), (1, 30), (2, 30), (1, 30), (-1, 0)],
];
pub const EYE_OPEN_RAND_MOD: u32 = 500;
pub const EYE_OPEN_RAND_BASE: u32 = 50;
pub const EYE_WORDS: [&str; 3] = ["開き目", "中目", "閉じ目"];
pub const MOUTH_WORDS: [&str; 3] = ["閉じ口", "中口", "開き口"];
/// 原程序 `0x40cf40` 口型阈值：16-bit PCM 块平均绝对振幅 >= `0x320`（800 / 32768）。
pub const MOUTH_LEVEL_THRESHOLD: u32 = 0x320;
/// 语音停止或后端无分块序号时，按 100 Hz 时钟约每 90 ms 推进一步（用于 `2 -> 1 -> 0` 平滑闭口）。
pub const MOUTH_STEP_TICKS: u64 = 9;
#[derive(Debug, Clone, PartialEq)]
pub struct EyeWalker {
    pub seq_sel: usize,
    pub seq_idx: usize,
    pub countdown: i32,
    pub state: i16,
    started: bool,
}
impl EyeWalker {
    pub fn new(seq_sel: usize) -> Self {
        EyeWalker {
            seq_sel,
            seq_idx: 0,
            countdown: 1,
            state: 0,
            started: false,
        }
    }
    pub fn tick(&mut self) -> Option<i16> {
        if !self.started {
            self.started = true;
            self.countdown = 1;
        }
        self.countdown -= 1;
        if self.countdown > 0 {
            return None;
        }
        let seq = EYE_SEQ[self.seq_sel];
        loop {
            let (s, t) = seq[self.seq_idx];
            if s < 0 {
                self.seq_idx = 0;
                continue;
            }
            self.state = s;
            self.countdown = t as i32;
            // 原程序 `0x40c999`：仅在序列首项（`seq_idx == 0`）叠加随机等待，保留后续双眨眼间隔。
            if self.seq_idx == 0 && self.seq_sel < 5 {
                self.countdown
                    += (rand_u32() % EYE_OPEN_RAND_MOD + EYE_OPEN_RAND_BASE) as i32;
            }
            break;
        }
        self.seq_idx += 1;
        Some(self.state)
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct MouthState {
    pub state: u8,
    last_seq: u64,
    prev_level: u32,
    idle_ticks: u64,
}
impl Default for MouthState {
    fn default() -> Self {
        Self::new()
    }
}
impl MouthState {
    pub fn new() -> Self {
        MouthState {
            state: 0,
            last_seq: 0,
            prev_level: 0,
            idle_ticks: 0,
        }
    }
    /// 复刻原程序 `0x40cf40` 的相邻语音块强度比较状态机（`level` 为 16-bit PCM 平均绝对振幅 `0..=32768`）。
    /// 语音停止时按约 90 ms 步进 `2 -> 1 -> 0` 平滑闭口，不随刷新率加速，也不卡在半开状态。
    pub fn tick(&mut self, seq: u64, playing: bool, level: u32) -> Option<u8> {
        if !playing {
            if self.state == 0 {
                self.prev_level = 0;
                self.idle_ticks = 0;
                return None;
            }
            self.idle_ticks += 1;
            if self.idle_ticks < MOUTH_STEP_TICKS {
                return None;
            }
            self.idle_ticks = 0;
            let next = if self.state == 2 { 1 } else { 0 };
            self.state = next;
            if next == 0 {
                self.prev_level = 0;
            }
            return Some(next);
        }
        self.idle_ticks = 0;
        if self.last_seq == seq {
            return None;
        }
        self.last_seq = seq;
        let next = if level >= MOUTH_LEVEL_THRESHOLD {
            if level > self.prev_level {
                if self.state != 0 { 2 } else { 1 }
            } else if self.state == 1 {
                if level < (self.prev_level >> 1) { 0 } else { 1 }
            } else {
                1
            }
        } else if self.state == 2 {
            1
        } else {
            0
        };
        self.prev_level = level;
        if self.state == next {
            return None;
        }
        self.state = next;
        Some(next)
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct CgCharAnim {
    pub name: String,
    pub canonical_name: String,
    pub eye: EyeWalker,
    pub mouth: MouthState,
    pub eye_frames: [Option<usize>; 3],
    pub mouth_frames: [Option<usize>; 3],
}
impl CgCharAnim {
    pub fn has_mouth(&self) -> bool {
        self.mouth_frames[1].is_some() || self.mouth_frames[2].is_some()
    }
    pub fn matches_speaker(&self, normalized_speaker: &str) -> bool {
        !normalized_speaker.is_empty()
            && (self.canonical_name == normalized_speaker || self.name == normalized_speaker)
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct CgAnim {
    pub png: String,
    pub chars: Vec<CgCharAnim>,
    pub tick: u64,
}
impl CgAnim {
    pub fn new(png: &str, char_names: Vec<String>) -> Self {
        CgAnim {
            png: png.to_ascii_lowercase(),
            chars: char_names
                .into_iter()
                .map(|name| {
                    let canonical_name = normalize_ani_actor(&name);
                    CgCharAnim {
                        name,
                        canonical_name,
                        eye: EyeWalker::new(2),
                        mouth: MouthState::new(),
                        eye_frames: [None; 3],
                        mouth_frames: [None; 3],
                    }
                })
                .collect(),
            tick: 0,
        }
    }
    pub fn from_ani(png: &str, ani: &eden_formats::Ani, seq: usize) -> Option<Self> {
        let default_seq = seq.min(EYE_SEQ.len() - 1);
        let mut chars: Vec<CgCharAnim> = Vec::new();
        for (idx, frame) in ani.frames.iter().enumerate() {
            let Some((raw_name, part, seq_override)) = parse_ani_frame_label(&frame.label) else {
                continue;
            };
            let pos = if let Some(p) = chars.iter().position(|c| c.name == raw_name) {
                p
            } else {
                chars.push(CgCharAnim {
                    name: raw_name.to_owned(),
                    canonical_name: normalize_ani_actor(raw_name),
                    eye: EyeWalker::new(seq_override.unwrap_or(default_seq)),
                    mouth: MouthState::new(),
                    eye_frames: [None; 3],
                    mouth_frames: [None; 3],
                });
                chars.len() - 1
            };
            let entry = &mut chars[pos];
            if let Some(sel) = seq_override {
                entry.eye = EyeWalker::new(sel);
            }
            if let Some(eye_idx) = EYE_WORDS.iter().position(|&w| w == part) {
                entry.eye_frames[eye_idx].get_or_insert(idx);
            } else if let Some(mouth_idx) = MOUTH_WORDS.iter().position(|&w| w == part) {
                entry.mouth_frames[mouth_idx].get_or_insert(idx);
            }
        }
        if chars.is_empty() {
            return None;
        }
        Some(CgAnim {
            png: png.to_ascii_lowercase(),
            chars,
            tick: 0,
        })
    }

    pub fn tick(&mut self, speaker: Option<&str>, voice: (bool, u64, u32)) {
        self.tick += 1;
        let (playing, seq, level) = voice;
        for c in &mut self.chars {
            c.eye.tick();
            let speaking = playing && speaker.is_some_and(|s| c.matches_speaker(s));
            c.mouth.tick(seq, speaking, if speaking { level } else { 0 });
        }
    }

    /// 汉化脚本可能改写说话人名，按语音前缀与立绘文件名 `st_<name>`（首字母相同且为有序子序列）唯一匹配。
    pub(crate) fn matches_voice(&self, voice: &str) -> bool {
        let Some((key, _)) = voice.split_once(['-', '_']) else { return false };
        let Some(stem) = self.png.rsplit(['/', '\\']).next().and_then(|s| s.strip_prefix("st_"))
            else { return false };
        let name = &stem[..stem.bytes().take_while(u8::is_ascii_alphabetic).count()];
        if key.len() < 3 || self.chars.len() != 1 || name.is_empty() {
            return false;
        }
        let key = key.to_ascii_lowercase();
        let mut kb = key.bytes();
        let mut nb = name.bytes();
        let (Some(first_k), Some(first_n)) = (kb.next(), nb.next()) else { return false };
        if first_k != first_n {
            return false;
        }
        kb.all(|kc| nb.any(|nc| nc == kc))
    }
}
fn parse_ani_frame_label(label: &str) -> Option<(&str, &str, Option<usize>)> {
    let trimmed = label.trim();
    let (head, tail) = trimmed.rsplit_once(' ')?;
    if EYE_WORDS.contains(&tail) || MOUTH_WORDS.contains(&tail) {
        return Some((head, tail, None));
    }
    let seq_override = tail.parse::<usize>().ok().filter(|&n| n < EYE_SEQ.len())?;
    let (name, part) = head.rsplit_once(' ')?;
    if EYE_WORDS.contains(&part) || MOUTH_WORDS.contains(&part) {
        Some((name, part, Some(seq_override)))
    } else {
        None
    }
}
/// 原程序 `0x43ad90`：剥离 `.ani` 角色名前导小写/`$` 标记、尾部 `<...>` 与空白。
pub(crate) fn normalize_ani_actor(name: &str) -> String {
    let mut s = name;
    if s.len() > 1 {
        if let Some(first) = s.as_bytes().first().copied() {
            if first.is_ascii_lowercase() || first == b'$' {
                s = &s[1..];
            }
        }
    }
    if s.ends_with('>') {
        if let Some(pos) = s.find('<') {
            s = &s[..pos];
        }
    }
    s.replace(['　', ' ', '\t'], "")
}
/// 原程序 `0x43b1fd`：截取 `=` 前段，并剥离 `@`/`#`/`*` 与空白。
pub(crate) fn normalize_speaker_name(speaker: &str) -> String {
    let head = speaker.split('=').next().unwrap_or(speaker);
    head.trim_matches(['@', '#', '*'])
        .replace(['　', ' ', '\t'], "")
}
#[derive(Debug, Clone, PartialEq)]
pub struct MovieRequest {
    pub file: String,
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
    pub skip_allowed: bool,
    /// `.movie2` 的独立音轨（视频流本身不带声音）。画面出现时开始，画面结束或跳过时停止。
    pub audio: Option<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum MovieState {
    Pending(MovieRequest),
    Playing(MovieRequest),
}
#[derive(Debug, Clone, PartialEq)]
pub enum ScrollAnim {
    V { src: i64, target: i64, speed: i64, t: u32 },
    H { src: i64, target: i64, speed: i64, t: u32 },
    Xy { src_x: i64, src_y: i64, tx: i64, ty: i64, speed: i64, t: u32 },
    Xf {
        bg_x0: i64,
        bg_y0: i64,
        bg_x1: i64,
        bg_y1: i64,
        fg_x0: i64,
        fg_y0: i64,
        fg_x1: i64,
        fg_y1: i64,
        mode: i64,
        ticks: u32,
        t: u32,
    },
}
impl ScrollAnim {
    fn t(&self) -> u32 {
        match self {
            ScrollAnim::V { t, .. }
            | ScrollAnim::H { t, .. }
            | ScrollAnim::Xy { t, .. }
            | ScrollAnim::Xf { t, .. } => *t,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShakeMode {
    Random,
    Zoom,
    Vertical,
    Horizontal,
    /// `O`：以画面中心为轴随机转动（ef first 模式 9，0x4e2ad5）。
    Rotate,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Shake {
    mode: ShakeMode,
    pub amt: i64,
    pub ticks_left: i64,
    dir_t: u32,
    pub dx: f32,
    pub dy: f32,
    zoomed: bool,
    /// 第二个参数不为正时，随机方向多一个“不动”（原程序模式 13，九选一）。
    nine: bool,
    /// 转动角度（弧度）。
    pub angle: f32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FireflyParticle {
    pub points: [[f64; 2]; 7],
    pub texture: usize,
    pub age: i64,
    pub life: i64,
    pub x: i32,
    pub y: i32,
    pub alpha: u16,
}
impl FireflyParticle {
    fn new(base_life: i64) -> Self {
        let mut p = FireflyParticle {
            points: [[0.0; 2]; 7],
            texture: 0,
            age: 0,
            life: 1,
            x: 0,
            y: 0,
            alpha: 0,
        };
        p.reset(base_life);
        p
    }
    fn reset(&mut self, base_life: i64) {
        let base_life = base_life.max(1);
        let (w, h) = crate::stage_fx::canvas();
        for point in &mut self.points {
            point[0] = (rand_u32() % (2 * w as u32)) as f64 - w as f64 / 2.0;
            point[1] = (rand_u32() % (2 * h as u32)) as f64 - h as f64 / 2.0;
        }
        self.texture = (rand_u32() % 3) as usize;
        self.age = 0;
        self.alpha = 0;
        self.life = base_life + (rand_u32() % base_life as u32) as i64 - base_life / 2;
        self.x = self.points[0][0] as i32;
        self.y = self.points[0][1] as i32;
    }
    fn tick(&mut self, elapsed: i64) {
        self.age += elapsed;
        if self.age < self.life {
            self.set_curve(self.age as f64 / self.life as f64);
        } else {
            self.set_curve(1.0);
            let previous_life = self.life;
            self.reset(previous_life);
        }
    }
    fn set_curve(&mut self, t: f64) {
        const BINOMIAL: [f64; 7] = [1.0, 6.0, 15.0, 20.0, 15.0, 6.0, 1.0];
        let mut x = 0.0;
        let mut y = 0.0;
        for (i, point) in self.points.iter().enumerate() {
            let weight = BINOMIAL[i] * t.powi(i as i32) * (1.0 - t).powi((6 - i) as i32);
            x += weight * point[0];
            y += weight * point[1];
        }
        self.x = x.trunc() as i32;
        self.y = y.trunc() as i32;
        self.alpha = if t < 0.255 {
            (t * 1000.0).trunc().clamp(0.0, 255.0) as u16
        } else if t <= 0.755 {
            255
        } else {
            ((1.0 - t) * 1000.0).trunc().clamp(0.0, 255.0) as u16
        };
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Firefly {
    pub prefix: String,
    pub particles: Vec<FireflyParticle>,
    pub max_count: usize,
    pub base_life: i64,
    pub alpha: u16,
    pub fading_out: bool,
    fade_accumulator: u32,
    clock: u32,
    last_update: Option<u32>,
}
impl Firefly {
    pub fn new(count: i64, life: i64) -> Self {
        Self::with_prefix("Firefly", count, life)
    }
    pub fn with_prefix(prefix: &str, count: i64, life: i64) -> Self {
        let count = count.clamp(0, 256) as usize;
        let base_life = life.unsigned_abs().max(1) as i64;
        Firefly {
            prefix: prefix.to_string(),
            particles: (0..count).map(|_| FireflyParticle::new(base_life)).collect(),
            max_count: count,
            base_life,
            alpha: 0,
            fading_out: false,
            fade_accumulator: 0,
            clock: 0,
            last_update: None,
        }
    }
    pub fn image_name(&self, texture: usize) -> String {
        let suffix = match texture % 3 {
            0 => "S.png",
            1 => "M.png",
            _ => "L.png",
        };
        format!("{}{suffix}", self.prefix)
    }
    pub fn tick(&mut self) -> bool {
        const DRAW_INTERVAL: u32 = 10;
        self.clock = self.clock.wrapping_add(1);
        let elapsed = match self.last_update {
            None => 1,
            Some(last) => {
                let elapsed = self.clock.abs_diff(last);
                if elapsed < DRAW_INTERVAL {
                    return true;
                }
                if elapsed > 20 { DRAW_INTERVAL } else { elapsed }
            }
        };
        self.last_update = Some(self.clock);
        if self.fading_out {
            self.alpha = self.alpha.saturating_sub(16);
            if self.alpha == 0 {
                return false;
            }
        } else {
            self.fade_accumulator = self.fade_accumulator.saturating_add(elapsed);
            let step = (self.fade_accumulator >> 4) as u16;
            self.alpha = self.alpha.saturating_add(step).min(256);
        }
        for particle in &mut self.particles {
            particle.tick(elapsed as i64);
        }
        true
    }
}
pub const FIREFLY_IMAGES: [&str; 3] = ["FireflyS.png", "FireflyM.png", "FireflyL.png"];
pub const SNOW_IMAGES: [&str; 3] = ["snowS.png", "snowM.png", "snowL.png"];
#[derive(Debug, Clone, PartialEq)]
pub struct SnowParticle {
    pub x: i32,
    pub y: i32,
    pub texture: usize,
    fixed: [i64; 2],
    velocity: [i64; 2],
}
impl SnowParticle {
    // 0x42e5d0：初始散布，重生从上沿开始；主方向速度决定图片。
    fn spawn(top: bool, random: &mut impl FnMut() -> u32) -> Self {
        let (w, h) = crate::stage_fx::canvas();
        let x = (random() % (w as u32 + 100)) as i32;
        let y = if top { 0 } else { (random() % (h as u32 + 60)) as i32 };
        let drift = i64::from(random() % 0x2000);
        let vx = if random() > 0x3fff { drift } else { -drift };
        let vy = 0x4000 + i64::from(random()) * 2;
        let texture = if vy < 0x5000 { 0 } else if vy < 0xa000 { 1 } else { 2 };
        Self {
            x: x - 50, y: y - 50, texture,
            fixed: [i64::from(x) << 16, i64::from(y) << 16],
            velocity: [vx, vy],
        }
    }

    fn advance(&mut self, ticks: i64) {
        // 0x42f490：运动时 y 的偏置为 30，初始化时为 50。
        self.fixed[0] += self.velocity[0] * ticks;
        self.fixed[1] += self.velocity[1] * ticks;
        self.x = (self.fixed[0] / 65536) as i32 - 50;
        self.y = (self.fixed[1] / 65536) as i32 - 30;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnowEffect {
    pub particles: Vec<SnowParticle>,
    pub alpha: u16,
    pub fading_out: bool,
}
impl SnowEffect {
    fn new(mut random: impl FnMut() -> u32) -> Self {
        Self {
            particles: (0..50).map(|_| SnowParticle::spawn(false, &mut random)).collect(),
            alpha: 0, fading_out: false,
        }
    }
    pub fn tick(&mut self) -> bool {
        if self.fading_out {
            self.alpha = self.alpha.saturating_sub(4);
            if self.alpha == 0 { return false; }
        } else {
            self.alpha = self.alpha.saturating_add(4).min(255);
        }
        // 先行篇 0x451d85 传入 100 Hz 计数，0x423234 直接乘以差值。
        let (_, h) = crate::stage_fx::canvas();
        for p in &mut self.particles {
            p.advance(1);
            if p.y >= h { *p = SnowParticle::spawn(true, &mut rand_u32); }
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub runtime_error: Option<String>,
    pub bg: Option<BgSlot>,
    pub prev_bg: Option<BgSlot>,
    pub stands: Vec<SceneStand>,
    pub(crate) named_layers: NamedLayers,
    pub fg_layers: Vec<String>,
    pub fg_prefix: Option<String>,
    pub fg_x: i64,
    pub fg_y: i64,
    pub prev_stage: Option<StageLayers>,
    pub pending_chars: std::collections::BTreeMap<i64, PendingChar>,
    pub active_chars: std::collections::BTreeMap<i64, SceneStand>,
    inline_fades: Vec<InlineFade>,
    pub(crate) layer_anims: Vec<LayerMoveAnim>,
    pub walk: Option<crate::stage_fx::WalkScroll>,
    resume_walk: bool,
    pub rotation: Option<crate::stage_fx::FgRotation>,
    pub tr: TrSpec,
    pub active_tr: Option<ActiveTr>,
    pub panel_mode: i64,
    pub panel_override: Option<String>,
    pub panel_tr: Option<PanelTr>,
    pub message: Option<MessageState>,
    pub movie: Option<MovieState>,
    pub(crate) cross_fade: Option<BackgroundCrossFade>,
    pub scroll: Option<ScrollAnim>,
    pub shake: Option<Shake>,
    pub firefly: Option<Firefly>,
    pub snow: Option<SnowEffect>,
    pub cg_anim: Option<CgAnim>,
    pub msg_type_paused: bool,
    pub effect_tick: bool,
    /// `.screen` / `.overlay` / `.HSVfilter` 的当前值，在 `.stage` 时烘焙进图层。
    pub filters: eden_vm::host::StageFilters,
    /// `.frame` 的帧图（画在前景之上、消息窗之下）。
    pub frame: Option<String>,
    pub finder: crate::stage_fx::FinderTimer,
    pub cutin: crate::stage_fx::CutinLayer,
    pub effect_cutin: Option<crate::stage_fx::EffectCutin>,
    /// `.effect Snow` / `.effect SnowH`（与 `.effect2` 的雪分开，占 `.effect` 槽位）。
    pub effect_snow: Option<SnowEffect>,
    pub snow2: Option<crate::stage_fx::Snow2Effect>,
    pub rain: Option<crate::stage_fx::RainEffect>,
    /// 特效触发、待宿主播放的音效。
    pub pending_sounds: Vec<String>,
    /// 最近一次写回局部变量 `finderCounter` 的秒数。
    pub finder_written: i64,
    /// `.set wscroll2Ratio = N` 给 `WScrollST` 指定的近/远景速比（默认 5）。
    pub wscroll2_ratio: i64,
    /// 本帧处于快进（Ctrl 或跳过模式），由引擎每帧更新。
    pub skipping: bool,
}
impl Default for Scene {
    fn default() -> Self {
        Scene {
            runtime_error: None,
            bg: None,
            prev_bg: None,
            stands: Vec::new(),
            named_layers: NamedLayers::default(),
            fg_layers: Vec::new(),
            fg_prefix: None,
            fg_x: 0,
            fg_y: 0,
            prev_stage: None,
            pending_chars: std::collections::BTreeMap::new(),
            active_chars: std::collections::BTreeMap::new(),
            inline_fades: Vec::new(),
            layer_anims: Vec::new(),
            walk: None,
            resume_walk: false,
            rotation: None,
            tr: TrSpec {
                kind: 0,
                mask: None,
                frames: 0,
            },
            active_tr: None,
            panel_mode: 0,
            panel_override: None,
            panel_tr: None,
            message: None,
            movie: None,
            cross_fade: None,
            scroll: None,
            shake: None,
            firefly: None,
            snow: None,
            cg_anim: None,
            msg_type_paused: false,
            effect_tick: true,
            filters: Default::default(),
            frame: None,
            finder: Default::default(),
            cutin: Default::default(),
            effect_cutin: None,
            effect_snow: None,
            snow2: None,
            rain: None,
            pending_sounds: Vec::new(),
            finder_written: 0,
            wscroll2_ratio: 5,
            skipping: false,
        }
    }
}
impl Scene {
    pub(crate) const ACTIVE_CHARS_SAVE_KEY: &'static str = "host_ActiveChars";

    pub fn set_transition(&mut self, kind: i64, mask: Option<String>, frames: u32) {
        self.tr = TrSpec { kind, mask, frames };
    }
    pub fn finish_transition(&mut self) {
        self.active_tr = None;
        self.prev_bg = None;
        self.prev_stage = None;
    }
    pub fn set_panel(&mut self, mode: i64, speed: i64) -> bool {
        self.set_panel_with_override(mode, speed, None)
    }
    pub fn set_panel_with_override(
        &mut self,
        mode: i64,
        speed: i64,
        override_img: Option<String>,
    ) -> bool {
        let same_img = self.panel_override == override_img;
        if self.panel_mode == mode && same_img {
            return false;
        }
        let speed = if speed <= 0 { 16 } else { speed as u32 };
        let from = self.panel_mode;
        self.panel_mode = mode;
        self.panel_override = override_img;
        self.panel_tr = Some(PanelTr {
            from,
            to: mode,
            t: 0,
            speed,
        });
        true
    }
    pub fn panel_alpha(&self) -> f32 {
        self.panel_tr
            .as_ref()
            .map(|tr| (tr.t.saturating_mul(tr.speed).min(255) as f32) / 255.0)
            .unwrap_or(1.0)
    }
    pub fn finish_panel_transition(&mut self) {
        self.panel_tr = None;
    }
    fn win(&self) -> (i64, i64) {
        self.bg.as_ref().map(|b| (b.win_x, b.win_y)).unwrap_or((0, 0))
    }
    pub fn stage(&mut self, name: &str, x: i64, y: i64) {
        self.stage_layers(
            (!name.is_empty() && name != "*").then(|| BgSlot {
                name: self.fx_name(name, crate::image_fx::LayerKind::Background, None),
                win_x: x,
                win_y: y,
            }),
            Vec::new(),
            Vec::new(),
            None,
        );
    }
    /// 按当前 `.screen` / `.overlay` / `.HSVfilter` 给舞台图层换上派生图名。
    fn layer_fx(
        &self,
        kind: crate::image_fx::LayerKind,
        stand: Option<&eden_formats::native_stage::StandFilter>,
    ) -> crate::image_fx::LayerFx {
        use crate::image_fx::{LayerFx, LayerKind};
        let f = &self.filters;
        let slot = match kind {
            LayerKind::Foreground => 0,
            LayerKind::Background => 1,
            LayerKind::Stand => 2,
        };
        let (mut sat, mut val) = match kind {
            LayerKind::Foreground => (0, 0),
            LayerKind::Background => (f.hsv[1] as i32, f.hsv[2] as i32),
            LayerKind::Stand => (f.hsv[4] as i32, f.hsv[5] as i32),
        };
        let mut overlay = f.overlay[slot].clone();
        if let Some(sf) = stand {
            if let Some([_, s, v]) = sf.hsv {
                (sat, val) = (s, v);
            }
            if let Some(o) = &sf.overlay {
                overlay = o.clone();
            }
        }
        LayerFx { kind, sat, val, overlay, screen: f.screen[slot].clone() }
    }
    fn fx_name(
        &self,
        name: &str,
        kind: crate::image_fx::LayerKind,
        stand: Option<&eden_formats::native_stage::StandFilter>,
    ) -> String {
        crate::image_fx::decorate(name, &self.layer_fx(kind, stand))
    }
    pub fn stage_native(&mut self, native: &eden_formats::native_stage::NativeStage) {
        use crate::image_fx::LayerKind;
        let bg = native.background.as_ref().map(|b| BgSlot {
            name: self.fx_name(&b.resource, LayerKind::Background, None),
            win_x: b.x as i64,
            win_y: b.y as i64,
        });
        let stands: Vec<SceneStand> = native
            .stands
            .iter()
            .enumerate()
            .map(|(idx, s)| SceneStand {
                resource: self.fx_name(&s.resource, LayerKind::Stand, s.filter.as_ref()),
                x: s.position,
                y_off: s.resource_parameter,
                z: idx as i64,
                alpha: 255,
                visible: true,
                movie: None,
                seq: None,
            })
            .collect();
        let mut fg_layers = Vec::new();
        for layer in [
            &native.foreground.main,
            &native.foreground.second,
            &native.foreground.third,
            &native.foreground.plus,
        ] {
            if let Some(name) = layer {
                fg_layers.push(self.fx_name(name, LayerKind::Foreground, None));
            }
        }
        let fg_prefix = native
            .foreground
            .prefix
            .as_ref()
            .map(|name| self.fx_name(name, LayerKind::Foreground, None));
        self.stage_layers(bg, stands, fg_layers, fg_prefix);
    }
    pub fn stage_layers(
        &mut self,
        new_bg: Option<BgSlot>,
        mut stands: Vec<SceneStand>,
        fg_layers: Vec<String>,
        fg_prefix: Option<String>,
    ) {
        self.finish_scroll();
        self.cg_anim = None;
        self.finish_inline_char_ops();
        let old_stage = self.stage_snapshot();
        let pending = std::mem::take(&mut self.pending_chars);
        let mut new_active = std::collections::BTreeMap::new();
        for (id, pc) in pending {
            if pc.resource.is_some() || pc.movie.is_some() {
                let stand = SceneStand {
                    resource: pc.resource.unwrap_or_default(),
                    x: pc.x,
                    y_off: pc.y_off,
                    z: pc.z_override.unwrap_or(id),
                    alpha: pc.alpha,
                    visible: pc.visible,
                    movie: pc.movie,
                    seq: pc.seq,
                };
                new_active.insert(id, stand.clone());
                stands.push(stand);
            }
        }
        stands.sort_by_key(|s| s.z);
        self.active_chars = new_active;
        self.named_layers.commit();
        // The VM may only reissue WScroll2 after finish_transition drops prev_stage.
        self.resume_walk = self.walk.is_some() && self.bg.is_some() && self.bg == new_bg;
        self.bg = new_bg;
        self.stands = stands;
        self.fg_layers = fg_layers;
        self.fg_prefix = fg_prefix;
        self.rotation = None;
        self.fg_x = 0;
        self.fg_y = 0;
        self.begin_transition(old_stage, false);
    }

    /// Both sides of a dissolve are drawn until the previous stage is released.
    pub(crate) fn clip_in_transition(&self, key: &str) -> bool {
        self.prev_stage.as_ref().is_some_and(|old| {
            old.fg_layers.iter().any(|name| name == key)
                || old.fg_prefix.as_deref() == Some(key)
                || old.bg.as_ref().is_some_and(|bg| bg.name == key)
                || old.stands.iter().any(|s| s.visible && s.movie.is_none() && s.resource == key)
        })
    }

    pub(crate) fn stage_snapshot(&self) -> StageLayers {
        StageLayers {
            bg: self.bg.clone(),
            stands: self.visible_stands(),
            fg_layers: self.fg_layers.clone(),
            fg_prefix: self.fg_prefix.clone(),
            fg_x: self.fg_x,
            fg_y: self.fg_y,
        }
    }

    fn begin_transition(&mut self, old_stage: StageLayers, named_update: bool) {
        let stands_changed = old_stage.stands != self.visible_stands();
        if named_update && !stands_changed {
            return;
        }
        let changed = stands_changed
            || old_stage.bg != self.bg
            || old_stage.fg_layers != self.fg_layers
            || old_stage.fg_prefix != self.fg_prefix;
        let old_has_content = old_stage.bg.is_some()
            || !old_stage.stands.is_empty()
            || !old_stage.fg_layers.is_empty()
            || old_stage.fg_prefix.is_some();
        let duration_ticks = transition_duration_ticks(self.tr.kind, self.tr.frames);
        if duration_ticks > 0 && old_has_content && changed
            && (!matches!(self.tr.kind, 1 | 18) || self.tr.mask.is_some()) {

            self.prev_bg = old_stage.bg.clone();
            self.prev_stage = Some(old_stage);
            self.active_tr = Some(ActiveTr {
                speed: self.tr.frames,
                spec: TrSpec {
                    kind: self.tr.kind,
                    mask: self.tr.mask.clone(),
                    frames: duration_ticks,
                },
                t: 0,
            });
        } else {
            self.prev_bg = None;
            self.prev_stage = None;
            self.active_tr = None;
        }
    }

    fn combined_stands(base: &[SceneStand], named: &[SceneStand]) -> Vec<SceneStand> {
        let mut stands: Vec<_> = base.iter().chain(named).cloned().collect();
        stands.sort_by_key(|stand| stand.z);
        stands
    }

    pub(crate) fn visible_stands(&self) -> Vec<SceneStand> {
        let mut combined = Self::combined_stands(&self.stands, &self.named_layers.visible);
        for (id, active) in &self.active_chars {
            if !self.stands.iter().any(|s| s.resource == active.resource && s.z == active.z) {
                let _ = id;
                combined.push(active.clone());
            }
        }
        // 源上混合时两个互补的半透明层只覆盖 75%。同位、同一时刻
        // 收尾的全不透明换图只淡上层；不改变槽位进度、存档或独立淡出。
        for fade in &self.inline_fades {
            let Some(base) = self.active_chars.get(&fade.id).filter(|s| s.visible) else { continue };
            let covered = if fade.replacement.is_some() {
                (fade.start, fade.target) == (255, 255)
            } else {
                matches!((fade.start, fade.target), (0, 255) | (255, 0))
                    && self.inline_fades.iter().any(|other| {
                        other.replacement.is_none()
                            && (other.start, other.target) == (fade.target, fade.start)
                            && other.duration - other.elapsed == fade.duration - fade.elapsed
                            && self.active_chars.get(&other.id).is_some_and(|top|
                                top.visible && top.z > base.z && (top.x, top.y_off) == (base.x, base.y_off))
                    })
            };
            if covered {
                if let Some(layer) = combined.iter_mut().find(|s| **s == *base) {
                    layer.alpha = 255;
                }
            }
        }
        for fade in &self.inline_fades {
            if let (Some(file), Some(stand)) = (&fade.replacement, self.active_chars.get(&fade.id)) {
                let alpha = (u64::from(fade.target) * u64::from(fade.elapsed) / u64::from(fade.duration)) as u8;
                combined.push(SceneStand {
                    resource: file.clone(), alpha, movie: None, seq: None, ..stand.clone()
                });
            }
        }
        combined.sort_by_key(|stand| stand.z);
        combined
    }

    pub(crate) fn named_layer(&mut self, command: &eden_formats::script::NamedLayerCommand) {
        use eden_formats::script::NamedLayerCommand::*;
        match command {
            Define { name, z, position: [x, y], keep_x } => {
                let prev_x = self.named_layers.pending.get(name).map(|s| s.x).unwrap_or(*x);
                let final_x = if *keep_x { prev_x } else { *x };
                self.named_layers.pending.insert(name.clone(), SceneStand {
                    resource: String::new(),
                    x: final_x,
                    y_off: y.saturating_neg(),
                    z: *z,
                    alpha: 255,
                    visible: true,
                    movie: None,
                    seq: None,
                });
            }
            Load { name, file, position } => {
                let Some(layer) = self.named_layers.pending.get_mut(name) else {
                    log::warn!("命名图层未定义：{name}");
                    return;
                };
                layer.resource = if file == "*" { String::new() } else { file.clone() };
                layer.movie = None;
                if let Some([x, y]) = position {
                    layer.x = *x;
                    layer.y_off = y.saturating_neg();
                }
            }
            MoveOfs { name, dx, dy, duration, target_alpha } => {
                if let Some(layer) = self.named_layers.pending.get_mut(name) {
                    let end_x = layer.x.saturating_add(*dx);
                    let end_y = layer.y_off.saturating_sub(*dy);
                    if *duration == 0 {
                        layer.x = end_x;
                        layer.y_off = end_y;
                        if let Some(a) = target_alpha {
                            layer.alpha = *a;
                        }
                        self.named_layers.commit();
                    } else {
                        let start_x = layer.x;
                        let start_y = layer.y_off;
                        let start_alpha = layer.alpha;
                        self.layer_anims.retain(|a| a.target != LayerTarget::Named(name.clone()));
                        self.layer_anims.push(LayerMoveAnim {
                            target: LayerTarget::Named(name.clone()),
                            start_x,
                            start_y,
                            end_x,
                            end_y,
                            start_alpha,
                            end_alpha: *target_alpha,
                            duration: (*duration).max(1),
                            elapsed: 0,
                        });
                    }
                } else {
                    log::debug!("@moveofs 目标图层未定义，跳过：{name}");
                }
            }
            Finish { name } => {
                self.named_layers.pending.remove(name);
                self.layer_anims.retain(|a| a.target != LayerTarget::Named(name.clone()));
            }
            FinishAll => {
                self.named_layers.pending.clear();
                self.layer_anims.retain(|a| !matches!(a.target, LayerTarget::Named(_)));
            }
            Update => {
                // @update 与 .stage 都会提交脚本预设的立绘。动画逐帧提交仍直接用 commit。
                let old_stage = self.stage_snapshot();
                self.named_layers.commit();
                self.begin_transition(old_stage, true);
            }
        }
    }

    // 台词前可直接 load 正号槽而不再 stage。首次行内调用时消费该槽，
    // 避免下一次 stage 把已换走的表情再带回来。
    fn inline_slot(&mut self, key: i64) -> bool {
        if !self.active_chars.contains_key(&key) {
            self.char_available(key);
            if !self.active_chars.contains_key(&key) { return false; }
            self.pending_chars.remove(&key);
        }
        true
    }

    // stage_layers 也保留了一份已提交的槽；替换资源前按旧键定位它。
    fn edit_inline(&mut self, key: i64, edit: impl FnOnce(&mut SceneStand)) -> bool {
        if !self.inline_slot(key) { return false; }
        let active = self.active_chars.get_mut(&key).unwrap();
        let copy = self.stands.iter_mut().find(|s| s.z == active.z && s.resource == active.resource);
        edit(active);
        if let Some(copy) = copy { copy.clone_from(active); }
        true
    }

    pub fn char_move_to(&mut self, id: i64, x: i32, y: i32) -> bool {
        self.edit_inline(id.saturating_abs(), |s| { s.x = x; s.y_off = y.saturating_neg(); })
    }

    pub fn char_set_visible(&mut self, id: i64, visible: bool) -> bool {
        self.edit_inline(id.saturating_abs(), |s| s.visible = visible)
    }

    /// 时长为 10 ms tick，零时长同步提交。
    pub fn char_fade_to(&mut self, id: i64, duration: u32, alpha: u8) -> bool {
        self.start_inline(id, duration, alpha, None)
    }

    pub fn char_replace(&mut self, id: i64, file: &str, duration: u32, alpha: u8) -> bool {
        self.start_inline(id, duration, alpha, Some(file.to_owned()))
    }

    fn start_inline(&mut self, id: i64, duration: u32, target: u8, replacement: Option<String>) -> bool {
        let id = id.saturating_abs();
        if !self.inline_slot(id) { return false; }
        let start = self.active_chars[&id].alpha;
        self.inline_fades.retain(|a| a.id != id);
        let fade = InlineFade { id, start, target, duration, elapsed: 0, replacement };
        if duration == 0 { self.commit_inline(fade); } else { self.inline_fades.push(fade); }
        true
    }

    fn commit_inline(&mut self, fade: InlineFade) {
        self.edit_inline(fade.id, |s| {
            s.alpha = fade.target;
            if let Some(file) = fade.replacement {
                s.resource = file;
                s.movie = None;
                s.seq = None;
            }
        });
    }

    pub fn finish_inline_char_ops(&mut self) {
        while let Some(fade) = self.inline_fades.pop() { self.commit_inline(fade); }
    }

    fn tick_inline(&mut self) {
        for i in (0..self.inline_fades.len()).rev() {
            let a = &mut self.inline_fades[i];
            a.elapsed += 1;
            if a.elapsed == a.duration {
                let fade = self.inline_fades.swap_remove(i);
                self.commit_inline(fade);
            } else {
                let end = if a.replacement.is_some() { 0 } else { a.target };
                let alpha = (u64::from(a.start) * u64::from(a.duration - a.elapsed)
                    + u64::from(end) * u64::from(a.elapsed)) / u64::from(a.duration);
                let id = a.id;
                self.edit_inline(id, |s| s.alpha = alpha as u8);
            }
        }
    }

    pub fn char_load(&mut self, id: i64, file: &str) {
        self.char_load_ex(id, file, None);
    }
    pub fn char_load_ex(&mut self, id: i64, file: &str, position: Option<[i32; 2]>) {
        let key = id.abs();
        let entry = self.pending_chars.entry(key).or_default();
        entry.resource = (file != "*").then(|| file.to_string());
        entry.movie = None;
        entry.seq = None;
        if let Some([x, y]) = position {
            entry.x = x;
            entry.y_off = y.saturating_neg();
        }
    }
    pub fn char_pos(&mut self, id: i64, x: i64, y: i64) {
        let key = id.abs();
        let entry = self.pending_chars.entry(key).or_default();
        entry.x = x as i32;
        entry.y_off = (-y) as i32;
    }
    pub fn char_keep(&mut self, id: i64) {
        let key = id.abs();
        if let Some(active) = self.active_chars.get(&key).cloned() {
            self.pending_chars.insert(
                key,
                PendingChar {
                    resource: (!active.resource.is_empty()).then_some(active.resource),
                    x: active.x,
                    y_off: active.y_off,
                    z_override: Some(active.z),
                    alpha: active.alpha,
                    visible: active.visible,
                    movie: active.movie,
                    seq: active.seq,
                },
            );
        }
    }
    /// 先行篇 0x437a60：只改待上屏那份的层级，与 `pos` 走同一份数据，下次 `.stage` 才生效。
    pub fn char_order(&mut self, id: i64, z: i64) {
        self.pending_chars.entry(id.abs()).or_default().z_override = Some(z);
    }
    /// 先行篇 0x436b30：立即删掉一段槽位（连同待上屏的内容），首参为 0 时全清（0x436e40）。
    pub fn char_clear(&mut self, from: i64, to: i64) {
        let (a, mut b) = (from.saturating_abs(), to.saturating_abs());
        if b == 0 { b = a; }
        let range = if from == 0 { 0..=i64::MAX } else { a.min(b)..=a.max(b) };
        self.finish_inline_char_ops();
        self.pending_chars.retain(|id, _| !range.contains(id));
        let stands = &mut self.stands;
        self.active_chars.retain(|id, gone| {
            if !range.contains(id) { return true; }
            stands.retain(|s| s.z != gone.z || s.resource != gone.resource);
            false
        });
    }
    pub fn char_order2(&mut self, id: i64, z: i64) {
        let key = id.abs();
        let entry = self.pending_chars.entry(key).or_default();
        entry.z_override = Some(z);
        if let Some(active) = self.active_chars.get_mut(&key) {
            active.z = z;
        }
    }
    pub fn char_available(&mut self, id: i64) {
        let key = id.abs();
        if let Some(pc) = self.pending_chars.get(&key).cloned() {
            if pc.resource.is_some() || pc.movie.is_some() {
                let stand = SceneStand {
                    resource: pc.resource.unwrap_or_default(),
                    x: pc.x,
                    y_off: pc.y_off,
                    z: pc.z_override.unwrap_or(key),
                    alpha: pc.alpha,
                    visible: pc.visible,
                    movie: pc.movie,
                    seq: pc.seq,
                };
                self.active_chars.insert(key, stand);
            }
        }
    }
    pub fn char_seq(&mut self, id: i64, play: bool, count: i64, fps: i64) {
        let key = id.abs();
        if !play {
            if let Some(seq) = self.pending_chars.get_mut(&key).and_then(|p| p.seq.as_mut()) {
                seq.playing = false;
            }
            if let Some(seq) = self.active_chars.get_mut(&key).and_then(|a| a.seq.as_mut()) {
                seq.playing = false;
            }
            return;
        }
        let entry = self.pending_chars.entry(key).or_default();
        // 同参数重复下达时原程序不重启（0x411d0c 比较帧数、速度后跳过）。
        if let Some(seq) = &mut entry.seq {
            if seq.count == count && seq.fps == fps {
                seq.playing = true;
                return;
            }
        }
        let Some(resource) = entry.resource.clone() else {
            log::warn!(".char seq {id}：立绘未载入图像");
            return;
        };
        match FrameSeq::from_resource(&resource, count, fps) {
            Some(seq) => entry.seq = Some(seq),
            None => log::warn!(".char seq {id}：{resource} 不是连号帧文件名"),
        }
    }
    /// 推进所有 `.char seq` 动画，换帧时同步改写已上屏立绘的文件名。
    fn tick_frame_seqs(&mut self) {
        for (_, active) in self.active_chars.iter_mut() {
            let Some(seq) = active.seq.as_mut() else { continue };
            let Some(next) = seq.tick() else { continue };
            let old = std::mem::replace(&mut active.resource, next.clone());
            for stand in self.stands.iter_mut() {
                if stand.z == active.z && stand.resource == old {
                    stand.resource = next.clone();
                    stand.seq = active.seq.clone();
                }
            }
        }
    }
    pub fn char_movie(&mut self, target: &str, file: &str) {
        let movie = (!file.is_empty() && file != "*").then(|| file.to_string());
        if let Some(name) = target.strip_prefix("@@").or_else(|| target.strip_prefix('@')) {
            if let Some(layer) = self.named_layers.pending.get_mut(name) {
                layer.movie = movie;
            } else {
                log::warn!("图层内嵌视频目标未定义：{target} ({file})");
            }
        } else if let Ok(id) = target.parse::<i64>() {
            let key = id.abs();
            self.pending_chars.entry(key).or_default().movie = movie.clone();
            if let Some(active) = self.active_chars.get_mut(&key) {
                active.movie = movie;
            }
        } else {
            log::warn!("无法识别的图层内嵌视频目标：{target} ({file})");
        }
    }
    pub fn char_blendrate(&mut self, target: &str, rate: u8) {
        if let Some(name) = target.strip_prefix("@@").or_else(|| target.strip_prefix('@')) {
            if let Some(layer) = self.named_layers.pending.get_mut(name) {
                layer.alpha = rate;
                self.named_layers.commit();
            }
        } else if let Ok(id) = target.parse::<i64>() {
            let key = id.abs();
            self.pending_chars.entry(key).or_default().alpha = rate;
            if let Some(active) = self.active_chars.get_mut(&key) {
                active.alpha = rate;
            }
        }
    }
    pub fn char_visible(&mut self, target: &str, visible: bool) {
        if let Some(name) = target.strip_prefix("@@").or_else(|| target.strip_prefix('@')) {
            if let Some(layer) = self.named_layers.pending.get_mut(name) {
                layer.visible = visible;
                self.named_layers.commit();
            }
        } else if let Ok(id) = target.parse::<i64>() {
            let key = id.abs();
            self.pending_chars.entry(key).or_default().visible = visible;
            if let Some(active) = self.active_chars.get_mut(&key) {
                active.visible = visible;
            }
        }
    }
    pub fn char_moveofs(
        &mut self,
        id: i64,
        dx: i32,
        dy: i32,
        duration: u32,
        target_alpha: Option<u8>,
    ) {
        let key = id.abs();
        let Some(active) = self.active_chars.get_mut(&key) else {
            if let Some(pc) = self.pending_chars.get_mut(&key) {
                pc.x = pc.x.saturating_add(dx);
                pc.y_off = pc.y_off.saturating_sub(dy);
                if let Some(a) = target_alpha {
                    pc.alpha = a;
                }
            }
            return;
        };
        let end_x = active.x.saturating_add(dx);
        let end_y = active.y_off.saturating_sub(dy);
        if duration == 0 {
            active.x = end_x;
            active.y_off = end_y;
            if let Some(a) = target_alpha {
                active.alpha = a;
            }
        } else {
            let start_x = active.x;
            let start_y = active.y_off;
            let start_alpha = active.alpha;
            self.layer_anims.retain(|a| a.target != LayerTarget::Char(key));
            self.layer_anims.push(LayerMoveAnim {
                target: LayerTarget::Char(key),
                start_x,
                start_y,
                end_x,
                end_y,
                start_alpha,
                end_alpha: target_alpha,
                duration: duration.max(1),
                elapsed: 0,
            });
        }
    }
    pub fn scroll_xf(&mut self, s: &eden_formats::script::ScrollXf) {
        // Perseus 0x402a3c, 0x40292f, 0x454664: duration is in 100 Hz ticks.
        let ticks = s.duration.clamp(1, u32::MAX as i64) as u32;
        self.set_win(Some(s.bg_x0), Some(s.bg_y0));
        self.fg_x = s.fg_x0;
        self.fg_y = s.fg_y0;
        self.scroll = Some(ScrollAnim::Xf {
            bg_x0: s.bg_x0,
            bg_y0: s.bg_y0,
            bg_x1: s.bg_x1,
            bg_y1: s.bg_y1,
            fg_x0: s.fg_x0,
            fg_y0: s.fg_y0,
            fg_x1: s.fg_x1,
            fg_y1: s.fg_y1,
            mode: s.mode,
            ticks,
            t: 0,
        });
    }
    pub fn scroll_vh(&mut self, vertical: bool, target: i64, speed: i64) {
        let (x, y) = self.win();
        self.scroll = Some(
            if vertical {
                ScrollAnim::V {
                    src: y,
                    target,
                    speed,
                    t: 0,
                }
            } else {
                ScrollAnim::H {
                    src: x,
                    target,
                    speed,
                    t: 0,
                }
            },
        );
    }
    pub fn scroll_xy(&mut self, tx: i64, ty: i64, speed: i64) {
        let (x, y) = self.win();
        self.scroll = Some(ScrollAnim::Xy {
            src_x: x,
            src_y: y,
            tx,
            ty,
            speed,
            t: 0,
        });
    }
    pub fn end_scroll(&mut self, flag: bool) -> bool {
        if self.scroll.is_none() {
            return false;
        }
        if flag {
            self.finish_scroll();
        }
        true
    }
    pub fn finish_scroll(&mut self) {
        if let Some(sa) = self.scroll.take() {
            let (bg_x, bg_y) = self.win();
            match sa {
                ScrollAnim::V { target, .. } => self.set_win(Some(bg_x), Some(target)),
                ScrollAnim::H { target, .. } => self.set_win(Some(target), Some(bg_y)),
                ScrollAnim::Xy { tx, ty, .. } => self.set_win(Some(tx), Some(ty)),
                ScrollAnim::Xf {
                    bg_x1,
                    bg_y1,
                    fg_x1,
                    fg_y1,
                    ..
                } => {
                    self.set_win(Some(bg_x1), Some(bg_y1));
                    self.fg_x = fg_x1;
                    self.fg_y = fg_y1;
                }
            }
        }
    }
    /// `.shakeScreen 模式 幅度 时长`。模式取首字母（ef first 0x4d9bf0 的跳转表）：
    /// `Z` 缩放、`V` 竖、`H` 横、`O` 旋转，其它（`R`、数字等）随机方向。时长取绝对值；
    /// 随机模式下时长不为正时改用九个方向（含不动）随机。
    pub fn shake_screen(&mut self, mode: &str, amt: i64, dur: i64) {
        let mode = match mode.as_bytes().first().map(|b| b.to_ascii_uppercase()) {
            Some(b'Z') => ShakeMode::Zoom,
            Some(b'V') => ShakeMode::Vertical,
            Some(b'H') => ShakeMode::Horizontal,
            Some(b'O') => ShakeMode::Rotate,
            _ => ShakeMode::Random,
        };
        let nine = mode == ShakeMode::Random && dur <= 0;
        let (dx, dy) = match mode {
            ShakeMode::Random if nine => random_shake_direction9(amt),
            ShakeMode::Random => random_shake_direction(amt),
            ShakeMode::Zoom | ShakeMode::Rotate => (0.0, 0.0),
            ShakeMode::Vertical => (0.0, amt as f32),
            ShakeMode::Horizontal => (amt as f32, 0.0),
        };
        self.shake = Some(Shake {
            mode,
            amt,
            // 0x4d9c8f / 0x5353a0：单位 10ms，与 100Hz 的 VM 调度器一致。
            ticks_left: dur.saturating_abs(),
            dir_t: 0,
            dx,
            dy,
            zoomed: mode == ShakeMode::Zoom,
            nine,
            angle: if mode == ShakeMode::Rotate { random_shake_angle(amt) } else { 0.0 },
        });
    }
    pub fn finish_shake(&mut self) {
        self.shake = None;
    }
    pub fn shake_click_skippable(&self) -> bool {
        self.shake.as_ref().is_some_and(|shake| !matches!(shake.mode, ShakeMode::Zoom))
    }
    pub fn start_firefly(&mut self, count: i64, life: i64) {
        self.start_firefly_prefix("Firefly", count, life);
    }
    pub fn start_firefly_prefix(&mut self, prefix: &str, count: i64, life: i64) {
        self.firefly = Some(Firefly::with_prefix(prefix, count, life));
    }
    pub fn fadeout_effect(&mut self) {
        if let Some(firefly) = &mut self.firefly {
            firefly.fading_out = true;
        }
        if let Some(snow) = &mut self.effect_snow {
            snow.fading_out = true;
        }
        if let Some(snow2) = &mut self.snow2 {
            snow2.fadeout();
        }
        if let Some(rain) = &mut self.rain {
            rain.fading = true;
        }
        if let Some(cutin) = &mut self.effect_cutin {
            cutin.fadeout();
        }
    }
    pub(crate) fn start_walk(&mut self, next: crate::stage_fx::WalkScroll) {
        let previous = self.walk.take().filter(|w| self.resume_walk && w.same_motion(&next));
        self.end_effect();
        self.walk = Some(previous.unwrap_or(next));
    }
    pub fn end_effect(&mut self) {
        self.resume_walk = false;
        self.cross_fade = None;
        self.firefly = None;
        self.walk = None;
        self.effect_cutin = None;
        self.effect_snow = None;
        self.snow2 = None;
        self.rain = None;
    }
    pub fn start_rain(&mut self) {
        self.end_effect();
        self.rain = Some(crate::stage_fx::RainEffect::new());
    }
    /// `.effect Snow` / `.effect SnowH`：50 个 snowS/M/L 粒子（ef first 0x50be70，SnowH 0x542320
    /// 只是换了贴图载入方式，运动相同）；参数一律不用（latter 0x46002d 同样无参）。
    pub fn start_effect_snow(&mut self) {
        self.end_effect();
        self.effect_snow = Some(SnowEffect::new(rand_u32));
    }
    pub fn start_snow2(&mut self, effect: crate::stage_fx::Snow2Effect) {
        if let Some(current) = &mut self.snow2 {
            if current.same_kind(&effect) && !current.fading {
                current.target = effect.target;
                return;
            }
        }
        self.end_effect();
        self.snow2 = Some(effect);
    }
    pub fn skip_effects(&self) -> bool {
        self.skipping
    }
    pub fn start_effect_cutin(&mut self, cutin: crate::stage_fx::EffectCutin) {
        self.end_effect();
        self.effect_cutin = Some(cutin);
    }
    pub fn start_snow(&mut self) {
        self.snow = Some(SnowEffect::new(rand_u32));
    }
    pub fn fadeout_snow(&mut self) {
        if let Some(snow) = &mut self.snow {
            snow.fading_out = true;
        }
    }
    pub fn end_effect2(&mut self) {
        self.snow = None;
    }
    pub fn tick(&mut self) {
        if let Some(effect) = &mut self.cross_fade {
            effect.tick();
        }
        self.tick_frame_seqs();
        if !self.layer_anims.is_empty() {
            let mut named_dirty = false;
            let mut i = 0;
            while i < self.layer_anims.len() {
                let anim = &mut self.layer_anims[i];
                anim.elapsed = anim.elapsed.saturating_add(1);
                let frac = (anim.elapsed as f32 / anim.duration.max(1) as f32).clamp(0.0, 1.0);
                let nx = anim.start_x + ((anim.end_x - anim.start_x) as f32 * frac).round() as i32;
                let ny = anim.start_y + ((anim.end_y - anim.start_y) as f32 * frac).round() as i32;
                let na = anim.end_alpha.map(|end_a| {
                    let s = anim.start_alpha as f32;
                    let e = end_a as f32;
                    (s + (e - s) * frac).round().clamp(0.0, 255.0) as u8
                });
                let done = anim.elapsed >= anim.duration;
                let target = anim.target.clone();
                match target {
                    LayerTarget::Named(ref name) => {
                        if let Some(layer) = self.named_layers.pending.get_mut(name) {
                            layer.x = nx;
                            layer.y_off = ny;
                            if let Some(a) = na {
                                layer.alpha = a;
                            }
                            named_dirty = true;
                        }
                    }
                    LayerTarget::Char(key) => {
                        if let Some(active) = self.active_chars.get_mut(&key) {
                            active.x = nx;
                            active.y_off = ny;
                            if let Some(a) = na {
                                active.alpha = a;
                            }
                        }
                    }
                }
                if done {
                    self.layer_anims.remove(i);
                } else {
                    i += 1;
                }
            }
            if named_dirty {
                self.named_layers.commit();
            }
        }
        self.tick_inline();
        if !self.msg_type_paused {
            if let Some(msg) = &mut self.message {
                msg.type_tick();
            }
        }
        if let Some(tr) = &mut self.active_tr {
            tr.t += 1;
            if tr.t >= tr.spec.frames {
                self.active_tr = None;
                self.prev_bg = None;
                self.prev_stage = None;
            }
        }
        if let Some(tr) = &mut self.panel_tr {
            tr.t = tr.t.saturating_add(1);
            if tr.t >= 256 / tr.speed {
                self.panel_tr = None;
            }
        }
        if let Some(sa) = self.scroll.clone() {
            let next_t = sa.t() + 1;
            let next = match sa {
                ScrollAnim::V { src, target, speed, .. } => {
                    let v = src + speed * next_t as i64 / 10;
                    let reached = if speed <= 0 { v <= target } else { v >= target };
                    if reached {
                        self.set_win(None, Some(target));
                        None
                    } else {
                        self.set_win(None, Some(v));
                        Some(ScrollAnim::V {
                            src,
                            target,
                            speed,
                            t: next_t,
                        })
                    }
                }
                ScrollAnim::H { src, target, speed, .. } => {
                    let v = src + speed * next_t as i64 / 10;
                    let reached = if speed <= 0 { v <= target } else { v >= target };
                    if reached {
                        self.set_win(Some(target), None);
                        None
                    } else {
                        self.set_win(Some(v), None);
                        Some(ScrollAnim::H {
                            src,
                            target,
                            speed,
                            t: next_t,
                        })
                    }
                }
                ScrollAnim::Xy { src_x, src_y, tx, ty, speed, .. } => {
                    let d = speed * next_t as i64 / 10;
                    let dx = (tx - src_x).abs();
                    let dy = (ty - src_y).abs();
                    let major = dx.max(dy);
                    if major == 0 || d >= major {
                        self.set_win(Some(tx), Some(ty));
                        None
                    } else {
                        let sx = if tx < src_x { -1 } else { 1 };
                        let sy = if ty < src_y { -1 } else { 1 };
                        let (nx, ny) = if dx <= dy {
                            (src_x + d * dx / dy * sx, src_y + d * sy)
                        } else {
                            (src_x + d * sx, src_y + d * dy / dx * sy)
                        };
                        self.set_win(Some(nx), Some(ny));
                        Some(ScrollAnim::Xy {
                            src_x,
                            src_y,
                            tx,
                            ty,
                            speed,
                            t: next_t,
                        })
                    }
                }
                ScrollAnim::Xf {
                    bg_x0,
                    bg_y0,
                    bg_x1,
                    bg_y1,
                    fg_x0,
                    fg_y0,
                    fg_x1,
                    fg_y1,
                    mode,
                    ticks,
                    ..
                } => {
                    if next_t >= ticks {
                        self.set_win(Some(bg_x1), Some(bg_y1));
                        self.fg_x = fg_x1;
                        self.fg_y = fg_y1;
                        None
                    } else {
                        // 0x434dec..0x434e27: apply the same easing on both
                        // planes, then truncate the absolute position (0x4cd075).
                        let p = next_t as f64 / ticks as f64;
                        let frac = match mode {
                            1 => p * p,
                            2 => 2.0 * p - p * p,
                            _ => p,
                        };
                        let at = |a: i64, b: i64| (a as f64 + (b as f64 - a as f64) * frac) as i64;
                        self.set_win(Some(at(bg_x0, bg_x1)), Some(at(bg_y0, bg_y1)));
                        self.fg_x = at(fg_x0, fg_x1);
                        self.fg_y = at(fg_y0, fg_y1);
                        Some(ScrollAnim::Xf {
                            bg_x0,
                            bg_y0,
                            bg_x1,
                            bg_y1,
                            fg_x0,
                            fg_y0,
                            fg_x1,
                            fg_y1,
                            mode,
                            ticks,
                            t: next_t,
                        })
                    }
                }
            };
            self.scroll = next;
        }
        if let Some(sh) = &mut self.shake {
            sh.ticks_left -= 1;
            if sh.ticks_left <= 0 {
                self.shake = None;
            } else {
                sh.dir_t += 1;
                if sh.dir_t >= 3 {
                    sh.dir_t = 0;
                    match sh.mode {
                        ShakeMode::Random if sh.nine => {
                            (sh.dx, sh.dy) = random_shake_direction9(sh.amt);
                        }
                        ShakeMode::Random => {
                            (sh.dx, sh.dy) = random_shake_direction(sh.amt);
                        }
                        ShakeMode::Rotate => {
                            sh.angle = random_shake_angle(sh.amt);
                        }
                        ShakeMode::Vertical => {
                            sh.dy = -sh.dy;
                            if sh.dy == 0.0 {
                                sh.dy = sh.amt as f32;
                            }
                        }
                        ShakeMode::Horizontal => {
                            sh.dx = -sh.dx;
                            if sh.dx == 0.0 {
                                sh.dx = sh.amt as f32;
                            }
                        }
                        ShakeMode::Zoom => {
                            sh.zoomed = !sh.zoomed;
                        }
                    }
                }
            }
        }
        if self.effect_tick {
            if let Some(firefly) = &mut self.firefly {
                if !firefly.tick() {
                    self.firefly = None;
                }
            }
            if let Some(snow) = &mut self.snow {
                if !snow.tick() {
                    self.snow = None;
                }
            }
            if let Some(snow) = &mut self.effect_snow {
                if !snow.tick() {
                    self.effect_snow = None;
                }
            }
            if let Some(snow2) = &mut self.snow2 {
                if !snow2.tick() {
                    self.snow2 = None;
                }
            }
            if self.rain.as_mut().is_some_and(|rain| !rain.tick()) {
                self.rain = None;
            }
        }
        if let Some(cutin) = &mut self.effect_cutin {
            if let Some(sound) = cutin.tick() {
                self.pending_sounds.push(sound);
            }
            if cutin.finished() {
                self.effect_cutin = None;
            }
        }
        if self.frame.as_deref() == Some(crate::stage_fx::FINDER_FRAME) {
            self.finder.tick();
        }
        if let Some(rotation) = &mut self.rotation { rotation.tick(self.skipping); }
        if self.effect_tick {
            if let Some(walk) = &mut self.walk { walk.tick(); }
        }
    }
    fn set_win(&mut self, x: Option<i64>, y: Option<i64>) {
        if let Some(bg) = &mut self.bg {
            if let Some(x) = x {
                bg.win_x = x;
            }
            if let Some(y) = y {
                bg.win_y = y;
            }
        }
    }
    /// 单页回看只取画面变量，不允许回看条目的滤镜字段注入其他存档状态。
    pub(crate) fn from_message_view(view: &eden_vm::MessageView) -> Self {
        use crate::image_fx::LayerKind;
        use eden_vm::host::StageFilters;
        let mut fields = std::collections::BTreeMap::from([
            ("stage_BGFilename".into(), view.bg.clone()),
            ("stage_BGX".into(), view.bg_x.clone()),
            ("stage_BGY".into(), view.bg_y.clone()),
            ("panel_Mode".into(), view.panel_mode.clone()),
        ]);
        for (key, value) in &view.filters {
            if StageFilters::SCREEN_KEYS.contains(&key.as_str())
                || StageFilters::OVERLAY_KEYS.contains(&key.as_str())
                || StageFilters::HSV_KEYS.contains(&key.as_str())
            {
                fields.insert(key.clone(), value.clone());
            }
        }
        let mut scene = Self::rebuild_from_system(&fields);
        scene.panel_override = (!view.panel_resource.is_empty() && view.panel_resource != "*")
            .then(|| view.panel_resource.clone());
        scene.fg_layers = view.fg.iter()
            .filter(|name| !name.is_empty() && *name != "*")
            .map(|name| scene.fx_name(name, LayerKind::Foreground, None)).collect();
        scene.fg_x = view.fg_x.parse().unwrap_or(0);
        scene.fg_y = view.fg_y.parse().unwrap_or(0);
        scene.stands = view.stands.iter()
            .filter(|s| !s.resource.is_empty() && s.resource != "*")
            .map(|s| SceneStand {
                resource: scene.fx_name(&s.resource, LayerKind::Stand, None),
                x: s.x, y_off: s.y_off, z: s.z, alpha: s.alpha,
                visible: true, movie: None, seq: None,
            }).collect();
        scene.stands.sort_by_key(|s| s.z);
        scene
    }

    pub fn rebuild_from_system(
        system: &std::collections::BTreeMap<String, String>,
    ) -> Scene {
        let g = |k: &str| system.get(k).cloned().unwrap_or_default();
        let mut s = Scene::default();
        s.filters = eden_vm::host::StageFilters::from_system(system);
        let frame = g("frameFilename");
        if !frame.is_empty() && frame != "*" {
            s.frame = Some(frame);
        }
        if let Ok(centis) = g("frameParam").trim().parse::<i64>() {
            if centis >= 0 {
                s.finder.centis = centis;
                s.finder_written = s.finder.seconds();
            }
        }
        let stage_tokens = g("stage_Tokens");
        if !stage_tokens.is_empty() {
            let tokens: Vec<String> = stage_tokens.split(' ').map(str::to_string).collect();
            if let Ok(native) = eden_formats::native_stage::parse(&tokens) {
                s.stage_native(&native);
                s.active_tr = None;
                s.prev_bg = None;
                s.prev_stage = None;
            }
        }
        if s.bg.is_none() {
            let bg = g("stage_BGFilename");
            if !bg.is_empty() && bg != "*" {
                s.stage(
                    &bg,
                    g("stage_BGX").parse().unwrap_or(0),
                    g("stage_BGY").parse().unwrap_or(0),
                );
                s.active_tr = None;
                s.prev_bg = None;
                s.prev_stage = None;
            }
        }
        s.set_transition(
            g("tr_Method").parse().unwrap_or(0),
            system.get("tr_Mask").filter(|v| !v.is_empty() && *v != "*").cloned(),
            g("tr_Param").parse().unwrap_or(0),
        );
        s.panel_mode = g("panel_Mode").parse().unwrap_or(0);
        if let Some(value) = system.get(crate::stage_fx::WalkScroll::SAVE_KEY) {
            if let Some(walk) = crate::stage_fx::WalkScroll::restore(value) {
                s.walk = Some(walk);
            } else {
                log::warn!("存档卷轴状态无效");
            }
        }
        if let Some(value) = system.get(NamedLayers::SAVE_KEY) {
            match ron::from_str(value) {
                Ok(layers) => s.named_layers = layers,
                Err(error) => log::warn!("无法恢复存档命名图层：{error}"),
            }
        }
        if let Some(value) = system.get(Self::ACTIVE_CHARS_SAVE_KEY) {
            match ron::from_str(value) {
                Ok(chars) => s.active_chars = chars,
                Err(error) => log::warn!("无法恢复存档活动立绘图层：{error}"),
            }
        }
        s.restore_effects(system);
        s
    }

    fn restore_effects(&mut self, fields: &std::collections::BTreeMap<String,String>) {
        let get = |k: &str| fields.get(k).map_or("", String::as_str);
        let num = |k: &str, default| get(k).parse::<i64>().unwrap_or(default);
        let file = get("eff_Filename");
        let valid = !file.is_empty() && file != "*";
        let count = num("eff_Count",0);
        let speed = num("eff_Speed",0);
        match get("eff_Method") {
            "CrossFade" | "CrossFade2" => {
                self.cross_fade = BackgroundCrossFade::parse(file, count, speed);
            }
            "Firefly" => self.start_firefly_prefix(
                if valid { file } else { "Firefly" }, num("eff_Count",45), num("eff_Speed",6000),
            ),
            "Snow" | "SnowH" => self.start_effect_snow(),
            "Rain" => self.start_rain(),
            kind @ ("Snow2" | "Snow2H" | "Snow2HR") => {
                if let Some(fx) = crate::stage_fx::Snow2Effect::new(kind,file,count,speed) {
                    self.start_snow2(fx);
                }
            }
            "Cutin" if valid => {
                let (w,h) = crate::stage_fx::canvas();
                let dim = |key, fallback| get(key).parse::<i32>().ok()
                    .filter(|n| (1..=65536).contains(n)).unwrap_or(fallback);
                self.start_effect_cutin(crate::stage_fx::EffectCutin::new(
                    file, dim("eff_Width", w), dim("eff_Height", h), count, speed,
                ));
            }
            _ => {}
        }
        if matches!(get("eff2_Method"), "Snow" | "SnowH") { self.start_snow(); }
    }

    pub fn transition_alpha(&self) -> f32 {
        match &self.active_tr {
            None => 1.0,
            Some(tr) if tr.spec.frames == 0 => 1.0,
            Some(tr) => tr.t as f32 / tr.spec.frames as f32,
        }
    }
    pub fn shake_offset(&self) -> (f32, f32) {
        self.shake.as_ref().map(|s| (s.dx, s.dy)).unwrap_or((0.0, 0.0))
    }
    /// 旋转震屏的当前角度（弧度），没有时为 0。
    pub fn shake_rotation(&self) -> f32 {
        self.shake.as_ref().map_or(0.0, |s| s.angle)
    }
    pub fn shake_visual(&self) -> (f32, f32, bool, f32) {
        self.shake
            .as_ref()
            .map(|s| (s.dx, s.dy, s.zoomed, s.amt.max(0) as f32))
            .unwrap_or((0.0, 0.0, false, 0.0))
    }
}
/// 原程序 `.transition <kind> <mask> <speed>` 计时公式（100 Hz 舞台时钟，`yorino.exe` `0x43df8b`）：
/// 每 tick 进度 `progress = elapsed_ticks * speed / 10`；
/// `kind == 0`（交叉淡化）满值 256（`0x43ca5f`）→ `ceil(2560 / speed)` ticks；
/// `kind == 1`（遮罩过渡）满值 512（`0x43cd1d`）→ `ceil(5120 / speed)` ticks。
/// 例如 `T 0 40` 为 64 ticks（640 ms）、`T 0 30` 为 86 ticks（860 ms）、`T 0 900` 为 3 ticks（30 ms）。
fn transition_duration_ticks(kind: i64, speed: u32) -> u32 {
    crate::transition::duration(kind, speed, crate::stage_fx::canvas())
}
fn rand_u32() -> u32 {
    use std::cell::Cell;
    thread_local! {
        static STATE : Cell < u32 > = Cell::new(1);
    }
    STATE
        .with(|s| {
            let x = s.get().wrapping_mul(214013).wrapping_add(2531011);
            s.set(x);
            (x >> 16) & 0x7fff
        })
}
/// 模式 13：九个方向（含原地）等概率（ef first 0x4e14d5）。
fn random_shake_direction9(amt: i64) -> (f32, f32) {
    let a = amt as f32;
    const DIRS: [(f32, f32); 9] = [
        (0.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 0.0), (1.0, -1.0),
        (1.0, 1.0), (-1.0, 0.0), (-1.0, -1.0), (-1.0, 1.0),
    ];
    let (x, y) = DIRS[(rand_u32() % 9) as usize];
    (x * a, y * a)
}
/// 模式 9：在 `[-amt, amt)` 度里随机取一个角度（ef first 0x4e2b73，按度换算成弧度）。
fn random_shake_angle(amt: i64) -> f32 {
    let amt = amt.unsigned_abs().clamp(1, i32::MAX as u64) as i64;
    let deg = (rand_u32() as i64 % (2 * amt)) - amt;
    (deg % 180) as f32 / 180.0 * std::f32::consts::PI
}
fn random_shake_direction(amt: i64) -> (f32, f32) {
    let a = amt as f32;
    match rand_u32() % 8 {
        0 => (a, a),
        1 => (a, 0.0),
        2 => (-a, -a),
        3 => (-a, 0.0),
        4 => (a, -a),
        5 => (0.0, -a),
        6 => (-a, a),
        _ => (0.0, a),
    }
}

#[cfg(test)]
mod compat_scene_tests {
    #[test]
    fn shake_duration_uses_centiseconds_for_both_signs() {
        for (mode, duration, seconds) in [("O", 200, 2), ("R", -1000, 10)] {
            let mut scene = super::Scene::default();
            scene.shake_screen(mode, 30, duration);
            for _ in 1..seconds * eden_vm::Scheduler::DEFAULT_TPS {
                scene.tick();
            }
            assert!(scene.shake.is_some());
            scene.tick();
            assert!(scene.shake.is_none());
        }
    }

    #[test]
    fn scroll_xf_uses_native_ticks_and_eases_both_planes() {
        for (mode, x, y) in [(0, 50, 860), (1, 25, 1207), (2, 75, 512)] {
            let mut scene = super::Scene::default();
            scene.stage("bg.png", 0, 0);
            scene.scroll_xf(&eden_formats::script::ScrollXf {
                bg_x0: 0, bg_y0: 1555, bg_x1: 100, bg_y1: 165,
                fg_x0: 0, fg_y0: 1555, fg_x1: 100, fg_y1: 165,
                duration: 700, mode,
            });
            for _ in 0..350 { scene.tick(); }
            assert_eq!(scene.win(), (x, y));
            assert_eq!((scene.fg_x, scene.fg_y), (x, y));
            for _ in 0..350 { scene.tick(); }
            assert_eq!(scene.win(), (100, 165));
            assert!(scene.scroll.is_none());
        }
    }

    #[test]
    fn reissued_walk_after_dissolve_keeps_only_same_background_and_motion() {
        use crate::stage_fx::WalkScroll;
        let mut scene = super::Scene::default();
        scene.stage("road.png", 0, 0);
        scene.start_walk(WalkScroll::new(60, -8));
        scene.set_transition(0, None, 40);
        scene.stage_layers(scene.bg.clone(), vec![], vec!["face.png".into()], None);
        for _ in 0..100 { scene.tick(); }
        assert!(scene.prev_stage.is_none());
        scene.start_walk(WalkScroll::new(60, -8));
        assert_eq!(scene.walk.as_ref().unwrap().near, -80);
        scene.stage("road.png", 0, 0);
        scene.start_walk(WalkScroll::new(60, 8));
        assert_eq!(scene.walk.as_ref().unwrap().near, 0);
        for _ in 0..100 { scene.tick(); }
        scene.stage("street.png", 0, 0);
        scene.start_walk(WalkScroll::new(60, 8));
        assert_eq!(scene.walk.as_ref().unwrap().near, 0);
    }

    #[test]
    fn outgoing_clip_survives_only_until_dissolve_finishes() {
        let mut scene = super::Scene::default();
        scene.fg_layers.push("outgoing.png".into());
        scene.set_transition(0, None, 40);
        scene.stage("next.png", 0, 0);
        assert!(scene.clip_in_transition("outgoing.png"));
        assert!(!scene.clip_in_transition("unrelated.png"));
        for _ in 0..64 { scene.tick(); }
        assert!(!scene.clip_in_transition("outgoing.png"));
    }

    #[test]
    fn cutin_fadeout_skips_hold_without_interrupting_entry() {
        for fade_during_entry in [true, false] {
            let mut scene = super::Scene::default();
            scene.start_effect_cutin(crate::stage_fx::EffectCutin::new(
                "slide.png", 800, 300, -1, 1000,
            ));
            if fade_during_entry {
                scene.fadeout_effect();
            } else {
                for _ in 0..100 {
                    scene.tick();
                }
                assert_eq!(scene.effect_cutin.as_ref().unwrap().x, 0);
                scene.fadeout_effect();
            }
            for _ in 0..100 {
                scene.tick();
            }
            assert_eq!(scene.pending_sounds, ["slide.wav"]);
            assert!(scene.effect_cutin.is_none());
        }
    }

    #[test]
    fn rebuild_preserves_mask_for_the_next_transition() {
        let mut vars = std::collections::BTreeMap::from([
            ("stage_BGFilename".into(), "old.png".into()),
            ("tr_Method".into(), "1".into()),
            ("tr_Param".into(), "40".into()),
            ("tr_Mask".into(), "pattern.png".into()),
        ]);
        let mut scene = super::Scene::rebuild_from_system(&vars);
        scene.stage("new.png", 0, 0);
        let spec = scene.active_tr.unwrap().spec;
        assert_eq!((spec.kind, spec.frames), (1, 128));
        assert_eq!(spec.mask.as_deref(), Some("pattern.png"));
        vars.insert("tr_Mask".into(), "*".into());
        assert!(super::Scene::rebuild_from_system(&vars).tr.mask.is_none());
    }

    #[test]
    fn rebuild_applies_filters_before_stage_and_restores_finder() {
        let vars = [
            ("stage_Tokens", "* bg.png 0 0 st.png:[0,5,-8]own.png 2"),
            ("screen_BGFilename","light.png"),
            ("overlay_STFilename","other.png"),
            ("frameFilename","finder.png"),
            ("frameParam","109934"),
        ].map(|(k,v)| (k.to_string(),v.to_string())).into_iter().collect();
        let scene = super::Scene::rebuild_from_system(&vars);
        let (_,bg) = crate::image_fx::split(&scene.bg.unwrap().name).unwrap();
        assert_eq!(bg.screen,"light.png");
        let (_,st) = crate::image_fx::split(&scene.stands[0].resource).unwrap();
        assert_eq!((st.sat,st.val,st.overlay.as_str()),(5,-8,"own.png"));
        assert_eq!(scene.frame.as_deref(),Some("finder.png"));
        assert_eq!(scene.finder.seconds(),1099);
    }

    #[test]
    fn rebuild_restores_active_chars_such_as_filmnoise_overlay() {
        let mut orig = super::Scene::default();
        orig.char_load(-100, "filmnoise_ani_ml.png");
        orig.char_pos(-100, 640, 0);
        orig.stage("[sepia]ev01_1080a01.png", 0, 0);
        assert!(orig.visible_stands().iter().any(|s| s.resource == "filmnoise_ani_ml.png"));

        let mut vars = std::collections::BTreeMap::new();
        vars.insert("stage_BGFilename".into(), "[sepia]ev01_1080a01.png".into());
        vars.insert(
            super::Scene::ACTIVE_CHARS_SAVE_KEY.into(),
            ron::to_string(&orig.active_chars).unwrap(),
        );
        let mut restored = super::Scene::rebuild_from_system(&vars);
        assert!(restored.visible_stands().iter().any(|s| s.resource == "filmnoise_ani_ml.png"));
        // 读档后继续执行 .char keep -100 + .stage 仍能保留噪点层。
        restored.char_keep(-100);
        restored.stage("next_bg.png", 0, 0);
        assert!(restored.visible_stands().iter().any(|s| s.resource == "filmnoise_ani_ml.png"));
    }

    use super::*;
    use eden_formats::script::NamedLayerCommand;

    #[test]
    fn inline_trans_promotes_pending_load_without_leaking_to_next_stage() {
        let mut s = Scene::default();
        s.char_load(-5, "old");
        s.stage("bg", 0, 0);
        s.char_load(6, "new");
        s.char_blendrate("6", 0);
        s.char_pos(6, 350, -50);
        assert!(s.char_fade_to(6, 35, 255));
        assert!(s.char_fade_to(5, 45, 0));
        s.finish_inline_char_ops();
        assert_eq!(s.active_chars[&6].alpha, 255);
        assert_eq!(s.active_chars[&6].y_off, 50);
        assert_eq!(s.active_chars[&5].alpha, 0);
        s.stage("next", 0, 0);
        assert!(s.visible_stands().is_empty());
    }

    #[test]
    fn opaque_inline_expression_keeps_a_backing_layer() {
        let mut s = Scene::default();
        s.char_load(105, "old");
        s.stage_layers(None, vec![], vec![], None);
        s.char_replace(105, "next", 2, 255);
        s.tick();
        let pair = s.visible_stands();
        assert_eq!((pair[0].alpha, pair[1].alpha), (255, 127));
        s.tick();
        s.char_load(106, "new");
        s.char_fade_to(106, 0, 0);
        s.char_fade_to(106, 50, 255);
        for _ in 0..20 { s.tick(); }
        s.char_fade_to(105, 30, 0);
        for _ in 0..29 {
            s.tick();
            assert_eq!(s.visible_stands()[0].alpha, 255);
        }
        s.tick();
        assert_eq!((s.active_chars[&105].alpha, s.active_chars[&106].alpha), (0, 255));
    }

    #[test]
    fn inline_actions_update_committed_slot_and_force_finish() {
        let mut scene = Scene::default();
        assert!(!scene.char_replace(1, "x", 1, 255));
        assert!(!scene.char_fade_to(1, 0, 0));
        assert!(!scene.char_move_to(1, 0, 0));
        assert!(!scene.char_set_visible(1, true));
        scene.char_load(-1, "a");
        scene.stage_layers(None, vec![], vec![], None);
        assert!(scene.char_move_to(1, 30, 15));
        assert!(scene.char_set_visible(-1, false));
        assert!(!scene.visible_stands()[0].visible);
        scene.char_set_visible(1, true);
        scene.char_fade_to(1, 0, 200);
        scene.char_replace(1, "b", 2, 160);
        scene.tick();
        let pair = scene.visible_stands();
        assert_eq!((pair.len(), pair[0].alpha, pair[1].alpha), (2, 100, 80));
        scene.tick();
        assert_eq!(scene.visible_stands().len(), 1);
        assert_eq!(scene.stands[0].resource, "b");
        scene.char_fade_to(1, 4, 0);
        scene.tick();
        assert_eq!(scene.stands[0].alpha, 120);
        scene.finish_inline_char_ops();
        assert_eq!(scene.stands[0].alpha, 0);
        scene.char_replace(1, "c", 10, 255);
        scene.finish_inline_char_ops();
        let s = &scene.active_chars[&1];
        assert_eq!((s.resource.as_str(), s.x, s.y_off, s.alpha), ("c", 30, -15, 255));
        scene.char_replace(1, "d", 0, 123);
        assert_eq!(scene.visible_stands()[0].resource, "d");
    }

    #[test]
    fn particles_use_canvas_and_native_ticks() {
        let saved = crate::stage_fx::canvas();
        for (w,h) in [(800,600),(1024,640),(1280,720)] {
            crate::stage_fx::set_canvas(w,h);
            let mut fire = Firefly::new(30,6000);
            for point in fire.particles.iter().flat_map(|p| p.points) {
                assert!((-w/2..3*w/2).contains(&(point[0] as i32)));
                assert!((-h/2..3*h/2).contains(&(point[1] as i32)));
            }
            fire.particles[0].life = 6000;
            // 沿用原来的首次更新 1 tick，之后每累计 10 tick 更新一次。
            for _ in 0..6000 { fire.tick(); }
            assert_eq!(fire.particles[0].age,5991);
            fire.tick();
            assert_eq!(fire.particles[0].age,0);

            let mut seed = 1u32;
            let mut snow = SnowEffect::new(|| {
                seed = seed.wrapping_mul(214013).wrapping_add(2531011);
                (seed >> 16) & 0x7fff
            });
            assert_eq!(snow.particles.len(),50);
            for p in &snow.particles {
                assert!((-50..w+50).contains(&p.x) && (-50..h+10).contains(&p.y));
                assert!(p.velocity[0].abs() < 0x2000);
                assert!((0x4000..0x14000).contains(&p.velocity[1]));
            }
            for dir in [-1,1] {
                assert!(snow.particles.iter().any(|p| p.velocity[0].signum()==dir));
            }
            for i in 0..3 { assert!(snow.particles.iter().any(|p| p.texture==i)); }
            snow.particles[0].fixed[1] = 100 << 16; // 隔离重生路径
            let first = snow.particles[0].clone();
            snow.particles[1].fixed[1] = i64::from(h+30) << 16;
            snow.tick();
            assert_eq!(snow.particles[0].fixed[1], first.fixed[1]+first.velocity[1]);
            assert_eq!(snow.particles[1].y,-50);
        }
        crate::stage_fx::set_canvas(saved.0,saved.1);
    }

    #[test]
    fn cuts_for_unknown_or_absent_mask() {
        for kind in [1, 18, 22, -1, 100] {
            let mut s = Scene::default();
            s.set_transition(kind, None, 10);
            for name in ["old", "new"] {
                s.stage_layers(Some(BgSlot { name: name.into(), win_x: 0, win_y: 0 }), vec![], vec![], None);
            }
            assert!(s.active_tr.is_none() && s.prev_stage.is_none());
        }
    }

    #[test]
    fn transition_duration_follows_native_speed_formula() {
        assert_eq!(transition_duration_ticks(0, 0), 0);
        assert_eq!(transition_duration_ticks(0, 40), 64);
        assert_eq!(transition_duration_ticks(0, 30), 86);
        assert_eq!(transition_duration_ticks(0, 60), 43);
        assert_eq!(transition_duration_ticks(0, 10), 256);
        assert_eq!(transition_duration_ticks(0, 5), 512);
        assert_eq!(transition_duration_ticks(0, 256), 10);
        assert_eq!(transition_duration_ticks(0, 900), 3);
        assert_eq!(transition_duration_ticks(0, 1), 2560);
        assert_eq!(transition_duration_ticks(1, 40), 128);
        assert!(transition_duration_ticks(0, 60) < transition_duration_ticks(0, 30));
        assert!(transition_duration_ticks(0, 30) < transition_duration_ticks(0, 10));
    }

    #[test]
    fn face_animation_follows_native_adjacent_level_comparison_and_graceful_close() {
        let mut anim = CgAnim::new("scene.png", vec!["a真響<smile>".into(), "B".into()]);
        // seq=1: level 2000 > 0 -> state 0->1
        anim.tick(Some("真響"), (true, 1, 2000));
        assert_eq!(anim.chars[0].mouth.state, 1);
        assert_eq!(anim.chars[1].mouth.state, 0);
        // 相同 seq 不重复触发
        anim.tick(Some("真響"), (true, 1, 5000));
        assert_eq!(anim.chars[0].mouth.state, 1);
        // seq=2: level 4000 > 2000 -> state 1->2
        anim.tick(Some("真響"), (true, 2, 4000));
        assert_eq!(anim.chars[0].mouth.state, 2);
        // seq=3: level 3000 <= 4000 -> state 2->1
        anim.tick(Some("真響"), (true, 3, 3000));
        assert_eq!(anim.chars[0].mouth.state, 1);
        // seq=4: level 1000 < 3000/2 -> state 1->0
        anim.tick(Some("真響"), (true, 4, 1000));
        assert_eq!(anim.chars[0].mouth.state, 0);
        // 再次张到大口后停语音，按 MOUTH_STEP_TICKS 平滑 2->1->0 闭口
        anim.tick(Some("真響"), (true, 5, 2000));
        anim.tick(Some("真響"), (true, 6, 4000));
        assert_eq!(anim.chars[0].mouth.state, 2);
        for _ in 0..MOUTH_STEP_TICKS {
            anim.tick(Some("真響"), (false, 6, 0));
        }
        assert_eq!(anim.chars[0].mouth.state, 1);
        for _ in 0..MOUTH_STEP_TICKS {
            anim.tick(Some("真響"), (false, 6, 0));
        }
        assert_eq!(anim.chars[0].mouth.state, 0);
    }

    #[test]
    fn voice_alias_matches_subsequence_and_blink_keeps_exact_double_blink_timing() {
        let mut anim = CgAnim::new("st_mayura01a05_00l.png", vec!["真響".into()]);
        assert!(anim.matches_voice("myr-K02-0019"));
        assert!(!anim.matches_voice("mak-K02-0003"));
        let anim_tok = CgAnim::new("st_touka01a.png", vec!["燈花".into()]);
        assert!(anim_tok.matches_voice("tok-A01-0001"));
        anim.chars.push(anim.chars[0].clone());
        assert!(!anim.matches_voice("myr-K02-0019"));

        // 验证 EYE_SEQ[2] 眨眼时长与双眨眼间隔（仅首项加随机，后续严格 10/20/10/100/10/20/10 ticks）
        let mut eye = EyeWalker::new(2);
        let mut events = Vec::new();
        for t in 1..=900 {
            if let Some(st) = eye.tick() {
                events.push((t, st));
                if events.len() == 9 {
                    break;
                }
            }
        }
        let states: Vec<i16> = events.iter().map(|&(_, s)| s).collect();
        assert_eq!(states, [0, 1, 2, 1, 0, 1, 2, 1, 0]);
        // 首次眨眼：中目 100ms、闭目 200ms、中目 100ms，总 400ms
        assert_eq!(events[2].0 - events[1].0, 10);
        assert_eq!(events[3].0 - events[2].0, 20);
        assert_eq!(events[4].0 - events[3].0, 10);
        // 双眨眼间隔：严格 100 ticks (1000 ms)
        assert_eq!(events[5].0 - events[4].0, 100);
        assert_eq!(events[6].0 - events[5].0, 10);
        assert_eq!(events[7].0 - events[6].0, 20);
        assert_eq!(events[8].0 - events[7].0, 10);
    }

    #[test]
    fn stand_and_background_transitions_use_unified_native_speed_timing() {
        let mut scene = Scene::default();
        scene.stage("room.png", 0, 0);
        scene.set_transition(0, None, 40);
        for file in [Some("open.png"), Some("smile.png"), None] {
            if let Some(name) = file {
                scene.char_load(1, name);
            }
            scene.stage("room.png", 0, 0);
            assert_eq!(scene.active_tr.as_ref().unwrap().spec.frames, 64);
            scene.finish_transition();
        }
        scene.stage("street.png", 0, 0);
        assert_eq!(scene.active_tr.as_ref().unwrap().spec.frames, 64);
    }

    #[test]
    fn named_update_crossfades_a_batch_and_keeps_the_previous_expression() {
        use NamedLayerCommand::*;
        let mut scene = Scene::default();
        scene.named_layer(&Define {
            name: "actor".into(), z: 10, position: [100, 0], keep_x: false,
        });
        let load = |file: &str| Load { name: "actor".into(), file: file.into(), position: None };
        scene.named_layer(&load("old.png"));
        scene.named_layer(&Update);
        scene.set_transition(0, None, 256); // 2560 / 256 = 10 ticks
        scene.named_layer(&load("new.png"));
        scene.named_layer(&Update);
        assert_eq!(scene.prev_stage.as_ref().unwrap().stands[0].resource, "old.png");
        assert_eq!(scene.visible_stands()[0].resource, "new.png");
        for _ in 0..5 {
            scene.tick();
        }
        scene.named_layer(&Update);
        assert_eq!(scene.transition_alpha(), 0.5);
        for _ in 0..5 {
            scene.tick();
        }
        assert!(scene.prev_stage.is_none());
        scene.set_transition(0, None, 0);
        scene.named_layer(&FinishAll);
        scene.named_layer(&Update);
        assert!(scene.active_tr.is_none());
        assert!(scene.visible_stands().is_empty());
    }

    #[test]
    fn char_order_waits_for_stage_and_clear_removes_only_its_slot() {
        let mut scene = Scene::default();
        scene.char_load_ex(-1, "a.png", None);
        scene.char_load_ex(-2, "b.png", None);
        scene.char_order(-1, 940000);
        scene.stage("bg.png", 0, 0);
        assert_eq!(scene.active_chars[&1].z, 940000);
        assert_eq!(scene.visible_stands().last().unwrap().resource, "a.png");
        scene.char_order(-1, 5);
        assert_eq!(scene.active_chars[&1].z, 940000);
        scene.char_clear(-1, -1);
        let left: Vec<_> = scene.visible_stands().into_iter().map(|s| s.resource).collect();
        assert_eq!(left, ["b.png"]);
        assert!(!scene.pending_chars.contains_key(&1));
        scene.char_clear(0, 0);
        assert!(scene.visible_stands().is_empty());
    }
    #[test]
    fn named_layer_and_char_extensions_animate_offset_alpha_and_visibility() {
        let mut scene = Scene::default();
        scene.named_layer(&NamedLayerCommand::Define {
            name: "flash".into(),
            z: 100,
            position: [10, 20],
            keep_x: false,
        });
        scene.named_layer(&NamedLayerCommand::Load {
            name: "flash".into(),
            file: "WHITE.png".into(),
            position: None,
        });
        scene.named_layer(&NamedLayerCommand::Update);
        assert_eq!(scene.visible_stands().len(), 1);
        assert_eq!(scene.visible_stands()[0].alpha, 255);

        scene.char_blendrate("@flash", 200);
        assert_eq!(scene.visible_stands()[0].alpha, 200);

        scene.char_visible("@flash", false);
        assert!(!scene.visible_stands()[0].visible);
        scene.char_visible("@flash", true);

        scene.named_layer(&NamedLayerCommand::MoveOfs {
            name: "flash".into(),
            dx: 20,
            dy: 0,
            duration: 4,
            target_alpha: Some(0),
        });
        for _ in 0..4 {
            scene.tick();
        }
        let st = &scene.visible_stands()[0];
        assert_eq!(st.x, 30);
        assert_eq!(st.alpha, 0);

        scene.char_load_ex(-2000, "WHITE.png", Some([640, 0]));
        scene.char_blendrate("-2000", 0);
        scene.char_order2(-2000, 1000000);
        scene.char_available(2000);
        scene.char_moveofs(2000, 0, 0, 2, Some(255));
        scene.tick();
        scene.tick();
        let active = scene.active_chars.get(&2000).unwrap();
        assert_eq!(active.z, 1000000);
        assert_eq!(active.alpha, 255);
    }

    #[test]
    fn char_movie_binds_to_named_layer_and_clears_on_reload_or_finish() {
        let mut scene = Scene::default();
        scene.named_layer(&NamedLayerCommand::Define {
            name: "train".into(),
            z: 100,
            position: [640, 0],
            keep_x: false,
        });
        scene.named_layer(&NamedLayerCommand::Load {
            name: "train".into(),
            file: "bg.png".into(),
            position: None,
        });
        scene.char_movie("@@train", "train_loop.avi");
        scene.stage("BLACK.png", 0, 0);
        let stands = scene.visible_stands();
        assert_eq!(stands.len(), 1);
        assert_eq!(stands[0].resource, "bg.png");
        assert_eq!(stands[0].movie.as_deref(), Some("train_loop.avi"));
        assert_eq!(stands[0].z, 100);

        // Reloading a static image clears the previously bound movie.
        scene.named_layer(&NamedLayerCommand::Load {
            name: "train".into(),
            file: "still.png".into(),
            position: None,
        });
        scene.named_layer(&NamedLayerCommand::Update);
        assert_eq!(scene.visible_stands()[0].movie, None);

        // Re-bind movie and finish layer.
        scene.char_movie("@@train", "train_loop.avi");
        scene.named_layer(&NamedLayerCommand::Update);
        assert_eq!(scene.visible_stands()[0].movie.as_deref(), Some("train_loop.avi"));
        scene.named_layer(&NamedLayerCommand::Finish { name: "train".into() });
        scene.named_layer(&NamedLayerCommand::Update);
        assert!(scene.visible_stands().is_empty());
    }
}


#[cfg(test)]
mod pause_and_seq_tests {
    use super::*;
    fn msg(body: &str) -> MessageState {
        MessageState {
            message_no: 1,
            speaker: None,
            body: body.to_string(),
            voice: None,
            revealed: 0,
            char_timer: 0,
            visible_total: crate::render::text::visible_chars(body),
            is_read: false,
            char_interval: 0,
            pauses: crate::render::text::pause_points(body),
            pause_cursor: 0,
        }
    }
    #[test]
    fn timed_and_voice_pauses_block_only_until_release() {
        let mut m = msg(r"a\wb\vc");
        m.type_tick();
        for _ in 0..10 { m.type_tick(); assert_eq!(m.revealed,1); }
        m.type_tick();
        for _ in 0..15 { m.type_tick(); assert_eq!(m.revealed,2); }
        m.release_voice();
        m.type_tick();
        assert!(m.done());
        let mut silent = msg(r"\vX");
        silent.release_voice();
        silent.type_tick();
        assert!(silent.done());
        let mut skip = msg(r"\wX\vY");
        skip.skip_text();
        assert!(skip.done());
    }
    #[test]
    fn backslash_p_pauses_until_click() {
        let mut m = msg("ab\\pcd");
        assert_eq!(m.pauses, vec![(2,crate::render::text::Pause::Click)]);
        for _ in 0..10 {
            m.type_tick();
        }
        assert_eq!(m.revealed, 2);
        assert!(m.paused() && !m.done());
        m.reveal_all();
        for _ in 0..10 {
            m.type_tick();
        }
        assert!(m.done());
    }
    #[test]
    fn click_while_typing_finishes_only_current_segment() {
        let mut m = msg("abc\\pde\\pf");
        m.reveal_all();
        assert_eq!(m.revealed, 3);
        m.reveal_all();
        m.reveal_all();
        assert_eq!(m.revealed, 5);
        m.reveal_all();
        m.reveal_all();
        assert!(m.done());
    }
    #[test]
    fn frame_seq_matches_script_fps_after_one_second() {
        for fps in [12, 24, 30, 60] {
            let mut seq = FrameSeq::from_resource("x0001.png", 100, fps).unwrap();
            for _ in 0..100 { seq.tick(); }
            assert_eq!(seq.frame, fps);
        }
    }
    #[test]
    fn frame_seq_loops_numbered_frames() {
        let mut seq = FrameSeq::from_resource("petal\\petal_0001.png", 3, 30).unwrap();
        assert_eq!(seq.resource(), "petal\\petal_0001.png");
        let mut names = Vec::new();
        for _ in 0..14 {
            if let Some(n) = seq.tick() {
                names.push(n);
            }
        }
        assert_eq!(names, vec!["petal\\petal_0002.png", "petal\\petal_0003.png", "petal\\petal_0001.png", "petal\\petal_0002.png"]);
        assert!(FrameSeq::from_resource("plain.png", 3, 30).is_none());
    }
    #[test]
    fn char_seq_survives_stage_and_stops() {
        let mut scene = Scene::default();
        scene.char_load(-1, "petal\\petal_0001.png");
        scene.char_seq(-1, true, 4, 60);
        scene.stage_layers(None, Vec::new(), Vec::new(), None);
        scene.tick();
        assert_eq!(scene.active_chars[&1].resource, "petal\\petal_0001.png");
        scene.tick();
        assert_eq!(scene.active_chars[&1].resource, "petal\\petal_0002.png");
        assert!(scene.stands.iter().any(|s| s.resource == "petal\\petal_0002.png"));
        scene.char_seq(-1, false, 4, 60);
        scene.tick();
        assert_eq!(scene.active_chars[&1].resource, "petal\\petal_0002.png");
    }
}
