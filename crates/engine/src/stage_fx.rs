//! ef 两作用到的几种舞台附加层：`.frame` 取景框与计时 HUD、`.cutin` 插图层、
//! `.effect Cutin` 横向滑入滑出、`.effect Snow2*` 粒子。语义取自原程序（地址见各处注释）。
use std::cell::Cell;

thread_local! {
    static CANVAS: Cell<(i32, i32)> = const { Cell::new((1024, 640)) };
}

/// 游戏画布尺寸（800x600 的作品与 1024x640 的作品不同），由引擎启动时设置。
pub fn set_canvas(w: i32, h: i32) {
    CANVAS.with(|c| c.set((w.max(1), h.max(1))));
}
pub fn canvas() -> (i32, i32) {
    CANVAS.with(Cell::get)
}

/// 使用 VM 调度器的频率累计毫秒，与渲染帧率无关。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MsClock {
    ticks: u64,
}
impl MsClock {
    pub fn advance(&mut self) -> i64 {
        let before = self.ticks * 1000 / eden_vm::Scheduler::DEFAULT_TPS;
        self.ticks += 1;
        (self.ticks * 1000 / eden_vm::Scheduler::DEFAULT_TPS - before) as i64
    }
}

fn rand() -> i32 {
    use std::cell::Cell;
    thread_local! {
        static STATE: Cell<u32> = const { Cell::new(0x2545_f491) };
    }
    STATE.with(|s| {
        let x = s.get().wrapping_mul(214013).wrapping_add(2531011);
        s.set(x);
        ((x >> 16) & 0x7fff) as i32
    })
}

// ---------------------------------------------------------------- 取景框

pub const FINDER_FRAME: &str = "finder.png";
pub const FINDER_DIGITS: &str = "finderNumber.png";
/// 数字图 `finderNumber.png` 竖排 11 格，每格高 46。
pub const FINDER_DIGIT_CELL: [f32; 2] = [30.0, 46.0];
/// 时、分十位、分个位、秒十位、秒个位的位置（ef first 0x5798a8）。
pub const FINDER_DIGIT_POS: [(f32, f32); 5] = [
    (597.0, 13.0),
    (641.0, 13.0),
    (672.0, 13.0),
    (716.0, 13.0),
    (747.0, 13.0),
];
/// 电量图标位置与尺寸（59x35，画在 (28,12)）。
pub const FINDER_BATTERY_RECT: [f32; 4] = [28.0, 12.0, 59.0, 35.0];

/// `.frame finder.png` 的计时 HUD。原程序的计时器以 10ms 为单位（timeSetEvent 结构单位 0xa），
/// `.set finderCounter = N` 把它设成 N*100，之后随真实时间增长；显示的秒数变化时写回
/// 局部变量 `finderCounter`（ef first 0x4b5860..0x4b6c4c）。存档键 `frameParam` 保存计时值。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FinderTimer {
    /// 计时值，10ms 为单位。
    pub centis: i64,
    clock: MsClock,
    ms_rest: i64,
}
impl FinderTimer {
    pub fn set_seconds(&mut self, seconds: i64) {
        self.centis = seconds.saturating_mul(100);
        self.ms_rest = 0;
    }
    pub fn seconds(&self) -> i64 {
        (self.centis / 100).clamp(0, 35_999)
    }
    /// 前进一个 tick，返回显示的秒数是否变化。
    pub fn tick(&mut self) -> bool {
        let before = self.seconds();
        self.ms_rest += self.clock.advance();
        self.centis = self.centis.saturating_add(self.ms_rest / 10);
        self.ms_rest %= 10;
        self.seconds() != before
    }
    /// 五位数字：时、分十位、分个位、秒十位、秒个位（超过 9:59:59 停住）。
    pub fn digits(&self) -> [u8; 5] {
        let s = self.seconds();
        let (h, m, sec) = (s / 3600, s % 3600 / 60, s % 60);
        [
            h as u8,
            (m / 10) as u8,
            (m % 10) as u8,
            (sec / 10) as u8,
            (sec % 10) as u8,
        ]
    }
    /// 电量图标（ef first 0x5a9bb4 表）：超过 9 小时空、7 小时低、5 小时中，否则满。
    pub fn battery(&self) -> &'static str {
        match self.seconds() {
            s if s > 32_400 => "batZero.png",
            s if s > 25_200 => "batLow.png",
            s if s > 18_000 => "batMid.png",
            _ => "batFull.png",
        }
    }
}

// ---------------------------------------------------------------- .cutin

/// `.cutin` 插图层（ef - the latter tale，管理器在场景 +0x1668）。图层 z=80100，比选项按钮
/// （80000）和消息窗都高；不进存档。
/// - `load`：载入并缓存；载入失败不缓存（0x458403）。
/// - `present`：没缓存先载入，再显示（0x4585ba）；名字为空才隐藏。`*` 不会被当成空名，
///   它会被当作图名去载入，载入失败、查不到缓存，于是什么也不做，上一张继续显示。
/// - `release`：正在显示的是这张就隐藏，然后从缓存删掉（0x4584f7）。
/// - `releaseall`：隐藏并清空缓存（0x458564）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutinLayer {
    pub cached: Vec<String>,
    pub shown: Option<String>,
}
impl CutinLayer {
    /// `exists` 判断图片能否载入。
    pub fn load(&mut self, name: &str, exists: impl Fn(&str) -> bool) -> bool {
        if !exists(name) {
            return false;
        }
        if self.shown.as_deref() == Some(name) {
            self.shown = None;
        }
        if !self.cached.iter().any(|n| n == name) {
            self.cached.push(name.to_owned());
        }
        true
    }
    pub fn present(&mut self, name: &str, exists: impl Fn(&str) -> bool) {
        if name.is_empty() {
            self.shown = None;
            return;
        }
        if !self.cached.iter().any(|n| n == name) {
            self.load(name, &exists);
        }
        if self.cached.iter().any(|n| n == name) {
            self.shown = Some(name.to_owned());
        }
    }
    pub fn release(&mut self, name: &str) {
        if self.shown.as_deref() == Some(name) {
            self.shown = None;
        }
        self.cached.retain(|n| n != name);
    }
    pub fn release_all(&mut self) {
        self.shown = None;
        self.cached.clear();
    }
}

// ---------------------------------------------------------------- .effect Cutin

/// `.effect Cutin <图> <停留> <速度>`（ef first 0x50ea30 构造、0x50e470 更新）。
/// 图片垂直居中（`max(0,(H-h)/2)`），速度为正从左滑入、向右滑出，为负从右滑入、向左滑出。
/// 初速 ±2 像素/次，每次乘以 `|速度|/100`（不大于 1 时取 1.5）。滑到位后播放同名 `.wav`，
/// 停留时间（毫秒）小于 0 时等到 fadeout 才滑出，也可被下一个特效直接替换。
#[derive(Debug, Clone, PartialEq)]
pub struct EffectCutin {
    pub image: String,
    pub w: i32,
    pub h: i32,
    pub y: i32,
    pub x: i32,
    from_left: bool,
    accel: f64,
    vel: f64,
    hold: i64,
    state: u8,
    clock: MsClock,
    pending_ms: i64,
    /// 滑到位时该播放的音效（原程序：图名去掉扩展名加 `.wav`）。
    pub sound: Option<String>,
}
impl EffectCutin {
    pub fn new(image: &str, w: i32, h: i32, hold: i64, speed: i64) -> Self {
        let (cw, ch) = canvas();
        let from_left = speed >= 0;
        let ratio = speed.unsigned_abs() as f64 / 100.0;
        let accel = if ratio <= 1.0 { 1.5 } else { ratio };
        let stem = image.rsplit_once('.').map_or(image, |(s, _)| s);
        EffectCutin {
            image: image.to_owned(),
            w,
            h,
            y: ((ch - h) / 2).max(0),
            x: if from_left { -w } else { cw },
            from_left,
            accel,
            vel: if from_left { 2.0 } else { -2.0 },
            hold,
            state: 0,
            clock: MsClock::default(),
            pending_ms: 0,
            sound: Some(format!("{stem}.wav")),
        }
    }
    pub fn finished(&self) -> bool {
        self.state >= 3
    }
    /// 0x50e6e0 仅在停留阶段检查淡出标记。清掉停留时间即可，滑入和到位音效照常完成。
    pub fn fadeout(&mut self) {
        self.hold = 0;
    }
    fn step(&mut self) {
        self.x = self.x.saturating_add(self.vel as i32);
        self.vel *= self.accel;
    }
    /// 前进一个 tick；返回这一刻需要播放的音效。
    pub fn tick(&mut self) -> Option<String> {
        let elapsed = self.clock.advance();
        self.pending_ms += elapsed;
        // 原程序两次更新至少间隔 4ms。
        if self.pending_ms < 4 {
            return None;
        }
        let elapsed = std::mem::take(&mut self.pending_ms);
        let mut sound = None;
        match self.state {
            0 => {
                self.step();
                let arrived = if self.from_left {
                    self.x >= 0
                } else {
                    self.x <= 0
                };
                if arrived {
                    self.x = 0;
                    self.state = 1;
                    sound = self.sound.take();
                }
            }
            1 => {
                if self.hold < 0 {
                    return None;
                }
                if self.hold > 0 {
                    self.hold -= elapsed;
                    if self.hold > 0 {
                        return None;
                    }
                    self.hold = 0;
                }
                self.x = 0;
                self.vel = if self.from_left { 2.0 } else { -2.0 };
                self.state = 2;
                self.tick_out();
            }
            2 => self.tick_out(),
            _ => {}
        }
        sound
    }
    fn tick_out(&mut self) {
        self.step();
        let gone = if self.from_left {
            self.x >= self.w
        } else {
            self.x <= -self.w
        };
        if gone {
            self.x = if self.from_left { self.w } else { -self.w };
            self.state = 3;
        }
    }
}

// ---------------------------------------------------------------- .effect Rain

/// `.effect Rain`（先行篇 0x421c50 / 0x421da0 / 0x421e80）：200 条 1 像素斜线，无参数。
/// 线段从 (x, y) 到 (x+dx, y+dy)，每个 tick 移动两倍 (dx, dy)，出右边或底边后从顶端重生。
#[derive(Debug, Clone, PartialEq)]
pub struct RainEffect {
    pub drops: Vec<RainDrop>,
    /// 淡入淡出 0..=256；每个 tick 加减「累计 tick / 4」，雨滴重生时才取用。
    level: i32,
    acc: i32,
    pub fading: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RainDrop {
    pub x: i32,
    pub y: i32,
    pub dx: i32,
    pub dy: i32,
    pub alpha: i32,
}
/// 线条颜色（0x4221b7 的 0xffebeb 交换红蓝后写入）。
pub const RAIN_COLOR: [f32; 3] = [235.0 / 255.0, 235.0 / 255.0, 1.0];

impl RainEffect {
    pub fn new() -> Self {
        let drops = (0..200).map(|_| RainDrop::spawn(false, 0)).collect();
        RainEffect { drops, level: 0, acc: 0, fading: false }
    }
    /// 前进一个 tick；返回 false 表示淡出结束、可以移除。
    pub fn tick(&mut self) -> bool {
        self.acc += 1;
        let step = self.acc >> 2;
        self.level = if self.fading { self.level - step } else { (self.level + step).min(256) };
        let (w, h) = canvas();
        for d in &mut self.drops {
            let (x, y) = (d.x + d.dx * 2, d.y + d.dy * 2);
            if x < w && y < h {
                (d.x, d.y) = (x, y);
            } else {
                *d = RainDrop::spawn(true, self.level.max(0));
            }
        }
        !(self.fading && self.level < 1)
    }
}
impl Default for RainEffect {
    fn default() -> Self { Self::new() }
}
impl RainDrop {
    fn spawn(top: bool, level: i32) -> Self {
        let (w, h) = canvas();
        let x = rand() % (w + 100) - 100;
        let y = if top { 0 } else { rand() % h };
        let dy = rand() % 200 + 30;
        let dx = rand() % (dy / 10);
        RainDrop { x, y, dx, dy, alpha: ((rand() & 0x7f) + 0x20) * level / 256 }
    }
    /// 近乎竖直的斜线拆成逐列的 1 像素宽竖条：[x, y, 高]。
    pub fn runs(&self) -> impl Iterator<Item = [i32; 3]> + '_ {
        let n = self.dx + 1;
        (0..n).map(move |i| {
            let (top, bottom) = ((self.dy + 1) * i / n, (self.dy + 1) * (i + 1) / n);
            [self.x + i, self.y + top, bottom - top]
        })
    }
}

// ---------------------------------------------------------------- .effect Snow2*

/// `.effect Snow2|Snow2H|Snow2HR <前缀> <数量> <速度>`（ef first 0x50b540 / 0x5428e0 / 0x5424f0，
/// 更新 0x50b040）。粒子图为 `前缀S.png`/`前缀M.png`/`前缀L.png`。
/// - `Snow2` 竖直下落，`Snow2H` 向右横飞，`Snow2HR` 是 `Snow2H` 上下左右镜像。
/// - 数量是目标粒子数：每帧最多新增一个（新粒子随机出现在画面内并从透明渐显），
///   减少时等粒子飞出画面再减。
/// - 速度的绝对值决定主方向速度 `(|v|*256 + rand)/65536` 像素/10 ms tick，负数每帧清空画布，
///   非负时画布不清空、每帧 alpha 减 0x30，留下拖尾。
/// - 同名、同前缀、同速度再次执行时只改数量。
#[derive(Debug, Clone, PartialEq)]
pub struct Snow2Effect {
    pub prefix: String,
    pub horizontal: bool,
    pub mirrored: bool,
    pub speed: i32,
    pub trails: bool,
    pub target: i32,
    pub particles: Vec<Snow2Particle>,
    /// 全局淡入淡出 0..=256。
    pub alpha: i32,
    acc: i64,
    pub fading: bool,
    /// 拖尾模式下留在画布上的旧印记：(图层档, x, y, alpha)。
    pub stamps: Vec<(u8, i32, i32, i32)>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Snow2Particle {
    pub alive: bool,
    fx: i64,
    fy: i64,
    vx: i64,
    vy: i64,
    dir: bool,
    pub tier: u8,
    pub x: i32,
    pub y: i32,
    pub alpha: i32,
}
pub const SNOW2_TIERS: [&str; 3] = ["S.png", "M.png", "L.png"];

impl Snow2Effect {
    /// `name` 为 `Snow2` / `Snow2H` / `Snow2HR`。
    pub fn new(name: &str, prefix: &str, count: i64, speed: i64) -> Option<Self> {
        let (horizontal, mirrored) = match name {
            "Snow2" => (false, false),
            "Snow2H" => (true, false),
            "Snow2HR" => (true, true),
            _ => return None,
        };
        Some(Snow2Effect {
            prefix: prefix.to_owned(),
            horizontal,
            mirrored,
            speed: speed.unsigned_abs().min(1 << 20) as i32,
            trails: speed >= 0,
            target: count.clamp(0, 2000) as i32,
            particles: Vec::new(),
            alpha: 0,
            acc: 0,
            fading: false,
            stamps: Vec::new(),
        })
    }
    pub fn same_kind(&self, other: &Snow2Effect) -> bool {
        self.prefix == other.prefix
            && self.horizontal == other.horizontal
            && self.mirrored == other.mirrored
            && self.speed == other.speed
            && self.trails == other.trails
    }
    pub fn image(&self, tier: u8) -> String {
        format!("{}{}", self.prefix, SNOW2_TIERS[tier.min(2) as usize])
    }
    pub fn fadeout(&mut self) {
        if !self.fading {
            self.fading = true;
            self.acc = 0;
        }
    }
    fn spawn(&self, edge: bool) -> Snow2Particle {
        let (w, h) = canvas();
        let s = (self.speed as i64) << 8;
        let (x0, y0, vx, vy, main) = if self.horizontal {
            let x0 = if edge {
                -(rand() % 30)
            } else {
                rand() % (w + 100)
            };
            let y0 = rand() % (h + 60);
            let vy = if s > 0 { rand() as i64 % s } else { 0 };
            let vx = s + rand() as i64;
            (x0, y0, vx, vy, vx)
        } else {
            let x0 = rand() % (w + 100);
            let y0 = if edge {
                -(rand() % 30)
            } else {
                rand() % (h + 60)
            };
            let vx = if s > 0 { rand() as i64 % s } else { 0 };
            let vy = s + rand() as i64;
            (x0, y0, vx, vy, vy)
        };
        let dir = rand() > 0x3fff;
        let tier = if main < s + 0x4000 {
            0
        } else if main >= s + 0x5555 {
            2
        } else {
            1
        };
        Snow2Particle {
            alive: true,
            fx: (x0 as i64) << 16,
            fy: (y0 as i64) << 16,
            vx,
            vy,
            dir,
            tier,
            x: x0 - 50,
            y: y0 - 50,
            alpha: 255,
        }
    }
    fn display(v: i64, offset: i32) -> i32 {
        if v < 0 {
            -offset - ((-v) >> 16) as i32
        } else {
            (v >> 16) as i32 - offset
        }
    }
    fn move_particle(&self, p: &mut Snow2Particle, dt: i64) {
        let (w, h) = canvas();
        if self.horizontal {
            if p.dir {
                p.fy += p.vy * dt
            } else {
                p.fy -= p.vy * dt
            }
            p.fx += p.vx * dt;
        } else {
            if p.dir {
                p.fx += p.vx * dt
            } else {
                p.fx -= p.vx * dt
            }
            p.fy += p.vy * dt;
        }
        p.x = Self::display(p.fx, 50);
        p.y = Self::display(p.fy, 30);
        let out = if self.horizontal { p.x >= w } else { p.y >= h };
        if out {
            p.alive = false;
        }
    }
    /// 前进一个 tick；返回 false 表示淡出结束、可以移除。
    pub fn tick(&mut self) -> bool {
        // sppl1 0x42fd67 → 0x42fe91：传入的是 100 Hz 计数差。
        let dt = 1;
        if self.trails {
            for stamp in &mut self.stamps {
                stamp.3 -= 0x30;
            }
            self.stamps.retain(|s| s.3 > 0);
        }
        self.acc += dt;
        let step = (self.acc >> 4) as i32;
        if self.fading {
            self.alpha -= step;
        } else {
            self.alpha = (self.alpha + step).min(256);
        }
        let mut i = 0;
        while i < self.particles.len() {
            if !self.particles[i].alive {
                let mut fresh = self.spawn(true);
                fresh.alpha = 255;
                self.particles[i] = fresh;
                i += 1;
                continue;
            }
            let mut p = self.particles[i].clone();
            self.move_particle(&mut p, dt);
            self.particles[i] = p;
            if self.particles.len() as i32 > self.target && !self.particles[i].alive {
                self.particles.remove(i);
                continue;
            }
            if self.particles[i].alive && self.particles[i].alpha < 255 {
                let grow = ((self.acc >> 8) as i32).max(1);
                self.particles[i].alpha = (self.particles[i].alpha + grow).min(255);
            }
            i += 1;
        }
        if (self.particles.len() as i32) < self.target {
            let mut fresh = self.spawn(false);
            fresh.alpha = 0;
            self.particles.push(fresh);
        }
        if self.trails {
            for p in self.particles.iter().filter(|p| p.alive) {
                let a = p.alpha * self.alpha.max(0) / 255;
                if a > 0 {
                    self.stamps.push((p.tier, p.x, p.y, a));
                }
            }
        }
        !(self.fading && self.alpha < 1)
    }
}

/// 0x460ff0..0x461196（WScroll2）与 genesis 0x435d60..0x436660（WScrollST）：
/// WScroll2 近景每 10ms 移动 speed/10 像素，远景速度为近景的 1/ratio（默认 5，可由 wscroll2Ratio 覆盖）。
/// WScroll2 摆动前景；WScrollST 可附带混合叠层（_sc/_ov/_ml/_ad）及匹配角色前缀的立绘上下摆动。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WalkScroll {
    pub near: i64,
    pub far: i64,
    speed: i64,
    period: i64,
    ratio: i64,
    st_mode: bool,
    pub bg_far: Option<String>,
    pub bg_near: Option<String>,
    pub overlay: Option<String>,
    pub char_prefix: Option<String>,
    pub sway_table: Vec<i32>,
    #[serde(default)]
    moves: u64,
    elapsed: i64,
    #[serde(skip)]
    clock: MsClock,
}
impl WalkScroll {
    pub(crate) const SAVE_KEY: &'static str = "host_WalkScroll";

    pub(crate) fn restore(value: &str) -> Option<Self> {
        let w: Self = ron::from_str(value).ok()?;
        (w.period > 0 && w.ratio > 0 && (-32768..=32768).contains(&w.speed)
            && (0..=i64::MAX / 65536).contains(&w.elapsed)
            && w.near.unsigned_abs() <= w.elapsed as u64 * 32768
            && w.far.unsigned_abs() <= w.elapsed as u64 * 32768 / w.ratio as u64)
            .then_some(w)
    }

    pub fn new(period: i64, speed: i64) -> Self {
        Self {
            near: 0,
            far: 0,
            speed: speed.clamp(-32768, 32767),
            period: period.saturating_abs().max(1),
            ratio: 5,
            st_mode: false,
            bg_far: None,
            bg_near: None,
            overlay: None,
            char_prefix: None,
            moves: 0,
            sway_table: Vec::new(),
            elapsed: 0,
            clock: MsClock::default(),
        }
    }
    /// `.effect WScrollST <prefix>[,<char_prefix>[,<table_file>]] <period> <speed>`
    /// （genesis 0x436c10：speed 取负后每 10ms 移动 speed 像素，far = near / ratio）。
    pub fn new_st(
        prefix: &str,
        char_prefix: Option<String>,
        overlay: Option<String>,
        sway_table: Vec<i32>,
        period: i64,
        speed: i64,
        ratio: i64,
    ) -> Self {
        let trimmed = prefix.trim();
        let (bg_far, bg_near) = if trimmed.is_empty() || trimmed == "*" {
            (None, None)
        } else {
            (Some(format!("{trimmed}_f.png")), Some(format!("{trimmed}_n.png")))
        };
        Self {
            near: 0,
            far: 0,
            speed: (-speed).clamp(-32768, 32767),
            period: period.saturating_abs().max(1),
            ratio: ratio.max(1),
            st_mode: true,
            bg_far,
            bg_near,
            overlay,
            char_prefix: char_prefix.filter(|s| !s.is_empty() && s != "*"),
            sway_table,
            moves: 0,
            elapsed: 0,
            clock: MsClock::default(),
        }
    }
    pub fn parse_sway_table(bytes: &[u8]) -> Vec<i32> {
        String::from_utf8_lossy(bytes)
            .lines()
            .filter_map(|line| line.trim().parse::<i32>().ok())
            .collect()
    }
    pub fn tick(&mut self) {
        self.elapsed += self.clock.advance();
        // WScroll2 (0x432231) and WScrollST (0x435d74) use tenths of a pixel per 10 ms tick.
        let ticks = self.elapsed / 10;
        let x = ticks * self.speed / 10;
        if self.st_mode {
            self.near = x;
            self.far = x / self.ratio.max(1);
        } else {
            if (x - self.near).abs() < 2 { return; }
            self.moves = self.moves.wrapping_add(1);
            self.near = x;
            if (x - self.far * self.ratio).abs() > self.ratio {
                self.far = x / self.ratio;
            }
        }
    }
    /// GENESIS 0x435dc1/0x435e21 moves the destination. UVs move oppositely.
    pub fn uv_offset(&self, displacement: i64) -> i64 {
        if self.st_mode { -displacement } else { displacement }
    }
    pub fn same_motion(&self, other: &Self) -> bool {
        self.st_mode == other.st_mode && self.speed == other.speed
            && self.period == other.period && self.ratio == other.ratio
            && self.sway_table == other.sway_table
    }
    pub fn set_sync(&mut self, ratio: i64, table: Vec<i32>) {
        self.ratio = ratio.max(1);
        self.sway_table = table;
    }
    // 0x432349 indexes by the displayed frame. 0x43256d crops from the bottom.
    pub fn foreground_y(&self, excess: f32, frame: Option<usize>) -> f32 {
        if !self.st_mode && !self.sway_table.is_empty() {
            if let Some(i) = frame {
                let y = self.sway_table[i % self.sway_table.len()].unsigned_abs();
                return (excess - y as f32).max(0.0);
            }
        }
        let offset = (self.sway() * excess).trunc();
        if self.st_mode { offset } else { excess - offset }
    }
    pub fn sway(&self) -> f32 {
        // 0x4324b2 decrements a phase counter once per accepted move.
        let phase = if self.st_mode { self.near % self.period } else {
            (self.moves % self.period as u64) as i64
        };
        (std::f64::consts::TAU * phase as f64 / self.period as f64)
            .sin()
            .abs() as f32
    }
    /// WScrollST 角色立绘垂直偏移（像素，向下为正）。
    /// GENESIS 0x436493..0x43659b: the next frame wraps at the clip length
    /// before indexing the table. Missing clips use half a sine wave per period.
    pub fn char_sway_y(&self, frame: Option<(f64, usize)>, excess: i32) -> f32 {
        if !self.st_mode || excess <= 0 {
            return 0.0;
        }
        let n = self.sway_table.len();
        if let Some((pos, count)) = frame.filter(|&(_, count)| n > 0 && count > 0) {
            let i = pos.floor() as usize % count;
            let a = self.sway_table[i % n] as f64;
            let b = self.sway_table[((i + 1) % count) % n] as f64;
            return (a + (b - a) * pos.fract()).trunc() as f32;
        }
        let phase = ((self.elapsed / 10) % self.period) as f64 / self.period as f64;
        ((std::f64::consts::PI * phase).sin() * (excess / 2) as f64).trunc() as f32
    }
    pub fn matches_char(&self, resource: &str) -> bool {
        let Some(prefix) = self.char_prefix.as_deref() else {
            return false;
        };
        let base = crate::image_fx::base_name(resource);
        let tail = base.rsplit(['\\', '/']).next().unwrap_or(base);
        tail.len() >= prefix.len()
            && tail.is_char_boundary(prefix.len())
            && tail[..prefix.len()].eq_ignore_ascii_case(prefix)
    }
}

/// 前景旋转的两组坐标是源轴心与画面目标点。0x474a2d/0x42e4d4
/// 将时钟拨到终点，0x42ae51 在最后一帧固定到指定终角。
#[derive(Debug, Clone, PartialEq)]
pub struct FgRotation {
    pub source: [f32; 2],
    pub target: [f32; 2],
    pub angle: f32,
    pub waiting: bool,
    start: f32,
    end: f32,
    sign: f32,
    duration: i64,
    elapsed: i64,
    clock: MsClock,
}
impl FgRotation {
    pub fn command(slot: &mut Option<Self>, r: &eden_formats::script::Rotate) {
        let args = &r.args;
        match (r.sub.as_str(), args.len()) {
            ("end", 0) => {
                if let Some(rot) = slot {
                    rot.finish();
                }
            }
            ("wait", 0) => {
                if let Some(rot) = slot {
                    rot.waiting = rot.elapsed < rot.duration;
                }
            }
            ("start", 8) | ("set", 5) => {
                let v = |i: usize| args[i].script_int(0) as f32;
                let start = v(4).to_radians();
                let timed = args.len() == 8;
                let duration = if timed {
                    args[7].script_int(0).max(0)
                } else {
                    0
                };
                let end = if timed { v(5).to_radians() } else { start };
                *slot = Some(Self {
                    source: [v(0), v(1)],
                    target: [v(2), v(3)],
                    start,
                    end,
                    duration,
                    elapsed: 0,
                    waiting: false,
                    sign: if timed && v(6) == 0.0 { -1.0 } else { 1.0 },
                    angle: if duration == 0 { end } else { start },
                    clock: MsClock::default(),
                });
            }
            _ => log::warn!("rotateFG 参数不支持: {r:?}"),
        }
    }
    fn finish(&mut self) {
        self.elapsed = self.duration;
        self.angle = self.end;
        self.waiting = false;
    }
    pub fn tick(&mut self, skip: bool) {
        if self.elapsed >= self.duration {
            return;
        }
        self.elapsed = self.elapsed.saturating_add(self.clock.advance());
        if skip || self.elapsed >= self.duration {
            self.finish();
        } else {
            self.angle = self.start
                + self.sign
                    * (self.end - self.start).abs()
                    * (self.elapsed as f32 / self.duration as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_fades_in_through_respawns_and_covers_each_line_once() {
        let mut rain = RainEffect::new();
        assert_eq!(rain.drops.len(), 200);
        assert!(rain.drops.iter().all(|d| d.alpha == 0));
        for d in &rain.drops {
            let runs: Vec<_> = d.runs().collect();
            assert_eq!(runs.iter().map(|r| r[2]).sum::<i32>(), d.dy + 1);
            assert_eq!(runs.last().unwrap()[0], d.x + d.dx);
        }
        for _ in 0..200 { assert!(rain.tick()); }
        assert!(rain.drops.iter().all(|d| (32..160).contains(&d.alpha)));
        rain.fading = true;
        assert!((0..200).any(|_| !rain.tick()));
    }
    #[test]
    fn walking_layers_have_independent_speeds() {
        let mut w = WalkScroll::new(60, -2);
        for _ in 0..100 {
            w.tick();
        }
        // 0x461024 使用严格 >5；余量正好为 5 时下一次才进位。
        assert_eq!((w.near, w.far), (-20, -3));
        assert!((w.sway() - 0.8660254).abs() < 0.001);
        for _ in 0..10 { w.tick(); }
        assert_eq!((w.near, w.far), (-22, -4));
    }

    #[test]
    fn sync_follows_frame_and_scroll_uses_native_ticks() {
        let mut w = WalkScroll::new(60, -8);
        w.set_sync(5, vec![13, 23, 0]);
        for _ in 0..100 { w.tick(); }
        assert_eq!((w.near, w.far), (-80, -15)); // remainder == ratio waits for next movement
        for _ in 0..3 { w.tick(); }
        assert_eq!((w.near, w.far), (-82, -16));
        assert_eq!(w.foreground_y(40.0, Some(4)), 17.0);
        assert_eq!(w.foreground_y(40.0, Some(2)), 40.0);
        assert_eq!(w.foreground_y(10.0, Some(0)), 0.0);
    }
    #[test]
    fn wscroll_st_negates_speed_applies_ratio_and_sways_matching_char() {
        let table = WalkScroll::parse_sway_table(b"0\r\n10\r\n20\r\n10\r\n");
        assert_eq!(table, vec![0, 10, 20, 10]);
        let mut w = WalkScroll::new_st(
            "scroll\\bg01",
            Some("stw_sara".into()),
            Some("scroll\\bg01_sc.png".into()),
            table,
            400,
            -8,
            4,
        );
        assert_eq!(w.bg_far.as_deref(), Some("scroll\\bg01_f.png"));
        assert_eq!(w.bg_near.as_deref(), Some("scroll\\bg01_n.png"));
        assert!(w.matches_char("stw_sara04b01a03_01.png"));
        assert!(w.matches_char("sub\\STW_SARA_02.png"));
        assert!(!w.matches_char("stw_other_01.png"));
        for _ in 0..20 {
            w.tick();
        }
        // 20 ticks × 0.8 px/tick = 16 px, far = 16/4 = 4
        assert_eq!((w.near, w.far), (16, 4));
        assert_eq!((w.uv_offset(w.near), w.uv_offset(w.far)), (-16, -4));
        assert_eq!(w.char_sway_y(Some((3.5, 4)), 40), 5.0);
        let mut restored = WalkScroll::restore(&ron::to_string(&w).unwrap()).unwrap();
        restored.tick();
        assert_eq!((restored.near, restored.far), (16, 4));
        assert_eq!(w.char_sway_y(Some((2.26, 3)), 40), 14.0);
        assert_eq!(w.char_sway_y(Some((2.0, 3)), 0), 0.0);
        assert_eq!(w.char_sway_y(None, 41), 3.0);
        for _ in 20..200 { w.tick(); }
        assert_eq!(w.char_sway_y(None, 41), 20.0);
    }
    #[test]
    fn rotation_wait_and_end_use_the_active_clock() {
        use eden_formats::script::{NodeKind, ScriptIr};
        let mut rot = None;
        let run = |s: &str, slot: &mut Option<FgRotation>| {
            let ir = ScriptIr::parse(s);
            let NodeKind::RotateFg(r) = &ir.nodes[0].kind else {
                panic!()
            };
            FgRotation::command(slot, r);
        };
        run(".rotateFG end", &mut rot);
        assert!(rot.is_none());
        run(".rotateFG start 40 30 40 30 0 180 1 1000", &mut rot);
        run(".rotateFG wait", &mut rot);
        let r = rot.as_mut().unwrap();
        for _ in 0..50 {
            r.tick(false);
        }
        assert!(r.waiting && (r.angle.to_degrees() - 90.0).abs() < 0.001);
        run(".rotateFG end", &mut rot);
        let r = rot.unwrap();
        assert!(!r.waiting && (r.angle.to_degrees() - 180.0).abs() < 0.001);
    }
    #[test]
    fn finder_timer_counts_real_time_and_formats_digits() {
        let mut t = FinderTimer::default();
        t.set_seconds(3_725);
        assert_eq!(t.digits(), [1, 0, 2, 0, 5]);
        let mut changed = 0;
        for _ in 0..eden_vm::Scheduler::DEFAULT_TPS {
            if t.tick() {
                changed += 1;
            }
        }
        assert_eq!(t.seconds(), 3_726);
        assert_eq!(changed, 1);
        assert_eq!(t.battery(), "batFull.png");
        t.set_seconds(30_000);
        assert_eq!(t.battery(), "batLow.png");
        t.set_seconds(99_999);
        assert_eq!(t.digits(), [9, 5, 9, 5, 9]);
        assert_eq!(t.battery(), "batZero.png");
    }

    #[test]
    fn cutin_star_does_not_hide_and_release_all_clears() {
        let exists = |n: &str| n != "*";
        let mut c = CutinLayer::default();
        c.load("a.png", exists);
        c.present("a.png", exists);
        assert_eq!(c.shown.as_deref(), Some("a.png"));
        c.present("*", exists);
        assert_eq!(
            c.shown.as_deref(),
            Some("a.png"),
            "`*` 载入失败，上一张继续显示"
        );
        c.present("b.png", exists);
        assert_eq!(c.shown.as_deref(), Some("b.png"));
        c.release("b.png");
        assert_eq!(c.shown, None);
        c.present("a.png", exists);
        c.release_all();
        assert_eq!(c, CutinLayer::default());
    }

    #[test]
    fn effect_cutin_slides_in_holds_and_slides_out() {
        set_canvas(800, 600);
        let mut c = EffectCutin::new("ev_x.png", 800, 300, 100, 1000);
        assert_eq!((c.x, c.y), (-800, 150));
        let mut sound = None;
        for _ in 0..30 {
            if let Some(s) = c.tick() {
                sound = Some(s);
            }
            if c.state == 1 {
                break;
            }
        }
        assert_eq!(c.x, 0);
        assert_eq!(sound.as_deref(), Some("ev_x.wav"));
        for _ in 0..eden_vm::Scheduler::DEFAULT_TPS {
            c.tick();
        }
        assert!(c.finished());
        // 停留为负时一直停着。
        let mut forever = EffectCutin::new("ev_y.png", 400, 700, -1, -100);
        assert_eq!((forever.x, forever.y), (800, 0));
        for _ in 0..600 {
            forever.tick();
        }
        assert_eq!((forever.x, forever.finished()), (0, false));
    }

    #[test]
    fn snow2_uses_one_motion_unit_per_vm_tick() {
        set_canvas(800, 600);
        for name in ["Snow2", "Snow2H", "Snow2HR"] {
            let mut s = Snow2Effect::new(name, "p", 1, 32).unwrap();
            let mut p = s.spawn(false);
            p.fx = 100 << 16;
            p.fy = 100 << 16;
            p.dir = true;
            p.vx = 123;
            p.vy = 456;
            s.particles.push(p);
            for tick in 1..=16 {
                s.tick();
                let p = &s.particles[0];
                assert_eq!((p.fx, p.fy), ((100 << 16) + 123*tick, (100 << 16) + 456*tick));
            }
            assert_eq!(s.alpha, 1);
        }
    }

    #[test]
    fn snow2_ramps_count_and_fades_out() {
        set_canvas(800, 600);
        let mut s = Snow2Effect::new("Snow2H", "p", 10, -32).unwrap();
        assert!(s.horizontal && !s.mirrored && !s.trails);
        for _ in 0..110 {
            assert!(s.tick());
        }
        assert_eq!(s.particles.len(), 10);
        assert_eq!(s.alpha, 256);
        assert!(s.particles.iter().all(|p| p.tier <= 2));
        s.target = 3;
        for _ in 0..12000 {
            s.tick();
        }
        assert_eq!(s.particles.len(), 3);
        s.fadeout();
        let mut alive = true;
        for _ in 0..eden_vm::Scheduler::DEFAULT_TPS {
            alive = s.tick();
            if !alive {
                break;
            }
        }
        assert!(!alive);
        assert!(Snow2Effect::new("Snow3", "p", 1, 1).is_none());
        let trails = Snow2Effect::new("Snow2", "p", 5, 8).unwrap();
        assert!(trails.trails && !trails.horizontal);
    }
}
