//! 子目录界面族（`sidemenu\`、`rclick\`、`dlg\` 等放在子目录里的作品）的游戏内菜单。
//!
//! 坐标取自原程序数据段的布局表（1280x720 画布）；素材是否存在由调用方按资源名判断，
//! 不按作品名区分。

fn inside(r: [f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}

/// 侧边菜单 `sidemenu/base{Auto,Skip}.png`（172x500）的位置与 7 个按钮。
pub const SIDE_POS: [f32; 2] = [1108.0, 21.0];
pub const SIDE_SIZE: [f32; 2] = [172.0, 500.0];
pub const SIDE_ITEMS: [[f32; 4]; 7] = [
    [1120.0, 40.0, 1272.0, 84.0],
    [1120.0, 92.0, 1272.0, 136.0],
    [1120.0, 144.0, 1272.0, 188.0],
    [1120.0, 196.0, 1272.0, 240.0],
    [1120.0, 248.0, 1272.0, 292.0],
    [1120.0, 300.0, 1272.0, 344.0],
    [1120.0, 456.0, 1272.0, 500.0],
];
/// 指针移到（或点到）画面右缘这一条时滑出。
pub const SIDE_EDGE: f32 = 1256.0;
const SIDE_STEPS: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideCmd {
    AutoSkip,
    QuickSave,
    TextWindow,
    Save,
    Load,
    System,
    Title,
}
const SIDE_CMDS: [SideCmd; 7] = [
    SideCmd::AutoSkip,
    SideCmd::QuickSave,
    SideCmd::TextWindow,
    SideCmd::Save,
    SideCmd::Load,
    SideCmd::System,
    SideCmd::Title,
];
impl SideCmd {
    pub fn needs_save(self) -> bool {
        matches!(self, SideCmd::QuickSave | SideCmd::Save | SideCmd::Load)
    }
}

#[derive(Debug, Clone, Default)]
pub struct SideMenu {
    open: bool,
    t: u8,
    pub hover: Option<usize>,
    press: Option<usize>,
}
impl SideMenu {
    pub fn visible(&self) -> bool {
        self.t > 0
    }
    fn fully_open(&self) -> bool {
        self.open && self.t >= SIDE_STEPS
    }
    pub fn hide_now(&mut self) {
        *self = Self::default();
    }
    pub fn tick(&mut self, allowed: bool) {
        if !allowed {
            self.open = false;
            self.hover = None;
            self.press = None;
        }
        if self.open {
            self.t = (self.t + 1).min(SIDE_STEPS);
        } else {
            self.t = self.t.saturating_sub(1);
        }
    }
    /// 滑入进度 0..1（右侧滑出，同时淡入）。
    pub fn progress(&self) -> f32 {
        f32::from(self.t) / f32::from(SIDE_STEPS)
    }
    pub fn origin(&self) -> [f32; 2] {
        let p = self.progress();
        [SIDE_POS[0] + (1.0 - p) * (SIDE_SIZE[0] * 0.5), SIDE_POS[1]]
    }
    fn panel_rect() -> [f32; 4] {
        [SIDE_POS[0], SIDE_POS[1], SIDE_POS[0] + SIDE_SIZE[0], SIDE_POS[1] + SIDE_SIZE[1]]
    }
    fn item_at(x: f32, y: f32) -> Option<usize> {
        SIDE_ITEMS.iter().position(|&r| inside(r, x, y))
    }
    pub fn pointer_moved(&mut self, x: f32, y: f32, allowed: bool) {
        if !allowed {
            return;
        }
        if !self.open && x >= SIDE_EDGE && y < SIDE_POS[1] + SIDE_SIZE[1] {
            self.open = true;
        } else if self.open && !inside(Self::panel_rect(), x, y) && x < SIDE_POS[0] - 16.0 {
            self.open = false;
        }
        self.hover = if self.fully_open() { Self::item_at(x, y) } else { None };
    }
    /// 按下：返回 true 表示事件已被菜单吃掉（不推进正文）。
    pub fn pressed(&mut self, x: f32, y: f32, allowed: bool) -> bool {
        self.press = None;
        if !allowed {
            return false;
        }
        if !self.open {
            if x >= SIDE_EDGE && y < SIDE_POS[1] + SIDE_SIZE[1] {
                self.open = true;
                return true;
            }
            return false;
        }
        if inside(Self::panel_rect(), x, y) {
            // 滑入途中按下的不算点按钮，免得触屏点开的同一下误触。
            if self.fully_open() {
                self.press = Self::item_at(x, y);
            }
            return true;
        }
        self.open = false;
        true
    }
    pub fn released(&mut self, x: f32, y: f32) -> Option<SideCmd> {
        let pressed = self.press.take()?;
        (Self::item_at(x, y) == Some(pressed)).then(|| {
            self.open = false;
            SIDE_CMDS[pressed]
        })
    }
}

/// 右键菜单 `rclick/*.png`（480x672）：17 行，每行 x 32..464、高 32。
pub const RC_SIZE: [f32; 2] = [480.0, 672.0];
pub const RC_ROW_Y: [f32; 17] = [
    32.0, 64.0, 96.0, 128.0, 160.0, 192.0, 224.0, 256.0, // GAME
    320.0, 352.0, 384.0, 416.0, // SCREEN
    480.0, 512.0, 544.0, // HELP
    608.0, 640.0, // EXIT
];
pub const RC_ROW_X: [f32; 2] = [32.0, 464.0];
pub const RC_ROW_H: f32 = 32.0;
/// 勾选标记（`rclick/checkmark.png` 32x32）放在文字左侧；信息栏一行另有 ON/OFF 两处。
pub const RC_CHECK_X: f32 = 64.0;
pub const RC_CHECK_ON_X: f32 = 290.0;
pub const RC_CHECK_OFF_X: f32 = 364.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RcItem {
    Panel,
    Backlog,
    Auto,
    Skip,
    QuickSave,
    Save,
    Load,
    Config,
    Fullscreen,
    Windowed,
    HiRes,
    Smoothing,
    Help,
    AboutPatch,
    Website,
    Title,
    Exit,
}
pub const RC_ITEMS: [RcItem; 17] = [
    RcItem::Panel,
    RcItem::Backlog,
    RcItem::Auto,
    RcItem::Skip,
    RcItem::QuickSave,
    RcItem::Save,
    RcItem::Load,
    RcItem::Config,
    RcItem::Fullscreen,
    RcItem::Windowed,
    RcItem::HiRes,
    RcItem::Smoothing,
    RcItem::Help,
    RcItem::AboutPatch,
    RcItem::Website,
    RcItem::Title,
    RcItem::Exit,
];

#[derive(Debug, Clone)]
pub struct RClickMenu {
    pub origin: [f32; 2],
    pub hover: Option<usize>,
    press: Option<usize>,
}
impl RClickMenu {
    /// 菜单水平跟随指针、整体不出画面；高度几乎占满画面，所以纵向居中。
    pub fn open(cursor: Option<(f32, f32)>, lw: f32, lh: f32) -> Self {
        let cx = cursor.map_or(lw * 0.5, |(x, _)| x);
        let x = (cx - RC_SIZE[0] * 0.5).clamp(0.0, (lw - RC_SIZE[0]).max(0.0));
        let y = ((lh - RC_SIZE[1]) * 0.5).max(0.0);
        Self { origin: [x.round(), y.round()], hover: None, press: None }
    }
    pub fn rect(&self) -> [f32; 4] {
        [self.origin[0], self.origin[1], self.origin[0] + RC_SIZE[0], self.origin[1] + RC_SIZE[1]]
    }
    /// 第 i 行在菜单图里的矩形（相对菜单左上角）。
    pub fn row_local(i: usize) -> [f32; 4] {
        [RC_ROW_X[0], RC_ROW_Y[i], RC_ROW_X[1], RC_ROW_Y[i] + RC_ROW_H]
    }
    pub fn row_at(&self, x: f32, y: f32) -> Option<usize> {
        let (lx, ly) = (x - self.origin[0], y - self.origin[1]);
        (0..RC_ITEMS.len()).find(|&i| inside(Self::row_local(i), lx, ly))
    }
    pub fn pointer_moved(&mut self, x: f32, y: f32, enabled: &[bool; 17]) {
        self.hover = self.row_at(x, y).filter(|&i| enabled[i]);
    }
    /// 按下：菜单外按下返回 `Err(())`（关菜单）。
    pub fn pressed(&mut self, x: f32, y: f32, enabled: &[bool; 17]) -> Result<(), ()> {
        if !inside(self.rect(), x, y) {
            return Err(());
        }
        self.press = self.row_at(x, y).filter(|&i| enabled[i]);
        Ok(())
    }
    pub fn released(&mut self, x: f32, y: f32, enabled: &[bool; 17]) -> Option<RcItem> {
        let pressed = self.press.take()?;
        (self.row_at(x, y) == Some(pressed) && enabled[pressed]).then_some(RC_ITEMS[pressed])
    }
}

/// 整屏按钮组：按下、松开在同一按钮上才算点中（与其它子目录菜单一致）。
#[derive(Debug, Clone, Default)]
pub struct Buttons {
    pub rects: Vec<[f32; 4]>,
    pub hover: Option<usize>,
    press: Option<usize>,
}
impl Buttons {
    pub fn new(rects: Vec<[f32; 4]>) -> Self {
        Self { rects, hover: None, press: None }
    }
    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.rects.iter().position(|r| inside(*r, x, y))
    }
    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        self.hover = self.at(x, y);
    }
    /// 按下：返回是否落在某个按钮上。
    pub fn pressed(&mut self, x: f32, y: f32) -> bool {
        self.press = self.at(x, y);
        self.press.is_some()
    }
    pub fn released(&mut self, x: f32, y: f32) -> Option<usize> {
        let pressed = self.press.take()?;
        (self.at(x, y) == Some(pressed)).then_some(pressed)
    }
}

/// `ask\` 确认页的用途。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskKind {
    /// 进场景回想前的剧透提示（第一个按钮进入，另一个返回）。
    Recall,
    /// 选定路线后的确认（第一个按钮从头开始，另一个返回）。
    Route(usize),
    /// 有体验版内容可跳过的路线（第一个按钮从头开始，另一个跳过）。
    Continue(usize),
}
impl AskKind {
    pub fn name(self) -> &'static str {
        match self {
            AskKind::Recall => "askRecall",
            AskKind::Route(_) => "askRoute",
            AskKind::Continue(_) => "askContinue",
        }
    }
}
#[derive(Debug, Clone)]
pub struct Ask {
    pub kind: AskKind,
    pub buttons: Buttons,
    /// 底图：`ask\<名字>.png`，没有时用 `ask\<名字>Base.png`。
    pub base: String,
    pub over: String,
}

/// 路线选择叠层（`topmenu\SelectRoute.png` 叠在标题画面上，右侧面板从画面右边滑入）。
pub const ROUTE_PANEL_X: f32 = 360.0;
const ROUTE_STEPS: u8 = 12;
#[derive(Debug, Clone)]
pub struct RouteSelect {
    pub buttons: Buttons,
    t: u8,
}
impl RouteSelect {
    pub fn new(rects: Vec<[f32; 4]>) -> Self {
        Self { buttons: Buttons::new(rects), t: 0 }
    }
    pub fn tick(&mut self) {
        self.t = (self.t + 1).min(ROUTE_STEPS);
    }
    pub fn progress(&self) -> f32 {
        let p = self.t as f32 / ROUTE_STEPS as f32;
        1.0 - (1.0 - p) * (1.0 - p)
    }
    /// 面板仍在滑入时不接受点选。
    pub fn settled(&self) -> bool {
        self.t >= ROUTE_STEPS
    }
    /// 面板以外（左侧标题区域）点一下就收起。
    pub fn outside(x: f32) -> bool {
        x < ROUTE_PANEL_X
    }
}

/// 列表式回看（`backlog\\base.png` 整屏底图 + `backlog\\<名字>1.png` 悬停图）的按钮。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BacklogButton {
    Back,
    UpLine,
    UpPage,
    DownLine,
    DownPage,
}
impl BacklogButton {
    pub const ALL: [Self; 5] = [Self::Back, Self::UpLine, Self::UpPage, Self::DownLine, Self::DownPage];
    /// 素材名（原程序按 `backlog\\` + 名字 + `0.png`/`1.png` 取常态和悬停图）。
    pub fn name(self) -> &'static str {
        match self {
            Self::Back => "back",
            Self::UpLine => "upline",
            Self::UpPage => "uppage",
            Self::DownLine => "downline",
            Self::DownPage => "downpage",
        }
    }
}
/// 从底图推导出的列表式回看版面：文字区与各按钮位置（找不到的按钮不列出）。
#[derive(Debug, Clone, PartialEq)]
pub struct BacklogLayout {
    pub text: [f32; 4],
    pub buttons: Vec<(BacklogButton, [f32; 4])>,
}
impl BacklogLayout {
    pub fn button_at(&self, x: f32, y: f32) -> Option<usize> {
        self.buttons.iter().position(|(_, r)| inside(*r, x, y))
    }
}

/// 画面上的确认框之后要做的事。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    Title,
    Exit,
}
#[derive(Debug, Clone, Copy)]
pub struct Confirm {
    pub kind: crate::saveload::dlg::Kind,
    pub action: ConfirmAction,
    pub hover: u8,
    press: Option<bool>,
}
impl Confirm {
    pub fn new(action: ConfirmAction) -> Self {
        let kind = match action {
            ConfirmAction::Title => crate::saveload::dlg::Kind::Title,
            ConfirmAction::Exit => crate::saveload::dlg::Kind::Exit,
        };
        Self { kind, action, hover: 0, press: None }
    }
    fn code(x: f32, y: f32) -> u8 {
        match crate::saveload::dlg::hit(x, y) {
            Some(true) => 200,
            Some(false) => 201,
            None => 0,
        }
    }
    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        self.hover = Self::code(x, y);
    }
    pub fn pressed(&mut self, x: f32, y: f32) {
        self.press = crate::saveload::dlg::hit(x, y);
    }
    /// 松开：Some(true) 确定、Some(false) 取消。
    pub fn released(&mut self, x: f32, y: f32) -> Option<bool> {
        let pressed = self.press.take()?;
        (crate::saveload::dlg::hit(x, y) == Some(pressed)).then_some(pressed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_need_press_and_release_on_the_same_button() {
        let mut b = Buttons::new(vec![[128.0, 480.0, 512.0, 656.0], [768.0, 480.0, 1152.0, 656.0]]);
        assert!(b.pressed(200.0, 500.0));
        assert_eq!(b.released(900.0, 500.0), None);
        assert!(b.pressed(900.0, 500.0));
        assert_eq!(b.released(901.0, 501.0), Some(1));
        assert!(!b.pressed(10.0, 10.0));
        assert_eq!(b.released(10.0, 10.0), None);
    }

    #[test]
    fn side_menu_opens_from_edge_and_ignores_the_opening_tap() {
        let mut m = SideMenu::default();
        assert!(m.pressed(1270.0, 60.0, true));
        assert_eq!(m.released(1270.0, 60.0), None);
        for _ in 0..SIDE_STEPS {
            m.tick(true);
        }
        assert!(m.pressed(1200.0, 60.0, true));
        assert_eq!(m.released(1200.0, 60.0), Some(SideCmd::AutoSkip));
        for _ in 0..SIDE_STEPS {
            m.tick(true);
        }
        assert!(!m.visible());
    }

    #[test]
    fn side_menu_closes_when_disallowed_or_tapped_outside() {
        let mut m = SideMenu::default();
        m.pointer_moved(1270.0, 100.0, true);
        m.tick(true);
        assert!(m.visible());
        assert!(m.pressed(400.0, 300.0, true));
        for _ in 0..SIDE_STEPS {
            m.tick(true);
        }
        assert!(!m.visible());
        m.pointer_moved(1270.0, 100.0, true);
        m.tick(false);
        m.tick(false);
        assert!(!m.visible());
    }

    #[test]
    fn rclick_rows_map_to_items_and_skip_disabled_rows() {
        let mut m = RClickMenu::open(Some((640.0, 360.0)), 1280.0, 720.0);
        assert_eq!(m.origin, [400.0, 24.0]);
        let mut enabled = [true; 17];
        enabled[8] = false;
        let oy = m.origin[1];
        let row_y = |i: usize| oy + RC_ROW_Y[i] + 10.0;
        let x = m.origin[0] + 100.0;
        assert_eq!(m.row_at(x, row_y(16)), Some(16));
        assert!(m.pressed(x, row_y(8), &enabled).is_ok());
        assert_eq!(m.released(x, row_y(8), &enabled), None);
        assert!(m.pressed(x, row_y(15), &enabled).is_ok());
        assert_eq!(m.released(x, row_y(15), &enabled), Some(RcItem::Title));
        assert!(m.pressed(10.0, 10.0, &enabled).is_err());
        let edge = RClickMenu::open(Some((1270.0, 0.0)), 1280.0, 720.0);
        assert_eq!(edge.origin[0], 800.0);
    }

    #[test]
    fn confirm_buttons_follow_dialog_layout() {
        let mut c = Confirm::new(ConfirmAction::Exit);
        c.pressed(560.0, 380.0);
        assert_eq!(c.released(560.0, 380.0), Some(true));
        c.pressed(700.0, 380.0);
        assert_eq!(c.released(700.0, 380.0), Some(false));
        c.pressed(560.0, 380.0);
        assert_eq!(c.released(700.0, 380.0), None);
    }
}
