//! 屏上快捷栏：布局、触摸状态机与分层绘制。
//! 只依赖 `QuickStatus` 和屏幕尺寸，不认识任何作品；动作交回宿主调用引擎。
mod paint;
mod strings;

use eden_engine::{GlyphAtlas, OverlayBitmap, OverlayLayer, QuickStatus};
use paint::{Canvas, Color, Shape};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use strings::{Strings, JA, ZH};

const LONG_PRESS: Duration = Duration::from_millis(450);
const AUTO_COLLAPSE: Duration = Duration::from_secs(6);
const DIM_AFTER: Duration = Duration::from_secs(3);
const OPEN_ANIM: f32 = 0.15;
const TOAST: f32 = 1.8;

const PANEL: Color = [0.07, 0.08, 0.11, 0.86];
const EDGE: Color = [1.0, 1.0, 1.0, 0.14];
const INK: Color = [0.96, 0.97, 1.0, 0.96];
const FAINT: Color = [0.96, 0.97, 1.0, 0.28];
const ACCENT: Color = [0.28, 0.58, 0.98, 0.95];
const PRESS: Color = [1.0, 1.0, 1.0, 0.18];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Skip,
    Auto,
    Hide,
    Backlog,
    QuickSave,
    QuickLoad,
    Save,
    Load,
    Config,
    Title,
}
pub const ITEMS: [Item; 10] = [
    Item::Skip,
    Item::Auto,
    Item::Hide,
    Item::Backlog,
    Item::QuickSave,
    Item::QuickLoad,
    Item::Save,
    Item::Load,
    Item::Config,
    Item::Title,
];

/// 宿主需要在引擎上执行的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ToggleSkip,
    ToggleAuto,
    TogglePanel,
    Backlog,
    QuickSave,
    QuickLoad,
    Save,
    Load,
    Config,
    Title,
    /// 按住快进开始 / 结束。
    HoldSkip(bool),
    /// 弹出确认框前停掉自动和快进。
    StopAdvance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Notice {
    Saved,
    SaveFailed,
    Loaded,
    LoadFailed,
    NoQuickSave,
    SaveForbidden,
    NoBacklog,
    UnreadStop,
    BarOn,
    BarOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Debug, Default, PartialEq)]
pub struct Reply {
    /// 触摸已被快捷栏接管，不能再传给游戏画面。
    pub consumed: bool,
    pub action: Option<Action>,
}

/// 物理像素尺寸；`bar` 是游戏画面单侧黑边宽度。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub width: f32,
    pub height: f32,
    pub density: f32,
    pub bar: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Prefs {
    enabled: bool,
    left: bool,
    /// 把手在可移动高度中的位置，0 顶部 1 底部。
    y: f32,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            enabled: true,
            left: false,
            y: 0.22,
        }
    }
}
impl Prefs {
    fn parse(text: &str) -> Self {
        let mut prefs = Self::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            match key {
                "enabled" => prefs.enabled = value != "0",
                "side" => prefs.left = value == "left",
                "y" => {
                    if let Ok(y) = value.parse::<f32>() {
                        if y.is_finite() {
                            prefs.y = y.clamp(0.0, 1.0);
                        }
                    }
                }
                _ => {}
            }
        }
        prefs
    }
    fn encode(&self) -> String {
        format!(
            "enabled={}\nside={}\ny={:.3}\n",
            u8::from(self.enabled),
            if self.left { "left" } else { "right" },
            self.y
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Handle,
    Cell(usize),
    /// 面板内的空隙，或已失效的按下。
    Inert,
    Outside,
    /// true 为确认按钮。
    Button(bool),
    Scrim,
}

#[derive(Debug, Clone, Copy)]
struct Press {
    id: u64,
    at: Instant,
    start: (f32, f32),
    now: (f32, f32),
    target: Target,
    long: bool,
    dragging: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Ask {
    Title,
    QuickLoad,
}

#[derive(Debug, Clone, Copy)]
struct Panel {
    rect: [f32; 4],
    columns: usize,
    cell: (f32, f32),
    pad: f32,
}
impl Panel {
    fn cell_rect(&self, index: usize) -> [f32; 4] {
        let (col, row) = (index % self.columns, index / self.columns);
        [
            self.rect[0] + self.pad + col as f32 * self.cell.0,
            self.rect[1] + self.pad + row as f32 * self.cell.1,
            self.cell.0,
            self.cell.1,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Scrim,
    Panel,
    Handle,
    Hint,
    Dialog,
    Toast,
}

pub struct QuickBar {
    font: GlyphAtlas,
    path: Option<PathBuf>,
    prefs: Prefs,
    screen: Screen,
    open: bool,
    /// 上次展开或收起的时刻，驱动短动效。
    turned: Option<Instant>,
    active_at: Instant,
    press: Option<Press>,
    dialog: Option<Ask>,
    toast: Option<(Notice, Instant)>,
    holding: bool,
    cache: HashMap<Part, Arc<OverlayBitmap>>,
}

fn inside(rect: [f32; 4], x: f32, y: f32) -> bool {
    x >= rect[0] && x < rect[0] + rect[2] && y >= rect[1] && y < rect[1] + rect[3]
}

impl QuickBar {
    pub fn new(font: GlyphAtlas, path: Option<PathBuf>, now: Instant) -> Self {
        let prefs = path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| Prefs::parse(&text))
            .unwrap_or_default();
        Self {
            font,
            path,
            prefs,
            screen: Screen {
                width: 1280.0,
                height: 720.0,
                density: 1.5,
                bar: 0.0,
            },
            open: false,
            turned: None,
            active_at: now,
            press: None,
            dialog: None,
            toast: None,
            holding: false,
            cache: HashMap::new(),
        }
    }
    pub fn set_screen(&mut self, screen: Screen) {
        if self.screen != screen {
            self.screen = screen;
            self.cache.clear();
        }
    }
    pub fn enabled(&self) -> bool {
        self.prefs.enabled
    }
    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }
    pub fn set_enabled(&mut self, enabled: bool, now: Instant) {
        self.prefs.enabled = enabled;
        self.set_open(false, now);
        self.save_prefs();
        self.notify(
            if enabled {
                Notice::BarOn
            } else {
                Notice::BarOff
            },
            now,
        );
    }
    pub fn notify(&mut self, notice: Notice, now: Instant) {
        self.toast = Some((notice, now));
        self.active_at = now;
    }
    fn save_prefs(&self) {
        if let Some(path) = &self.path {
            if let Err(error) = std::fs::write(path, self.prefs.encode()) {
                log::warn!("快捷栏设置写入失败：{error}");
            }
        }
    }
    fn visible(&self, status: &QuickStatus) -> bool {
        self.prefs.enabled && status.available
    }
    fn set_open(&mut self, open: bool, now: Instant) {
        if self.open != open {
            self.open = open;
            self.turned = Some(now);
        }
        self.active_at = now;
    }
    fn dp(&self, value: f32) -> f32 {
        value * self.screen.density
    }

    /// 黑边够宽就整个放进黑边：窄黑边单列，宽黑边双列；没有黑边时展开期间临时盖在画面边缘。
    fn panel(&self) -> Panel {
        let Screen {
            width, height, bar, ..
        } = self.screen;
        let (margin, pad) = (self.dp(3.0), self.dp(2.0));
        let usable = height - margin * 2.0 - pad * 2.0;
        let single = bar >= self.dp(34.0) && bar < self.dp(104.0) && usable / 10.0 >= self.dp(32.0);
        let columns = if single { 1 } else { 2 };
        let rows = ITEMS.len() / columns;
        let cell_w = if single {
            bar.min(self.dp(64.0)) - pad * 2.0
        } else {
            self.dp(52.0)
        };
        let cell_h = self.dp(54.0).min(usable / rows as f32);
        let (w, h) = (
            cell_w * columns as f32 + pad * 2.0,
            cell_h * rows as f32 + pad * 2.0,
        );
        let inset = if bar >= w { (bar - w) * 0.5 } else { margin };
        let x = if self.prefs.left {
            inset
        } else {
            width - w - inset
        };
        let handle_mid = self.handle_top() + self.handle_size().1 * 0.5;
        let y = (handle_mid - h * 0.5).clamp(margin, (height - h - margin).max(margin));
        Panel {
            rect: [x, y, w, h],
            columns,
            cell: (cell_w, cell_h),
            pad,
        }
    }
    fn handle_size(&self) -> (f32, f32) {
        let w = if self.screen.bar >= self.dp(20.0) {
            self.dp(26.0).min(self.screen.bar - self.dp(4.0))
        } else {
            self.dp(20.0)
        };
        (w, self.dp(50.0))
    }
    fn handle_top(&self) -> f32 {
        (self.screen.height - self.handle_size().1) * self.prefs.y
    }
    /// 收起时贴边（黑边内居中），展开时滑到面板内侧当收起按钮。
    fn handle_rect(&self, progress: f32) -> [f32; 4] {
        let (w, h) = self.handle_size();
        if let Some(press) = self
            .press
            .filter(|p| p.dragging && p.target == Target::Handle)
        {
            let x = (press.now.0 - w * 0.5).clamp(0.0, self.screen.width - w);
            let y = (press.now.1 - h * 0.5).clamp(0.0, self.screen.height - h);
            return [x, y, w, h];
        }
        let inset = if self.screen.bar >= w {
            (self.screen.bar - w) * 0.5
        } else {
            0.0
        };
        let closed = if self.prefs.left {
            inset
        } else {
            self.screen.width - w - inset
        };
        let panel = self.panel().rect;
        let gap = self.dp(4.0);
        let open = if self.prefs.left {
            panel[0] + panel[2] + gap
        } else {
            panel[0] - w - gap
        };
        [closed + (open - closed) * progress, self.handle_top(), w, h]
    }
    fn progress(&self, now: Instant) -> f32 {
        let t = self.turned.map_or(1.0, |at| {
            (now.saturating_duration_since(at).as_secs_f32() / OPEN_ANIM).min(1.0)
        });
        let eased = 1.0 - (1.0 - t).powi(3);
        if self.open {
            eased
        } else {
            1.0 - eased
        }
    }
    fn dialog_rects(&self) -> ([f32; 4], [f32; 4], [f32; 4]) {
        let w = self.dp(320.0).min(self.screen.width * 0.9);
        let h = self.dp(148.0);
        let x = (self.screen.width - w) * 0.5;
        let y = (self.screen.height - h) * 0.5;
        let gap = self.dp(14.0);
        let bw = (w - gap * 3.0) * 0.5;
        let bh = self.dp(40.0);
        let by = y + h - bh - gap;
        (
            [x, y, w, h],
            [x + gap, by, bw, bh],
            [x + gap * 2.0 + bw, by, bw, bh],
        )
    }
    fn target_at(&self, x: f32, y: f32, status: &QuickStatus, now: Instant) -> Option<Target> {
        if self.dialog.is_some() {
            let (_, cancel, confirm) = self.dialog_rects();
            return Some(if inside(confirm, x, y) {
                Target::Button(true)
            } else if inside(cancel, x, y) {
                Target::Button(false)
            } else {
                Target::Scrim
            });
        }
        if !self.visible(status) {
            return None;
        }
        let [hx, hy, hw, hh] = self.handle_rect(self.progress(now));
        let slack = self.dp(6.0);
        if inside(
            [hx - slack, hy - slack, hw + slack * 2.0, hh + slack * 2.0],
            x,
            y,
        ) {
            return Some(Target::Handle);
        }
        if !self.open {
            return None;
        }
        let panel = self.panel();
        if !inside(panel.rect, x, y) {
            return Some(Target::Outside);
        }
        Some(
            (0..ITEMS.len())
                .find(|&i| inside(panel.cell_rect(i), x, y))
                .map_or(Target::Inert, Target::Cell),
        )
    }
    fn enabled_item(item: Item, status: &QuickStatus) -> bool {
        if status.backlog {
            return item == Item::Backlog;
        }
        match item {
            Item::Save | Item::Load | Item::QuickSave => status.can_save,
            Item::QuickLoad => status.can_save && status.quick_slot.is_some(),
            Item::Backlog => status.can_backlog,
            _ => true,
        }
    }
    fn activate(&mut self, index: usize, status: &QuickStatus, now: Instant) -> Option<Action> {
        let item = ITEMS[index];
        if !Self::enabled_item(item, status) {
            if !status.backlog {
                self.notify(
                    match item {
                        Item::Backlog => Notice::NoBacklog,
                        Item::QuickLoad if status.can_save => Notice::NoQuickSave,
                        _ => Notice::SaveForbidden,
                    },
                    now,
                );
            }
            return None;
        }
        // 开关类保持展开，让高亮状态可见。
        if !matches!(item, Item::Skip | Item::Auto) {
            self.set_open(false, now);
        }
        Some(match item {
            Item::Skip => Action::ToggleSkip,
            Item::Auto => Action::ToggleAuto,
            Item::Hide => Action::TogglePanel,
            Item::Backlog => Action::Backlog,
            Item::QuickSave => Action::QuickSave,
            Item::Save => Action::Save,
            Item::Load => Action::Load,
            Item::Config => Action::Config,
            Item::QuickLoad => {
                self.dialog = Some(Ask::QuickLoad);
                Action::StopAdvance
            }
            Item::Title => {
                self.dialog = Some(Ask::Title);
                Action::StopAdvance
            }
        })
    }
    pub fn touch(
        &mut self,
        phase: Touch,
        id: u64,
        x: f32,
        y: f32,
        status: &QuickStatus,
        now: Instant,
    ) -> Reply {
        let mut reply = Reply {
            consumed: true,
            action: None,
        };
        if phase == Touch::Down {
            let Some(target) = self.target_at(x, y, status, now) else {
                reply.consumed = false;
                return reply;
            };
            self.active_at = now;
            // 第二根手指落在控件上时只吞掉，不打断正在进行的按下。
            if self.press.is_none() {
                self.press = Some(Press {
                    id,
                    at: now,
                    start: (x, y),
                    now: (x, y),
                    target,
                    long: false,
                    dragging: false,
                });
            }
            return reply;
        }
        let Some(mut press) = self.press.filter(|press| press.id == id) else {
            reply.consumed = false;
            return reply;
        };
        self.active_at = now;
        press.now = (x, y);
        if phase == Touch::Move {
            if press.target == Target::Handle
                && (x - press.start.0).hypot(y - press.start.1) > self.dp(10.0)
            {
                press.dragging = true;
            }
            self.press = Some(press);
            return reply;
        }
        self.press = None;
        if self.holding {
            self.holding = false;
            reply.action = Some(Action::HoldSkip(false));
            return reply;
        }
        if phase == Touch::Cancel {
            return reply;
        }
        if press.dragging {
            let (_, h) = self.handle_size();
            self.prefs.left = x < self.screen.width * 0.5;
            self.prefs.y = ((y - h * 0.5) / (self.screen.height - h).max(1.0)).clamp(0.0, 1.0);
            self.save_prefs();
            return reply;
        }
        if press.long || self.target_at(x, y, status, now) != Some(press.target) {
            return reply;
        }
        match press.target {
            Target::Handle => self.set_open(!self.open, now),
            Target::Outside => self.set_open(false, now),
            Target::Cell(index) => reply.action = self.activate(index, status, now),
            Target::Button(confirm) => {
                if confirm {
                    reply.action = self.confirm();
                } else {
                    self.dialog = None;
                }
            }
            Target::Scrim => self.dialog = None,
            Target::Inert => {}
        }
        reply
    }
    pub fn confirm(&mut self) -> Option<Action> {
        self.dialog.take().map(|ask| match ask {
            Ask::Title => Action::Title,
            Ask::QuickLoad => Action::QuickLoad,
        })
    }
    /// 返回键：先关确认框，再收面板。返回是否已处理。
    pub fn back(&mut self, now: Instant) -> bool {
        if self.dialog.take().is_some() {
            return true;
        }
        if self.open {
            self.set_open(false, now);
            return true;
        }
        false
    }
    /// 窗口挂起时放开按住中的快进。
    pub fn cancel(&mut self) -> Option<Action> {
        self.press = None;
        std::mem::take(&mut self.holding).then_some(Action::HoldSkip(false))
    }
    pub fn tick(&mut self, status: &QuickStatus, now: Instant) -> Option<Action> {
        if !self.visible(status) {
            self.open = false;
            self.turned = None;
            self.dialog = None;
            if let Some(press) = &mut self.press {
                press.target = Target::Inert;
                press.dragging = false;
            }
            return std::mem::take(&mut self.holding).then_some(Action::HoldSkip(false));
        }
        if let Some(press) = &mut self.press {
            if let Target::Cell(index) = press.target {
                if !press.long && now.saturating_duration_since(press.at) >= LONG_PRESS {
                    press.long = true;
                    if ITEMS[index] == Item::Skip && Self::enabled_item(Item::Skip, status) {
                        self.holding = true;
                        return Some(Action::HoldSkip(true));
                    }
                }
            }
        } else if self.open && now.saturating_duration_since(self.active_at) >= AUTO_COLLAPSE {
            self.set_open(false, now);
        }
        None
    }

    fn bitmap(
        &mut self,
        part: Part,
        key: impl Hash,
        draw: impl FnOnce(&GlyphAtlas) -> Canvas,
    ) -> Arc<OverlayBitmap> {
        let mut hasher = DefaultHasher::new();
        part.hash(&mut hasher);
        key.hash(&mut hasher);
        let id = hasher.finish();
        if let Some(found) = self.cache.get(&part).filter(|b| b.id == id) {
            return found.clone();
        }
        let canvas = draw(&self.font);
        let bitmap = Arc::new(OverlayBitmap {
            id,
            width: canvas.width,
            height: canvas.height,
            rgba: canvas.rgba(),
        });
        self.cache.insert(part, bitmap.clone());
        bitmap
    }
    fn layer(bitmap: Arc<OverlayBitmap>, x: f32, y: f32, alpha: f32) -> OverlayLayer {
        let rect = [
            x.round(),
            y.round(),
            bitmap.width as f32,
            bitmap.height as f32,
        ];
        OverlayLayer {
            bitmap,
            rect,
            alpha,
        }
    }
    fn panel_layer(
        &mut self,
        status: &QuickStatus,
        text: &'static Strings,
        progress: f32,
    ) -> OverlayLayer {
        let panel = self.panel();
        let density = self.screen.density;
        let pressed = match self.press {
            Some(Press {
                target: Target::Cell(index),
                ..
            }) => Some(index),
            _ => None,
        };
        let [x, y, w, h] = panel.rect;
        let holding = self.holding;
        let key = (
            w as u32,
            h as u32,
            panel.columns,
            status.chinese,
            (
                status.auto,
                status.skip || holding,
                status.panel_hidden,
                status.backlog,
            ),
            ITEMS.map(|item| Self::enabled_item(item, status)),
            pressed,
        );
        let bitmap = self.bitmap(Part::Panel, key, |font| {
            let mut canvas = Canvas::new(w, h);
            let dp = |v: f32| v * density;
            let all = [0.0, 0.0, w, h];
            canvas.rrect(all, dp(14.0), PANEL);
            canvas.outline(all, dp(14.0), dp(0.8).max(1.0), EDGE);
            for (index, &item) in ITEMS.iter().enumerate() {
                let cell = panel.cell_rect(index);
                let cell = [cell[0] - x, cell[1] - y, cell[2], cell[3]];
                let inner = [
                    cell[0] + dp(1.0),
                    cell[1] + dp(1.5),
                    cell[2] - dp(2.0),
                    cell[3] - dp(3.0),
                ];
                let enabled = Self::enabled_item(item, status);
                let on = match item {
                    Item::Auto => status.auto,
                    Item::Skip => status.skip || holding,
                    Item::Hide => status.panel_hidden,
                    Item::Backlog => status.backlog,
                    _ => false,
                };
                if on {
                    canvas.rrect(inner, dp(10.0), ACCENT);
                }
                let down = pressed == Some(index) && enabled;
                if down {
                    canvas.rrect(inner, dp(10.0), PRESS);
                }
                let color = if enabled { INK } else { FAINT };
                let cx = cell[0] + cell[2] * 0.5;
                let half = (cell[3] * 0.21).min(cell[2] * 0.3) * if down { 0.9 } else { 1.0 };
                canvas.icon(
                    icon(item, status),
                    cx,
                    cell[1] + cell[3] * 0.38,
                    half,
                    (half * 0.18).max(1.5),
                    color,
                );
                let label = if status.backlog && item == Item::Backlog {
                    text.close_backlog
                } else {
                    text.labels[index]
                };
                let size = (cell[3] * 0.22).min(dp(11.0));
                canvas.text(
                    font,
                    label,
                    cx,
                    cell[1] + cell[3] * 0.78,
                    size,
                    cell[2] - dp(2.0),
                    color,
                );
            }
            canvas
        });
        let slide = self.dp(24.0) * (1.0 - progress) * if self.prefs.left { -1.0 } else { 1.0 };
        Self::layer(bitmap, x + slide, y, progress)
    }
    fn handle_layer(&mut self, status: &QuickStatus, progress: f32, now: Instant) -> OverlayLayer {
        let [x, y, w, h] = self.handle_rect(progress);
        let density = self.screen.density;
        let running = status.skip || status.auto || self.holding;
        let toward_left = self.open == self.prefs.left;
        let shapes: &[Shape] = if self.open || !running {
            if toward_left {
                paint::CHEVRON_LEFT
            } else {
                paint::CHEVRON_RIGHT
            }
        } else if status.auto {
            paint::AUTO
        } else {
            paint::SKIP
        };
        let key = (
            w as u32,
            h as u32,
            running,
            self.open,
            toward_left,
            status.auto,
        );
        let bitmap = self.bitmap(Part::Handle, key, |_| {
            let mut canvas = Canvas::new(w, h);
            let dp = |v: f32| v * density;
            let all = [0.0, 0.0, w, h];
            canvas.rrect(
                all,
                w * 0.5,
                if running {
                    ACCENT
                } else {
                    [0.07, 0.08, 0.11, 0.62]
                },
            );
            canvas.outline(all, w * 0.5, dp(0.8).max(1.0), [1.0, 1.0, 1.0, 0.28]);
            canvas.icon(
                shapes,
                w * 0.5,
                h * 0.5,
                (w * 0.3).min(dp(8.0)),
                dp(1.7),
                INK,
            );
            canvas
        });
        let idle = now.saturating_duration_since(self.active_at);
        let dim = if self.open || self.press.is_some() || running {
            0.0
        } else {
            (idle.saturating_sub(DIM_AFTER).as_secs_f32() / 0.5).min(1.0)
        };
        Self::layer(bitmap, x, y, 1.0 - dim * 0.5)
    }
    fn hint_layer(
        &mut self,
        index: usize,
        status: &QuickStatus,
        text: &'static Strings,
    ) -> OverlayLayer {
        let density = self.screen.density;
        let hint = if status.backlog && ITEMS[index] == Item::Backlog {
            text.close_backlog
        } else {
            text.hints[index]
        };
        let size = self.dp(13.0);
        let w = paint::text_width(&self.font, hint, size) + self.dp(24.0);
        let h = self.dp(32.0);
        let bitmap = self.bitmap(Part::Hint, (hint, w as u32), |font| {
            pill(font, hint, w, h, size, density)
        });
        let panel = self.panel();
        let cell = panel.cell_rect(index);
        let clear = self.handle_size().0 + self.dp(10.0);
        let x = if self.prefs.left {
            panel.rect[0] + panel.rect[2] + clear
        } else {
            panel.rect[0] - clear - w
        };
        let y = cell[1] + (cell[3] - h) * 0.5;
        Self::layer(
            bitmap,
            x.clamp(0.0, (self.screen.width - w).max(0.0)),
            y,
            1.0,
        )
    }
    fn dialog_layers(
        &mut self,
        ask: Ask,
        status: &QuickStatus,
        text: &'static Strings,
    ) -> [OverlayLayer; 2] {
        let scrim = self.bitmap(Part::Scrim, 0u8, |_| {
            let mut canvas = Canvas::new(1.0, 1.0);
            canvas.rrect([-1.0, -1.0, 3.0, 3.0], 0.0, [0.0, 0.0, 0.0, 0.5]);
            canvas
        });
        let scrim = OverlayLayer {
            bitmap: scrim,
            rect: [0.0, 0.0, self.screen.width, self.screen.height],
            alpha: 1.0,
        };
        let (card, cancel, confirm) = self.dialog_rects();
        let density = self.screen.density;
        let pressed = match self.press {
            Some(Press {
                target: Target::Button(button),
                ..
            }) => Some(button),
            _ => None,
        };
        let key = (ask, status.chinese, card[2] as u32, pressed);
        let bitmap = self.bitmap(Part::Dialog, key, |font| {
            let mut canvas = Canvas::new(card[2], card[3]);
            let dp = |v: f32| v * density;
            let all = [0.0, 0.0, card[2], card[3]];
            canvas.rrect(all, dp(18.0), [0.09, 0.10, 0.14, 0.97]);
            canvas.outline(all, dp(18.0), dp(0.8).max(1.0), EDGE);
            let (title, body) = match ask {
                Ask::Title => (text.title_ask, text.title_body),
                Ask::QuickLoad => (text.load_ask, text.load_body),
            };
            let max = card[2] - dp(28.0);
            canvas.text(font, title, card[2] * 0.5, dp(34.0), dp(17.0), max, INK);
            canvas.text(
                font,
                body,
                card[2] * 0.5,
                dp(66.0),
                dp(13.0),
                max,
                [0.96, 0.97, 1.0, 0.68],
            );
            for (button, rect, label) in
                [(false, cancel, text.cancel), (true, confirm, text.confirm)]
            {
                let local = [rect[0] - card[0], rect[1] - card[1], rect[2], rect[3]];
                canvas.rrect(
                    local,
                    dp(11.0),
                    if button {
                        ACCENT
                    } else {
                        [1.0, 1.0, 1.0, 0.10]
                    },
                );
                if pressed == Some(button) {
                    canvas.rrect(local, dp(11.0), PRESS);
                }
                canvas.text(
                    font,
                    label,
                    local[0] + local[2] * 0.5,
                    local[1] + local[3] * 0.5,
                    dp(14.0),
                    local[2],
                    INK,
                );
            }
            canvas
        });
        [scrim, Self::layer(bitmap, card[0], card[1], 1.0)]
    }
    fn toast_layer(
        &mut self,
        status: &QuickStatus,
        text: &'static Strings,
        now: Instant,
    ) -> Option<OverlayLayer> {
        let (notice, at) = self.toast?;
        let age = now.saturating_duration_since(at).as_secs_f32();
        if age >= TOAST {
            self.toast = None;
            return None;
        }
        let message = match notice {
            Notice::Saved => text.saved,
            Notice::SaveFailed => text.save_failed,
            Notice::Loaded => text.loaded,
            Notice::LoadFailed => text.load_failed,
            Notice::NoQuickSave => text.no_quick_save,
            Notice::SaveForbidden => text.save_forbidden,
            Notice::NoBacklog => text.no_backlog,
            Notice::UnreadStop => text.unread_stop,
            Notice::BarOn => text.bar_on,
            Notice::BarOff => text.bar_off,
        };
        let density = self.screen.density;
        let size = self.dp(13.0);
        let w =
            (paint::text_width(&self.font, message, size) + self.dp(28.0)).min(self.screen.width);
        let h = self.dp(34.0);
        let bitmap = self.bitmap(Part::Toast, (notice, status.chinese, w as u32), |font| {
            pill(font, message, w, h, size, density)
        });
        let alpha = ((TOAST - age) / 0.3).min(age / 0.1 + 0.2).min(1.0);
        Some(Self::layer(
            bitmap,
            (self.screen.width - w) * 0.5,
            self.dp(14.0),
            alpha,
        ))
    }
    /// 本帧要叠加的图层，从下到上。
    pub fn layers(&mut self, status: &QuickStatus, now: Instant) -> Vec<OverlayLayer> {
        let text = if status.chinese { &ZH } else { &JA };
        let mut layers = Vec::new();
        if self.visible(status) {
            let progress = self.progress(now);
            if progress > 0.01 {
                layers.push(self.panel_layer(status, text, progress));
            }
            layers.push(self.handle_layer(status, progress, now));
            if let Some(Press {
                target: Target::Cell(index),
                long: true,
                ..
            }) = self.press
            {
                layers.push(self.hint_layer(index, status, text));
            }
            if let Some(ask) = self.dialog {
                layers.extend(self.dialog_layers(ask, status, text));
            }
        }
        layers.extend(self.toast_layer(status, text, now));
        layers
    }
}

fn icon(item: Item, status: &QuickStatus) -> &'static [Shape] {
    match item {
        Item::Skip => paint::SKIP,
        Item::Auto => paint::AUTO,
        Item::Hide if status.panel_hidden => paint::EYE,
        Item::Hide => paint::EYE_OFF,
        Item::Backlog if status.backlog => paint::CROSS,
        Item::Backlog => paint::HISTORY,
        Item::QuickSave => paint::QUICK_SAVE,
        Item::QuickLoad => paint::QUICK_LOAD,
        Item::Save => paint::SAVE,
        Item::Load => paint::LOAD,
        Item::Config => paint::GEAR,
        Item::Title => paint::HOME,
    }
}

fn pill(font: &GlyphAtlas, message: &str, w: f32, h: f32, size: f32, density: f32) -> Canvas {
    let mut canvas = Canvas::new(w, h);
    let all = [0.0, 0.0, w, h];
    canvas.rrect(all, h * 0.5, PANEL);
    canvas.outline(all, h * 0.5, (0.8 * density).max(1.0), EDGE);
    canvas.text(font, message, w * 0.5, h * 0.5, size, w - h * 0.5, INK);
    canvas
}

#[cfg(test)]
mod tests;
