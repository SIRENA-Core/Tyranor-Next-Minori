#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "player")]
use crate::audio::cpal_backend::CpalAudio;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "player")]
use crate::audio::NullAudio;
use crate::audio::{parse_vol_pan, AudioBackend, AuxChannel};
use crate::backlog::{gauge_rect_for, BacklogView};
use crate::cgmode::{CgGallery, CgSeen, CgViewer};
use crate::font::GlyphAtlas;
use crate::host::EngineHost;
use crate::input::{ButtonState, InputEvent, InputKey, PointerButton};
use crate::layout::{
    classic_message_boxes, has_checkbox, has_font_arrows, Stage, UiFamily, TITLE_HIT_CLASSIC,
};
use crate::music::MusicMenu;
use crate::platform::api::{
    ContextMenuCommand, ContextMenuState, PlatformRequest, PlatformResponse, RequestId,
    ScreenMode, WindowGeometry,
};
#[cfg(feature = "player")]
use crate::render::gpu::Renderer;
use crate::render::frame::{
    EffectSpriteDraw, FrameDraw, MaskTransitionDraw, SpriteDraw, StageFade,
};
use crate::render::text::{
    layout_ex, layout_inner, speaker_display_for_panel, GlyphQuad, TextBox, MSG_BOX_BAR, MSG_BOX_FULL,
    MSG_BOX_FULL2, MSG_BOX_HD, MSG_BOX_HD_FULL, MSG_BOX_PANEL1, NAME_BOX_BAR, NAME_BOX_FULL,
    NAME_BOX_HD, NAME_BOX_HD_FULL, NAME_BOX_PANEL1,
};
use crate::render::Viewport;
use crate::resource::{ResourceState, ResourceStore};
use crate::saveload::SaveLoadMenu;
use crate::scene::Scene;
use crate::settings::Settings;
use crate::storage::StorageBackend;
use crate::vfs::Vfs;
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
#[cfg(feature = "player")]
use crate::video::NativeVideoBackend;
#[cfg(target_os = "android")]
#[cfg(feature = "player")]
use crate::android_video::AndroidVideoBackend as NativeVideoBackend;
use crate::video::{MovieStatus, MovieTarget, VideoBackend};
use eden_vm::{RunState, Scheduler, Step, Vm};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
#[cfg(feature = "player")]
use std::sync::OnceLock;
use std::time::Duration;
#[cfg(feature = "player")]
static SAVE_DIR: OnceLock<PathBuf> = OnceLock::new();
#[cfg(feature = "player")]
const USER_DATA_DIR: &str = "userdata";
#[cfg(feature = "player")]
fn resolve_save_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("MINORI_SAVE_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        let dir = exe_dir.join(USER_DATA_DIR);
        if std::fs::create_dir_all(&dir).is_ok() && probe_writable(&dir) {
            log::info!("用户数据目录（exe 同目录）: {}", dir.display());
            return dir;
        }
        log::warn!(
            "exe 同目录不可写 {}，用户数据回退文档目录", dir.display()
        );
    }
    let dir = dirs::document_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("eden")
        .join(USER_DATA_DIR);
    log::info!("用户数据目录（文档目录）: {}", dir.display());
    dir
}
#[cfg(feature = "player")]
fn probe_writable(dir: &Path) -> bool {
    let probe = dir.join(".eden-write-probe");
    match std::fs::File::create(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}
mod host_actions;
pub use host_actions::QuickStatus;
const TITLE_MENU: &[(&str, bool)] = &[
    ("NewGame", true),
    ("LoadGame", true),
    ("System", true),
    ("Memories", true),
    ("Mosaic", false),
    ("Exit", true),
];
const TITLE_HIT: [[f32; 4]; 6] = [
    [850.0, 100.0, 1024.0, 128.0],
    [850.0, 128.0, 1024.0, 157.0],
    [850.0, 157.0, 1024.0, 186.0],
    [850.0, 186.0, 1024.0, 214.0],
    [850.0, 214.0, 1024.0, 243.0],
    [850.0, 243.0, 1024.0, 271.0],
];
const TITLE_HIT_HD: [[f32; 4]; 6] = [
    [1040.0, 22.0, 1268.0, 72.0],
    [1040.0, 72.0, 1268.0, 122.0],
    [1040.0, 122.0, 1268.0, 170.0],
    [1040.0, 170.0, 1268.0, 218.0],
    [0.0, 0.0, 0.0, 0.0],
    [1040.0, 218.0, 1268.0, 270.0],
];
/// 1280x720 平铺 `topMenu.png`（先行篇）：NewGame、LoadGame、System、Exit 四行，没有 Memories。
const TITLE_HIT_HD_FLAT: [[f32; 4]; 6] = [
    TITLE_HIT_HD[0],
    TITLE_HIT_HD[1],
    TITLE_HIT_HD[2],
    [0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0],
    TITLE_HIT_HD[3],
];
/// 平铺高清标题的底图、高亮图与点击区；没有存档时用不含 LoadGame 的 Noload 图。
fn hd_flat_title(exists: impl Fn(&str) -> bool, has_saves: impl FnOnce() -> bool) -> Option<TitleAssets> {
    if !exists("topmenu.png") {
        return None;
    }
    let mut hits = TITLE_HIT_HD_FLAT;
    let (base, over) = if exists("topmenunoload.png") && !has_saves() {
        hits[1] = [0.0; 4];
        ("topmenunoload.png", "topmenunoloadover.png")
    } else {
        ("topmenu.png", "topmenuover.png")
    };
    Some(TitleAssets { base: Some(base.into()), over: exists(over).then(|| over.into()), hits })
}
#[cfg(test)]
#[test]
fn hd_flat_title_uses_noload_art_only_without_saves() {
    let all = |_: &str| true;
    let title = hd_flat_title(all, || true).unwrap();
    assert_eq!((title.base.as_deref(), title.over.as_deref()), (Some("topmenu.png"), Some("topmenuover.png")));
    assert_eq!(title_hit_test(&title.hits, 1200.0, 95.0), Some(1));
    assert_eq!(title_hit_test(&title.hits, 1200.0, 190.0), Some(5), "第四行是 Exit");
    let empty = hd_flat_title(all, || false).unwrap();
    assert_eq!(empty.base.as_deref(), Some("topmenunoload.png"));
    assert_eq!(title_hit_test(&empty.hits, 1200.0, 95.0), None);
    // 缺 Noload 图时仍用普通图，缺底图时交回宿主回退。
    let plain = hd_flat_title(|n| n == "topmenu.png", || false).unwrap();
    assert_eq!((plain.base.as_deref(), plain.over), (Some("topmenu.png"), None));
    assert!(hd_flat_title(|_| false, || true).is_none());
}
/// Vertical strip menu regions for subdirectory `topmenu/` titles (1280x720).
const TITLE_HIT_SUBDIR: [[f32; 4]; 6] = [
    [300.0, 238.0, 354.0, 720.0], // NewGame
    [406.0, 238.0, 479.0, 720.0], // LoadGame
    [532.0, 238.0, 649.0, 720.0], // System
    [701.0, 238.0, 855.0, 720.0], // Memories
    [0.0, 0.0, 0.0, 0.0],         // Mosaic (unused)
    [909.0, 238.0, 980.0, 720.0], // Exit
];
fn title_bg_index(has_progress: bool, has_op_seen: bool) -> u8 {
    if has_progress { 2 } else if has_op_seen { 1 } else { 0 }
}
const MEMORIES_MENU: &[(&str, bool)] = &[
    ("Snaps", true),
    ("Movie", true),
    ("Music", true),
    ("Scene", true),
    ("Return", true),
];
const MEMORIES_HIT: [[f32; 4]; 5] = [
    [640.0, 84.0, 1024.0, 162.0],
    [640.0, 162.0, 1024.0, 242.0],
    [640.0, 242.0, 1024.0, 322.0],
    [640.0, 322.0, 1024.0, 400.0],
    [804.0, 562.0, 988.0, 628.0],
];
const MEMORIES_HIT_HD: [[f32; 4]; 5] = [
    [175.0, 108.0, 410.0, 158.0], // Snaps
    [175.0, 298.0, 410.0, 348.0], // Movie
    [175.0, 234.0, 410.0, 286.0], // Music
    [175.0, 172.0, 410.0, 222.0], // Scene / Flashbacks
    [408.0, 356.0, 508.0, 418.0], // Return
];
/// Four-column + bottom EXIT regions for subdirectory `memories/baseUI.png` (1280x720).
const MEMORIES_HIT_SUBDIR: [[f32; 4]; 5] = [
    [36.0, 175.0, 304.0, 275.0],   // Snaps (STILL PICTURE)
    [970.0, 175.0, 1230.0, 275.0], // Movie (MOVIE PLAYER)
    [664.0, 175.0, 918.0, 275.0],  // Music (MUSIC PLAYER)
    [356.0, 175.0, 610.0, 275.0],  // Scene (SCENE RECALL)
    [550.0, 560.0, 730.0, 660.0],  // Return (EXIT)
];
struct TitleAssets {
    base: Option<String>,
    over: Option<String>,
    hits: [[f32; 4]; 6],
}
struct MemoriesAssets {
    base: Option<String>,
    ui_layer: Option<String>,
    over: Option<String>,
    subdir: bool,
}
#[derive(Debug, Clone, Copy)]
enum Action {
    Advance,
    Click { click_count: u8 },
    MouseRelease,
    RightClick,
    MiddleRelease,
    MouseMove { x: f32, y: f32 },
    MouseLeft,
    MouseWheel { dx: f32, dy: f32 },
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    HomeKey,
    EndKey,
    Cancel,
    ToggleMessagePanel,
    CtrlHeld(bool),
}
pub enum Phase {
    Title { selection: usize, hover: Option<usize> },
    Game,
    SaveLoad(Box<SaveLoadMenu>),
    Memories { hover: Option<usize> },
    CgGallery(Box<CgGallery>),
    MusicMenu(Box<MusicMenu>),
    FlashbackMenu(Box<crate::flashback::FlashbackMenu>),
    Config(Box<crate::config::ConfigState>, Box<Phase>),
}
struct ShakeSnapshot {
    draw: FrameDraw,
    mask: Option<MaskTransitionDraw>,
}
pub enum FontSource {
    Bytes { bytes: Vec<u8>, name: String },
    System { preferred: String },
}
impl FontSource {
    pub fn bytes(bytes: Vec<u8>, name: impl Into<String>) -> Self {
        Self::Bytes {
            bytes,
            name: name.into(),
        }
    }
    fn load(self) -> anyhow::Result<GlyphAtlas> {
        match self {
            Self::Bytes { bytes, name } => GlyphAtlas::from_bytes_named(bytes, name.clone()).or_else(|error| {
                log::warn!("字体 {name} 载入失败（{error}），改用系统字体");
                GlyphAtlas::from_system_named("")
            }),
            Self::System { preferred } => GlyphAtlas::from_system_named(&preferred),
        }
    }
}
pub struct EngineServices {
    pub resources: Rc<dyn ResourceStore>,
    pub native_vfs: Option<Rc<Vfs>>,
    pub audio: Rc<RefCell<dyn AudioBackend>>,
    pub storage: Rc<dyn StorageBackend>,
    pub video: Rc<RefCell<dyn VideoBackend>>,
    pub font: FontSource,
    pub settings: Rc<RefCell<Settings>>,
    pub cg_seen: Rc<RefCell<CgSeen>>,
    pub read_history: Rc<RefCell<crate::read_history::ReadHistory>>,
    pub progress: std::collections::BTreeMap<String, String>,
}
/// 当前页的纯文本显示覆盖。空缺项保留原生排版，选项按 VM 顺序对应。
#[derive(Default, PartialEq, Eq)]
pub struct DisplayText {
    pub body: Option<String>,
    pub speaker: Option<String>,
    pub choices: Vec<Option<String>>,
}

impl DisplayText {
    fn name(&self, msg: &crate::scene::MessageState, mode: i64) -> Option<String> {
        let Some(name) = &self.speaker else {
            return msg.speaker.as_deref().and_then(|s| speaker_display_for_panel(s, mode));
        };
        match mode {
            4 => None,
            _ if name.is_empty() => None,
            1 => Some(format!("【{name}】")),
            _ => Some(name.clone()),
        }
    }
}

pub struct Engine {
    display_text: DisplayText,
    #[cfg(feature = "player")]
    pub renderer: Renderer,
    #[cfg(not(feature = "player"))]
    viewport_size: (u32, u32),
    pub resources: Rc<dyn ResourceStore>,
    native_vfs: Option<Rc<Vfs>>,
    pub scene: Rc<RefCell<Scene>>,
    pub vm: Option<Vm<EngineHost>>,
    pub scheduler: Scheduler,
    pub atlas: GlyphAtlas,
    pub phase: Phase,
    pub quit: bool,
    fast_forward: bool,
    focused: bool,
    cursor: Option<(f32, f32)>,
    title_fade: u8,
    entry_script: String,
    logical_w: f32,
    logical_h: f32,
    eden_ui: bool,
    select_hover: Option<usize>,
    select_press: Option<usize>,
    runtime_error_reported: bool,
    frame_no: u64,
    #[cfg(feature = "player")]
    next_auto: std::time::Duration,
    pub shots: Vec<(std::time::Duration, PathBuf)>,
    pub auto_advance_every: Option<std::time::Duration>,
    pub exit_after: Option<std::time::Duration>,
    pub clicks_at: Vec<std::time::Duration>,
    pub rclicks_at: Vec<std::time::Duration>,
    pub hovers_at: Vec<(std::time::Duration, f32, f32)>,
    pub save_at: Option<(std::time::Duration, PathBuf)>,
    // Only active layers retain compressed clips. Decoded frames use the VFS byte LRU.
    stage_clips: std::collections::BTreeMap<String, Option<(eden_formats::sqz::Sqz, u64)>>,
    stand_anims: std::collections::BTreeMap<String, Option<crate::scene::CgAnim>>,
    shake_snapshot: Option<ShakeSnapshot>,
    progress: std::collections::BTreeMap<String, String>,
    /// 结局标记（见 `completion`），第一次需要时扫一遍脚本得出。
    ending_flags: std::cell::OnceCell<std::collections::BTreeSet<String>>,
    cg_seen: Rc<RefCell<CgSeen>>,
    read_history: Rc<RefCell<crate::read_history::ReadHistory>>,
    pub settings: Rc<RefCell<Settings>>,
    platform_requests: VecDeque<PlatformRequest>,
    next_request_id: RequestId,
    active_context_menu: Option<RequestId>,
    pending_save_comment: Option<(RequestId, usize)>,
    game_menu: crate::gamemenu::GameMenu,
    /// 子目录界面族的侧边菜单、右键菜单与画面确认框（有对应素材时代替 gameMenu 和平台菜单）。
    side_menu: crate::subdir_ui::SideMenu,
    rclick: Option<crate::subdir_ui::RClickMenu>,
    confirm: Option<crate::subdir_ui::Confirm>,
    route_select: Option<crate::subdir_ui::RouteSelect>,
    ask: Option<crate::subdir_ui::Ask>,
    executables: std::cell::OnceCell<Vec<Vec<u8>>>,
    voice_keys: Rc<Vec<String>>,
    /// 标题用：是否已有存档；None 表示要重新查。
    saves_exist: std::cell::Cell<Option<bool>>,
    derived_routes: RefCell<Option<Option<Rc<Vec<crate::ui_derive::Route>>>>>,
    derived_recall: RefCell<Option<Option<Rc<crate::ui_derive::RecallBoard>>>>,
    derived_backlog: RefCell<Option<Option<Rc<crate::subdir_ui::BacklogLayout>>>>,
    derived_config: RefCell<Option<Option<Rc<crate::config::SubdirRows>>>>,
    derived_flat_voices: RefCell<Option<Option<Rc<crate::config::FlatVoiceRows>>>>,
    /// 列表式回看上一帧画出的各条（区域、条目序号），供点按重放语音和翻页用。
    backlog_rows: RefCell<Vec<([f32; 4], usize)>>,
    backlog_hover: Option<usize>,
    adv_mode: u8,
    skip_stopped_unread: bool,
    auto_slots: crate::saveload::AutoSlots,
    #[cfg(not(target_arch = "wasm32"))]
    auto_writer: crate::saveload::auto_writer::Queue,
    auto_ticks: u32,
    notify: Option<(String, u32)>,
    audio: Rc<RefCell<dyn crate::audio::AudioBackend>>,
    storage: Rc<dyn StorageBackend>,
    movie: Rc<RefCell<dyn VideoBackend>>,
    layer_videos: crate::layer_video::LayerVideoManager,
    movie_subtitle: Option<eden_formats::ass::AssSubtitle>,
    /// `.movie2` 的独立音轨：`Some((名字, 已开始))`。等第一帧画面出来再开声音，保持音画同步。
    movie_track: Option<(String, bool)>,
    return_to_memories_on_end: bool,
    movie_key_armed: bool,
    left_pointer_held: bool,
    menu_press: Option<usize>,
    message_panel_hidden: bool,
    backlog: Option<BacklogView>,
    last_save_page: i32,
    screen_mode: ScreenMode,
    pending_screen_mode: Option<ScreenMode>,
    pending_exit: bool,
    start: web_time::Instant,
}
impl Engine {
    pub fn take_runtime_error(&mut self) -> Option<String> {
        if let Some(message) = self.runtime_error() {
            if !self.runtime_error_reported {
                self.runtime_error_reported = true;
                log::error!("{message}");
                return Some(message);
            }
        } else {
            self.runtime_error_reported = false;
        }
        self.movie.borrow_mut().take_error()
    }
    #[cfg(not(target_arch = "wasm32"))]
    #[cfg(feature = "player")]
    pub fn new(
        window: impl wgpu::WindowHandle + 'static,
        vfs_root: impl Into<PathBuf>,
        phys_w: u32,
        phys_h: u32,
    ) -> anyhow::Result<Self> {
        Self::new_with_override(window, vfs_root, None, phys_w, phys_h)
    }
    #[cfg(not(target_arch = "wasm32"))]
    #[cfg(feature = "player")]
    pub fn new_with_override(
        window: impl wgpu::WindowHandle + 'static,
        vfs_root: impl Into<PathBuf>,
        override_root: Option<PathBuf>,
        phys_w: u32,
        phys_h: u32,
    ) -> anyhow::Result<Self> {
        let renderer = pollster::block_on(Renderer::new(window, phys_w, phys_h))?;
        let vfs = Rc::new(Vfs::open_with_override(vfs_root, override_root)?);
        anyhow::ensure!(vfs.script(&vfs.profile().entry_script).is_some(), "无法读取入口脚本 {}，请检查游戏版本与资源完整性", vfs.profile().entry_script);
        let audio: Rc<RefCell<dyn AudioBackend>> = match CpalAudio::new(
            Rc::clone(&vfs),
        ) {
            Some(audio) => Rc::new(RefCell::new(audio)),
            None => {
                log::warn!("音频输出不可用，回退静音后端");
                Rc::new(RefCell::new(NullAudio::default()))
            }
        };
        let cg_seen = Rc::new(RefCell::new(crate::cgmode::load_cgseen()));
        let read_history = Rc::new(
            RefCell::new(
                crate::read_history::ReadHistory::default(),
            ),
        );
        let settings = Rc::new(RefCell::new(Settings::load_or_default()));
        let font = if let Some((bytes, name)) = vfs.override_font().or_else(|| vfs.game_font()) {
            FontSource::bytes(bytes, name)
        } else {
            FontSource::System {
                preferred: if vfs.is_chinese() { "Microsoft YaHei".into() } else { settings.borrow().fontname.clone() },
            }
        };
        let storage: Rc<dyn StorageBackend> = Rc::new(
            crate::storage::FileStorage::new(Self::save_dir()),
        );
        let progress = load_progress_from(storage.as_ref());
        let video: Rc<RefCell<dyn VideoBackend>> = Rc::new(
            RefCell::new(NativeVideoBackend::new()),
        );
        Self::assemble(
            renderer,
            EngineServices {
                resources: Rc::new(
                    crate::resource::NativeResourceStore::new(Rc::clone(&vfs)),
                ),
                native_vfs: Some(vfs),
                audio,
                storage,
                video,
                font,
                settings,
                cg_seen,
                read_history,
                progress,
            },
        )
    }
    /// 默认 player 构建接收窗口渲染器；关闭默认功能时仅注入服务。
    pub fn assemble(
        #[cfg(feature = "player")]
        renderer: Renderer,
        services: EngineServices,
    ) -> anyhow::Result<Self> {
        let EngineServices {
            resources,
            native_vfs,
            audio,
            storage,
            video,
            font,
            settings,
            cg_seen,
            read_history,
            mut progress,
        } = services;
        let (entry_script, logical_w, logical_h, eden_ui) = match native_vfs.as_ref() {
            Some(v) => (
                v.profile().entry_script.clone(),
                v.profile().canvas[0].max(320) as f32,
                v.profile().canvas[1].max(240) as f32,
                v.profile().eden_ui,
            ),
            None => ("a001.sc".into(), 1024.0, 640.0, true),
        };
        crate::stage_fx::set_canvas(logical_w as i32, logical_h as i32);
        let executables = std::cell::OnceCell::new();
        let voice_keys = if let Some(v) = native_vfs.as_ref() {
            let exes = v.game_executables();
            crate::settings::set_hse_channel(
                exes.iter().any(|e| e.windows(9).any(|w| w == b"volumeHSE")),
            );
            let voice_entries = v.entry_names("voice");
            let keys = crate::ui_derive::derive_voice_keys(&exes, &voice_entries);
            log::info!("角色配音键（{} 项）: {:?}", keys.len(), keys);
            let _ = executables.set(exes);
            Rc::new(keys)
        } else {
            crate::settings::set_hse_channel(false);
            Rc::new(Vec::new())
        };
        settings.borrow_mut().ensure_voice_keys(&voice_keys);
        // 舞台滤镜（.screen/.overlay/.HSVfilter）用派生图名表示，由这一层按需烘焙。
        let resources: Rc<dyn ResourceStore> =
            Rc::new(crate::image_fx::FxResourceStore::new(resources));
        let scene = Rc::new(RefCell::new(Scene::default()));
        let host = EngineHost::with_read_history(
            Rc::clone(&resources),
            Rc::clone(&scene),
            Rc::clone(&audio),
            Rc::clone(&cg_seen),
            Rc::clone(&settings),
            Rc::clone(&read_history),
            Rc::clone(&storage),
        )
        .with_voice_keys(Rc::clone(&voice_keys));
        progress.entry("EYE_SEQ_DEFAULT".into()).or_insert_with(|| "2".into());
        let mut vm = Vm::new(
            host,
            &entry_script,
            resources.script(&entry_script).map(|ir| (*ir).clone()).unwrap_or_default(),
        );
        vm.seed_globals(&progress);
        let atlas = font.load()?;
        let mut platform_requests = VecDeque::new();
        let start_mode = ScreenMode::from_setting(settings.borrow().window_mode);
        if let Some((x, y, width, height)) = settings.borrow().window_rect() {
            let maximized = settings.borrow().window_maximized();
            platform_requests
                .push_back(PlatformRequest::RestoreWindowState {
                    x,
                    y,
                    width,
                    height,
                    maximized,
                });
        }
        if start_mode != ScreenMode::Windowed {
            platform_requests
                .push_back(PlatformRequest::SetScreenMode {
                    mode: start_mode,
                });
        }
        Ok(Engine {
            #[cfg(feature = "player")]
            renderer,
            #[cfg(not(feature = "player"))]
            viewport_size: (logical_w as u32, logical_h as u32),
            resources,
            native_vfs,
            scene,
            vm: Some(vm),
            scheduler: Scheduler::new(Scheduler::DEFAULT_TPS),
            atlas,
            phase: Phase::Title {
                selection: 0,
                hover: None,
            },
            quit: false,
            fast_forward: false,
            focused: true,
            cursor: None,
            title_fade: 0,
            entry_script,
            logical_w,
            logical_h,
            eden_ui,
            select_hover: None,
            select_press: None,
            runtime_error_reported: false,
            display_text: DisplayText::default(),
            frame_no: 0,
            #[cfg(feature = "player")]
            next_auto: std::time::Duration::ZERO,
            shots: Vec::new(),
            auto_advance_every: None,
            exit_after: None,
            clicks_at: Vec::new(),
            rclicks_at: Vec::new(),
            hovers_at: Vec::new(),
            save_at: None,
            stage_clips: Default::default(),
            stand_anims: Default::default(),
            shake_snapshot: None,
            progress,
            ending_flags: std::cell::OnceCell::new(),
            cg_seen,
            read_history,
            settings,
            platform_requests,
            next_request_id: 1,
            active_context_menu: None,
            pending_save_comment: None,
            game_menu: Default::default(),
            side_menu: Default::default(),
            rclick: None,
            confirm: None,
            route_select: None,
            ask: None,
            executables,
            voice_keys,
            saves_exist: Default::default(),
            derived_routes: Default::default(),
            derived_recall: Default::default(),
            derived_backlog: Default::default(),
            derived_config: Default::default(),
            derived_flat_voices: Default::default(),
            backlog_rows: Default::default(),
            backlog_hover: None,
            adv_mode: 0,
            skip_stopped_unread: false,
            auto_slots: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            auto_writer: Default::default(),
            auto_ticks: 0,
            notify: None,
            audio,
            storage,
            movie: video,
            layer_videos: crate::layer_video::LayerVideoManager::new(),
            movie_subtitle: None,
            movie_track: None,
            return_to_memories_on_end: false,
            movie_key_armed: false,
            left_pointer_held: false,
            menu_press: None,
            message_panel_hidden: false,
            backlog: None,
            last_save_page: 1,
            screen_mode: start_mode,
            pending_screen_mode: None,
            pending_exit: false,
            start: web_time::Instant::now(),
        })
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        #[cfg(feature = "player")]
        self.renderer.resize(w, h);
        #[cfg(not(feature = "player"))]
        { self.viewport_size = (w, h); }
    }
    fn persist_progress(&self) {
        let bytes = match eden_formats::system_dat::encode(&self.progress) {
            Ok(bytes) => bytes,
            Err(error) => {
                log::warn!("system.dat 编码失败: {error:?}");
                return;
            }
        };
        if let Err(error) = self.storage.write("system.dat", &bytes) {
            log::warn!("进度持久化失败: {error}");
        }
    }
    fn persistent_key(path: &Path) -> anyhow::Result<String> {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                anyhow::anyhow!("存档路径没有有效文件名: {}", path.display())
            })?;
        Ok(format!("saves/{name}"))
    }
    fn read_persistent(&self, path: &Path) -> anyhow::Result<Vec<u8>> {
        if self.file_saves() {
            return Ok(std::fs::read(path)?);
        }
        self.storage
            .read(&Self::persistent_key(path)?)
            .map_err(anyhow::Error::msg)?
            .ok_or_else(|| anyhow::anyhow!("存档不存在: {}", path.display()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn write_persistent(&self, path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
        if self.file_saves() {
            if let Some(directory) = path.parent() {
                std::fs::create_dir_all(directory)?;
            }
            crate::storage::atomic_write(path, bytes)?;
            return Ok(());
        }
        self.storage
            .write(&Self::persistent_key(path)?, bytes)
            .map_err(anyhow::Error::msg)
    }
    pub fn logical_size(&self) -> (f32, f32) {
        (self.logical_w, self.logical_h)
    }
    pub fn is_backlog_open(&self) -> bool {
        self.backlog.is_some()
    }
    fn ui_family(&self) -> UiFamily {
        UiFamily::of(self.eden_ui, self.logical_w, self.logical_h)
    }
    fn is_hd_ui(&self) -> bool {
        self.ui_family() == UiFamily::Hd
    }
    /// 画布更大、存读档底图却仍是 800x600 套件（先行篇）时的缩放参数。
    fn classic_sheet_stage(&self) -> Option<Stage> {
        let base = self.resources.request_image("saveloadBase.png").ready()?;
        Stage::for_classic_sheet(base.logical_size(), self.logical_w, self.logical_h)
    }
    /// 当前界面不按画布坐标排版时的缩放参数：800x600 存读档套件，或小画布上宿主自绘的界面。
    fn fallback_stage(&self) -> Option<Stage> {
        if let Phase::SaveLoad(menu) = &self.phase {
            if !menu.subdir && menu.family == UiFamily::Classic {
                if let Some(stage) = self.classic_sheet_stage() {
                    return Some(stage);
                }
            }
        }
        let stage = Stage::for_canvas(self.logical_w, self.logical_h)?;
        let missing = |name: &str| menu_asset_missing(&*self.resources, name);
        let host_drawn = match &self.phase {
            Phase::Title { .. } => self.resolve_title_assets().base.is_none(),
            Phase::SaveLoad(menu) => missing(save_load_base(menu)),
            Phase::Memories { .. } => self.resolve_memories_assets().base.is_none(),
            Phase::CgGallery(g) => g.viewer.is_none() && !g.subdir && missing(&format!("cgmode{}.png", g.mode)),
            Phase::MusicMenu(m) => !m.subdir && missing(&m.base()),
            Phase::Config(..) => self.resolve_config_layout().is_none(),
            Phase::Game | Phase::FlashbackMenu(_) => false,
        };
        host_drawn.then_some(stage)
    }
    fn viewport(&self) -> Viewport {
        #[cfg(feature = "player")]
        let (width, height) = (self.renderer.config_width(), self.renderer.config_height());
        #[cfg(not(feature = "player"))]
        let (width, height) = self.viewport_size;
        Viewport::with_logical(
            width, height,
            self.logical_w,
            self.logical_h,
        )
    }
    fn has_progress(&self) -> bool {
        if self.eden_ui {
            global_flag(&self.progress, "eden_D001")
        } else {
            crate::completion::has_route_clear(&self.progress)
                || (crate::completion::has_any_flag(&self.progress)
                    && crate::completion::has_ending_flag(&self.progress, self.ending_flags()))
        }
    }
    fn ending_flags(&self) -> &std::collections::BTreeSet<String> {
        self.ending_flags.get_or_init(|| {
            let Some(vfs) = self.native_vfs.as_ref() else {
                return Default::default();
            };
            let started = std::time::Instant::now();
            let facts: Vec<_> = vfs
                .script_names()
                .iter()
                .filter_map(|name| vfs.script_uncached(name))
                .map(|ir| crate::completion::script_facts(&ir))
                .collect();
            let flags = crate::completion::ending_flags(&facts);
            log::info!(
                "通关判断：扫描 {} 个脚本，结局标记 {:?}，用时 {} ms",
                facts.len(),
                flags,
                started.elapsed().as_millis()
            );
            flags
        })
    }
    fn has_op_seen(&self) -> bool {
        if self.eden_ui {
            global_flag(&self.progress, "eden_B006")
        } else {
            global_flag(&self.progress, "OP_CLEAR") || self.has_progress()
        }
    }
    fn game_menu_offset(&self) -> (f32, f32) {
        // 游戏内菜单贴右下角；画布小于 1024x640 时偏移为负。
        (self.logical_w - 1024.0, self.logical_h - 640.0)
    }
    fn delete_save_slot(&mut self, abs: usize) {
        let sav = crate::saveload::slot_file(abs, "sav");
        let thumb = crate::saveload::slot_file(abs, "png");
        for path in [&sav, &thumb] {
            if self.file_saves() {
                let _ = std::fs::remove_file(path);
            } else if let Ok(key) = Self::persistent_key(path) {
                let _ = self.storage.remove(&key);
            }
        }
        self.saves_exist.set(None);
        self.resources.invalidate_image(&thumb.to_string_lossy());
        if let Some(name) = thumb.file_name().and_then(|n| n.to_str()) {
            self.resources.invalidate_image(&format!("~save/{name}"));
        }
        log::info!("已删除存档槽位 {abs}");
    }
    /// 无指针宿主按原始索引选择当前路线、确认按钮或脚本选项。
    /// 不跳过路线确认页，不执行选项显示文本。
    pub fn choose_item(&mut self, index: usize) -> bool {
        if let Some(ask) = &self.ask {
            if index >= ask.buttons.rects.len() { return false; }
            self.ask_chosen(ask.kind, index);
            return true;
        }
        if let Some(route) = &self.route_select {
            if !route.settled() || index >= route.buttons.rects.len() { return false; }
            self.route_chosen(index);
            return true;
        }
        if matches!(self.phase, Phase::Game)
            && self.vm.as_mut().is_some_and(|vm| vm.choose_select(index))
        {
            self.select_hover = None;
            self.select_press = None;
            return true;
        }
        false
    }
    pub fn mouse_move(&mut self, phys_x: f32, phys_y: f32) {
        let vp = self.viewport();
        let (x, y) = vp.to_logical(phys_x, phys_y);
        self.input(InputEvent::PointerMoved { x, y });
    }
    pub fn advance_time(&mut self, delta: Duration) {
        self.scheduler.advance(delta);
        let mut guard = 0u32;
        while guard < 16 && self.scheduler.consume_one() {
            guard += 1;
            self.tick();
        }
    }
    pub fn runtime_error(&self) -> Option<String> {
        self.scene.borrow().runtime_error.clone().or_else(|| self.native_vfs.as_ref().and_then(|vfs| vfs.localization_error())).map(|message| {
            self.vm.as_ref().map_or(message.clone(), |vm| format!("{message}\n{}:{}", vm.script_name(), vm.pc()))
        })
    }
    /// 舞台附加层每帧的副作用：`.effect Cutin` 到位时的音效，以及取景框计时写回脚本变量。
    fn sync_stage_fx(&mut self) {
        if let Some(vm) = &mut self.vm {
            let scene = self.scene.borrow();
            vm.sync_effect_cutin(scene.effect_cutin.as_ref().map(|c| (c.w, c.h)));
        }
        let sounds = std::mem::take(&mut self.scene.borrow_mut().pending_sounds);
        for name in sounds {
            if !matches!(
                self.resources.request_bytes(crate::resource::ResourceGroup::Se, &name),
                crate::resource::ResourceState::Ready(_) | crate::resource::ResourceState::Pending
            ) {
                log::debug!("effect(Cutin) 音效 {name} 不存在，跳过");
                continue;
            }
            let s = self.settings.borrow();
            let (volume, muted) = (s.volume_se, s.mute_se);
            drop(s);
            // 用最后一路 SE，避免打断脚本自己在前几路放的音效。
            self.audio.borrow_mut().play_se(
                &name, volume, 0, eden_formats::script::MAX_SE_CHANNELS - 1, false, None, None, muted,
            );
        }
        let finder = {
            let scene = self.scene.borrow();
            (scene.frame.as_deref() == Some(crate::stage_fx::FINDER_FRAME)
                && scene.finder.seconds() != scene.finder_written)
                .then(|| (scene.finder.seconds(), scene.finder.centis))
        };
        if let (Some((seconds, centis)), Some(vm)) = (finder, &mut self.vm) {
            vm.set_local("finderCounter", seconds.to_string());
            vm.set_system("frameParam", centis.to_string());
            self.scene.borrow_mut().finder_written = seconds;
        }
    }
    fn tick(&mut self) {
        if self.runtime_error().is_some() {
            self.audio.borrow_mut().stop_all();
            return;
        }
        self.resources.pump();
        self.audio.borrow_mut().tick();
        if self.resource_barrier_pending() {
            return;
        }
        let in_game = matches!(self.phase, Phase::Game) && self.backlog.is_none();
        if in_game {
            self.tick_movie();
        }
        self.tick_layer_movies();
        if let Some(route) = &mut self.route_select {
            route.tick();
        }
        if in_game {
            let allowed = self.game_menu_allowed();
            let prohibit = self.vm_prohibit_save();
            let cursor = self.cursor;
            let (dx, dy) = self.game_menu_offset();
            self.game_menu.tick_offset(allowed, cursor, prohibit, dx, dy);
            let side_allowed = self.side_menu_allowed();
            self.side_menu.tick(side_allowed);
            if self.game_menu.adv_stop {
                self.game_menu.adv_stop = false;
                self.adv_mode = 0;
                self.auto_ticks = 0;
            }
            let typing = self.scene.borrow().message.as_ref().is_some_and(|m| !m.done());
            if !typing {
                self.game_menu.corner_pause = false;
            }
            self.scene.borrow_mut().msg_type_paused = self.game_menu.corner_pause;
        }
        let background_ok = self.background_progress_allowed();
        if let (true, Some(vm)) = (in_game, &mut self.vm) {
            let control_disabled = vm.pragma_enabled("disable_control");
            let skip = (self.fast_forward || self.adv_mode == 2) && !control_disabled
                && !vm.pragma_enabled("skip_disable") && background_ok;
            let movie_active = self.scene.borrow().movie.is_some();
            self.scene.borrow_mut().skipping = skip;
            vm.host_mut().inline.advance(&mut self.scene.borrow_mut(), skip);
            if !movie_active && skip
                && matches!(
                    vm.state(), RunState::AwaitInput | RunState::AwaitAutoMessage { .. }
                )
            {
                let typing = {
                    let mut s = self.scene.borrow_mut();
                    match &mut s.message {
                        Some(m) if !m.done() => {
                            m.skip_text();
                            true
                        }
                        _ => false,
                    }
                };
                if !typing {
                    vm.advance_input();
                }
            }
            if skip {
                vm.skip_wait();
                self.scene.borrow_mut().finish_transition();
                self.scene.borrow_mut().finish_scroll();
                self.scene.borrow_mut().finish_shake();
            }
            if !movie_active && self.adv_mode == 1 && background_ok
                && matches!(vm.state(), RunState::AwaitInput)
            {
                let (msg_done, msg_paused) = self
                    .scene
                    .borrow()
                    .message
                    .as_ref()
                    .map_or((true, false), |m| (m.done(), m.paused()));
                if msg_done || msg_paused {
                    self.auto_ticks = self.auto_ticks.saturating_add(1);
                    let need = 10
                        * self.settings.borrow().message_speed_autoplay.clamp(0, 100);
                    if (msg_paused && i64::from(self.auto_ticks) >= need)
                        || (msg_done && auto_ready(self.auto_ticks, need,
                            !self.settings.borrow().mute_voice && self.audio.borrow().voice_playing())) {
                        self.auto_ticks = 0;
                        if msg_paused {
                            // 自动模式在 `\p` 断点处同样等一段时间后接着显示。
                            if let Some(m) = &mut self.scene.borrow_mut().message {
                                m.reveal_all();
                            }
                        } else {
                            stop_voice_on_advance(&self.settings, &self.audio);
                            vm.advance_input();
                        }
                    }
                } else {
                    self.auto_ticks = 0;
                }
            } else {
                self.auto_ticks = 0;
            }
            let _ = vm.tick();
            if matches!(vm.state(), RunState::WaitScroll)
                && self.scene.borrow().scroll.is_none()
            {
                vm.advance_scroll();
            }
            if matches!(vm.state(), RunState::WaitShake)
                && self.scene.borrow().shake.is_none()
            {
                vm.advance_shake();
            }
            let mut guard = 0u32;
            let mut autosave = false;
            let mut chained = false;
            let mut ended = false;
            while matches!(vm.state(), RunState::Running) {
                if self.scene.borrow().active_tr.is_some() || self.scene.borrow().rotation.as_ref().is_some_and(|r| r.waiting) {
                    break;
                }
                guard += 1;
                if guard > 10_000 {
                    log::warn!("单 tick 步数超限（疑似死循环脚本）");
                    break;
                }
                let step = vm.step();
                if matches!(step, Step::AwaitInput) {
                    autosave = vm.take_autosave(self.settings.borrow().auto_save_cycle);
                }
                if skip {
                    vm.host_mut().inline.advance(&mut self.scene.borrow_mut(), true);
                }
                if self.scene.borrow().runtime_error.is_some() || self.native_vfs.as_ref().is_some_and(|vfs| vfs.localization_error().is_some()) {
                    self.audio.borrow_mut().stop_all();
                    return;
                }
                match step {
                    Step::Continue | Step::Jumped | Step::Chain { .. } => chained = true,
                    Step::Ended => {
                        ended = true;
                        break;
                    }
                    _ => break,
                }
            }
            if self.adv_mode == 2
                && self
                    .scene
                    .borrow()
                    .message
                    .as_ref()
                    .is_some_and(|message| !message.is_read)
            {
                self.skip_stopped_unread = true;
                self.adv_mode = 0;
                self.auto_ticks = 0;
            }
            if autosave {
                let dir = Self::save_dir();
                let storage = (!self.file_saves()).then_some(&*self.storage);
                let stem = self.auto_slots.next(&dir, storage);
                let path = dir.join(format!("{stem}.sav"));
                if let Err(e) = self.save_impl(&path, self.save_label("オートセーブ", "自动存档"), true) {
                    log::warn!("自动存档失败: {e}");
                } else {
                    self.auto_slots.accepted();
                }
            }
            if chained || ended {
                self.snapshot_progress();
            }
            if ended {
                let efe = self
                    .vm
                    .as_ref()
                    .and_then(|v| {
                        v.locals()
                            .get("exitFromEvent")
                            .or_else(|| v.globals().get("exitFromEvent"))
                            .cloned()
                    })
                    .unwrap_or_default();
                if self.return_to_memories_on_end || (!efe.is_empty() && efe != "0") {
                    log::info!("脚本终止 → Memories（exitFromEvent={efe}）");
                    self.return_to_memories_on_end = false;
                    self.progress.remove("exitFromEvent");
                    self.persist_progress();
                    self.audio.borrow_mut().stop_all();
                    self.layer_videos.clear(&mut *self.audio.borrow_mut());
                    self.phase = Phase::Memories { hover: None };
                    *self.scene.borrow_mut() = Scene::default();
                    self.game_menu = Default::default();
                    self.restart_vm(&self.entry_script.clone());
                } else {
                    log::info!("脚本终止 → 回标题（exitFromEvent={efe}）");
                    self.to_title();
                }
            }
        }
        self.title_fade = self.title_fade.saturating_add(10);
        let mut save_comment_request = None;
        let mut delete_slot_request = None;
        let mut sl_finish: Option<(u8, i32, Option<usize>, Option<String>, bool)> = None;
        let mut sl_file: Option<String> = None;
        let mut sl_subdir = false;
        if let Phase::SaveLoad(menu) = &mut self.phase {
            menu.tick();
            save_comment_request = menu.take_save_comment_request();
            delete_slot_request = menu.take_delete_request();
            if menu.dead {
                sl_subdir = menu.subdir;
                sl_file = menu.pending_file.take();
                sl_finish = Some((
                    menu.mode,
                    if menu.subdir { menu.page as i32 + 1 } else { menu.page as i32 },
                    menu.pending,
                    menu.pending_comment.take(),
                    menu.from_game,
                ));
            }
        }
        if let Some(abs) = delete_slot_request {
            self.delete_save_slot(abs);
            if let Phase::SaveLoad(menu) = &mut self.phase {
                menu.refresh_summary();
            }
        }
        if let Some(abs) = save_comment_request {
            let path = crate::saveload::slot_file(abs, "sav");
            let initial = self
                .read_persistent(&path)
                .ok()
                .and_then(|b| eden_formats::read_save_file(&b).ok())
                .map(|f| f.header.comment)
                .unwrap_or_default();
            let request_id = self.next_platform_request_id();
            self.pending_save_comment = Some((request_id, abs));
            self.platform_requests
                .push_back(PlatformRequest::EditSaveComment {
                    request_id,
                    initial,
                    max_chars: 36,
                });
        }
        if let Some((mode, page, pending, pending_comment, from_game)) = sl_finish {
            self.last_save_page = page;
            if from_game {
                self.phase = Phase::Game;
            } else {
                self.to_title();
            }
            if let Some(stem) = sl_file {
                let path = Self::save_dir().join(format!("{stem}.sav"));
                if let Err(err) = self.load(&path) {
                    log::error!("读档失败 {}: {err:?}", path.display());
                    self.to_title();
                }
            }
            if let Some(abs) = pending {
                let path = crate::saveload::slot_file(abs, "sav");
                if mode == 0 {
                    // 子目录界面不弹注释输入框，存档注释取当前这句正文的开头。
                    let comment = pending_comment.unwrap_or_else(|| {
                        if !sl_subdir {
                            return String::new();
                        }
                        self.scene.borrow().message.as_ref().map_or_else(String::new, |m| {
                            crate::render::text::plain_text(&m.body).chars().take(40).collect()
                        })
                    });
                    if let Err(err) = self.save_to(&path, &comment) {
                        log::error!("存档失败 {}: {err:?}", path.display());
                    }
                } else if let Err(err) = self.load(&path) {
                    log::error!("读档失败 {}: {err:?}", path.display());
                    self.to_title();
                }
            }
        }
        let mut cfg_dead = false;
        if let Phase::Config(cfg, _) = &mut self.phase {
            cfg.tick();
            cfg_dead = cfg.dead;
        }
        if cfg_dead {
            let restore_game_audio = match &self.phase {
                Phase::Config(_, prev) => matches!(prev.as_ref(), Phase::Game),
                _ => false,
            };
            let prev = match std::mem::replace(&mut self.phase, Phase::Game) {
                Phase::Config(_, prev) => *prev,
                other => other,
            };
            self.phase = prev;
            if restore_game_audio {
                self.restore_audio_after_config();
            }
        }
        if let Some((_, t)) = &mut self.notify {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.notify = None;
            }
        }
        self.tick_cg_anim();
        self.scene.borrow_mut().effect_tick = self.settings.borrow().screen_effect != 0;
        if in_game && (self.settings.borrow().mute_voice || !self.audio.borrow().voice_playing()) {
            if let Some(m) = &mut self.scene.borrow_mut().message { m.release_voice(); }
        }
        self.scene.borrow_mut().tick();
        self.sync_stage_fx();
        let mut gallery_dead = false;
        if let Phase::CgGallery(g) = &mut self.phase {
            if let Some(v) = &mut g.viewer {
                if v.tick() {
                    g.viewer = None;
                }
            } else {
                g.tick();
                gallery_dead = g.dead;
            }
        }
        if gallery_dead {
            self.to_memories();
        }
        let mut music_dead = false;
        if let Phase::MusicMenu(m) = &mut self.phase {
            m.tick();
            if m.subdir && m.cells.is_none() {
                if let Some(img) = self.resources.request_image("memories/music/tracknumber.png").ready() {
                    m.cells = Some(count_marked_cells(&img, crate::music::subdir::MAX_CELLS, crate::music::subdir::cell_rect));
                }
            }
            music_dead = m.dead;
            if !music_dead && m.playing {
                if let Some(t) = self.audio.borrow().bgm_elapsed_secs() {
                    m.elapsed = t.max(0.0) as u32;
                }
                if !self.audio.borrow().bgm_playing() {
                    let next = m.advance();
                    let mut audio = self.audio.borrow_mut();
                    match next {
                        Some(name) => {
                            audio.play_bgm(&name, 100, 0, false, None, None, false)
                        }
                        None => {
                            audio.stop_bgm(None);
                            m.playing = false;
                        }
                    }
                } else {
                    self.audio.borrow().spectrum(&mut m.spectrum);
                }
            }
        }
        if music_dead {
            self.to_memories();
        }
        let mut flashback_dead = false;
        if let Phase::FlashbackMenu(fb) = &mut self.phase {
            fb.tick();
            flashback_dead = fb.dead;
        }
        if flashback_dead {
            self.to_memories();
        }
    }
    fn resource_barrier_pending(&self) -> bool {
        let mut names = Vec::<String>::new();
        match &self.phase {
            Phase::Title { hover, .. } => {
                let assets = self.resolve_title_assets();
                if let Some(base) = assets.base {
                    names.push(base);
                }
                if hover.is_some() {
                    if let Some(over) = assets.over {
                        names.push(over);
                    }
                }
            }
            Phase::Game => {
                let scene = self.scene.borrow();
                names.extend(scene.bg.iter().map(|bg| bg.name.clone()));
                names.extend(scene.prev_bg.iter().map(|bg| bg.name.clone()));
                names.extend(scene.visible_stands().into_iter().map(|s| s.resource));
                names.extend(scene.fg_layers.iter().cloned());
                names.extend(scene.fg_prefix.iter().cloned());
                names.extend(scene.frame.iter().cloned());
                names.extend(scene.cutin.shown.iter().cloned());
                if let Some(mask) = scene
                    .active_tr
                    .as_ref()
                    .and_then(|transition| transition.spec.mask.as_ref())
                {
                    names.push(mask.clone());
                }
                if !self.message_panel_hidden {
                    if let Some(transition) = &scene.panel_tr {
                        for mode in [transition.from, transition.to] {
                            let name = panel_asset_for(self.ui_family(), mode);
                            if !name.is_empty() {
                                names.push(name.into());
                            }
                        }
                    } else {
                        let name = panel_asset_for(self.ui_family(), scene.panel_mode);
                        if !name.is_empty() {
                            names.push(name.into());
                        }
                    }
                }
            }
            _ => {}
        }
        names
            .into_iter()
            .any(|name| {
                matches!(
                    self.resources.request_image(& name), crate
                    ::resource::ResourceState::Pending
                )
            })
    }
    fn tick_movie(&mut self) {
        let pending = {
            let scene = self.scene.borrow();
            match &scene.movie {
                Some(crate::scene::MovieState::Pending(request)) => Some(request.clone()),
                _ => None,
            }
        };
        if let Some(request) = pending {
            let source = self
                .native_vfs
                .as_ref()
                .map(|vfs| vfs.movie_source(&request.file))
                .unwrap_or_else(|| crate::vfs::MovieSource::Unavailable(
                    request.file.clone(),
                ));
            let target = MovieTarget {
                x: request.x,
                y: request.y,
                width: request.width,
                height: request.height,
            };
            self.movie_subtitle = self
                .native_vfs
                .as_ref()
                .and_then(|vfs| vfs.movie_subtitle(&request.file))
                .map(|bytes| {
                    let sub = eden_formats::ass::AssSubtitle::parse_bytes(&bytes);
                    log::info!("加载外挂影片字幕：{}（{} 条）", request.file, sub.cues.len());
                    sub
                });
            self.movie.borrow_mut().play(source, target, &mut *self.audio.borrow_mut());
            if let Some((_, true)) = self.movie_track.take() {
                self.audio.borrow_mut().stop_movie_track();
            }
            self.movie_track = request.audio.clone().map(|name| (name, false));
            self.scene.borrow_mut().movie = Some(
                crate::scene::MovieState::Playing(request),
            );
        }
        if self.scene.borrow().movie.is_none() {
            return;
        }
        let volume = {
            let settings = self.settings.borrow();
            if settings.mute_bgm { 0 } else { settings.volume_bgm }
        };
        if let Some((name, started)) = self.movie_track.as_mut() {
            if !*started && self.movie.borrow().current_frame().is_some() {
                *started = true;
                if volume > 0 {
                    log::info!("影片音轨开始：{name}");
                    self.audio.borrow_mut().play_movie_track(name, volume);
                }
            }
        }
        let status = self.movie.borrow_mut().poll(&mut *self.audio.borrow_mut(), volume);
        if matches!(status, MovieStatus::Failed) && !crate::host::strict_mode_from_env() {
            let detail = self.movie.borrow_mut().take_error().unwrap_or_else(|| "未知错误".into());
            log::warn!("影片播放失败（优雅降级，跳过继续）：{detail}");
            self.finish_movie_wait();
        } else if matches!(status, MovieStatus::Finished | MovieStatus::Failed) {
            self.finish_movie_wait();
        }
    }
    fn stop_movie_playback(&mut self) {
        if let Some((_, true)) = self.movie_track.take() {
            self.audio.borrow_mut().stop_movie_track();
        }
        self.movie.borrow_mut().cleanup(&mut *self.audio.borrow_mut());
        self.scene.borrow_mut().movie = None;
        self.movie_subtitle = None;
    }
    fn tick_layer_movies(&mut self) {
        let show_scene = match &self.phase {
            Phase::Game => true,
            Phase::SaveLoad(menu) => menu.from_game,
            Phase::Config(_, prev) => matches!(**prev, Phase::Game),
            _ => false,
        };
        let mut desired = Vec::<String>::new();
        if show_scene {
            let scene = self.scene.borrow();
            if scene.movie.is_none() {
                if let Some(prev) = &scene.prev_stage {
                    for stand in &prev.stands {
                        if stand.visible && stand.alpha > 0 {
                            if let Some(file) = &stand.movie {
                                desired.push(file.clone());
                            }
                        }
                    }
                }
                for stand in scene.visible_stands() {
                    if stand.visible && stand.alpha > 0 {
                        if let Some(file) = stand.movie {
                            desired.push(file);
                        }
                    }
                }
            }
        }
        let mut audio = self.audio.borrow_mut();
        self.layer_videos
            .sync(&desired, self.native_vfs.as_deref(), &mut *audio);
        self.layer_videos.poll(&mut *audio);
    }
    fn finish_movie_wait(&mut self) {
        self.stop_movie_playback();
        if let Some(vm) = &mut self.vm {
            if matches!(vm.state(), RunState::AwaitInput) {
                vm.advance_input();
            }
        }
    }
    fn tick_cg_anim(&mut self) {
        use crate::scene::{
            normalize_speaker_name, CgAnim, MOUTH_STEP_TICKS,
        };
        let Some(vfs) = &self.native_vfs else { return };
        let mut scene = self.scene.borrow_mut();
        if self.settings.borrow().animation == 0 {
            scene.cg_anim = None;
            self.stage_clips.clear();
            self.stand_anims.clear();
            return;
        }
        let stands = scene.visible_stands();
        let layers = scene.fg_layers.iter().chain(scene.fg_prefix.iter())
            .chain(scene.bg.iter().map(|b| &b.name))
            .chain(stands.iter().filter(|s| s.visible && s.movie.is_none()).map(|s| &s.resource));
        self.stage_clips.retain(|name, _| {
            layers.clone().any(|key| key == name) || scene.clip_in_transition(name)
        });
        for clip in self.stage_clips.values_mut().flatten() {
            clip.1 = clip.1.wrapping_add(1);
        }
        for key in layers {
            if !self.stage_clips.contains_key(key) {
                let clip = vfs.sqz(crate::image_fx::base_name(key));
                self.stage_clips.insert(key.clone(), clip.map(|clip| (clip, 0)));
            }
        }
        if scene.active_tr.is_some() {
            return;
        }
        let seq = self.vm.as_ref()
            .and_then(|vm| vm.globals().get("EYE_SEQ_DEFAULT"))
            .and_then(|value| value.parse().ok()).unwrap_or(2);
        let load = |name: &str| {
            let base = crate::image_fx::base_name(name);
            CgAnim::from_ani(base, vfs.ani(base)?.as_ref(), seq)
        };
        if scene.cg_anim.is_none() {
            scene.cg_anim = scene.bg.as_ref().and_then(|bg| load(&bg.name));
        }
        self.stand_anims.retain(|key, _| stands.iter().any(|s| s.resource == *key)
            || scene.fg_layers.contains(key));
        for key in &scene.fg_layers {
            self.stand_anims.entry(key.clone()).or_insert_with_key(|name| load(name));
        }
        for stand in stands {
            if stand.visible && stand.movie.is_none() && !stand.resource.is_empty() {
                self.stand_anims.entry(stand.resource).or_insert_with_key(|key| load(key));
            }
        }
        let msg = scene.message.as_ref();
        let mut speaker = msg
            .and_then(|m| m.speaker.as_deref())
            .map(normalize_speaker_name)
            .filter(|s| !s.is_empty());
        let voice = msg.and_then(|m| m.voice.as_deref());
        let exact = speaker.as_deref().is_some_and(|spk| {
            scene.cg_anim.iter().chain(self.stand_anims.values().flatten())
                .any(|anim| anim.chars.iter().any(|c| c.matches_speaker(spk)))
        });
        if let Some(voice) = voice.filter(|_| !exact) {
            let mut candidates = self.stand_anims.values().flatten()
                .filter(|anim| anim.matches_voice(voice));
            if let Some(anim) = candidates.next() {
                if candidates.next().is_none() {
                    speaker = Some(anim.chars[0].name.clone());
                }
            } else if speaker.is_some() {
                // 汉化版单人 CG（如 `ev*.png`，文件名不含角色英文名）且整屏仅有一名带口型帧的角色时，兜底匹配该角色；
                // 带 `st_` 前缀的立绘若语音前缀不匹配则不误张嘴，避免场外角色说话牵动画面中沉默人物。
                let mut mouth_actors = scene
                    .cg_anim
                    .iter()
                    .chain(self.stand_anims.values().flatten())
                    .flat_map(|anim| {
                        let is_st = anim
                            .png
                            .rsplit(['/', '\\'])
                            .next()
                            .is_some_and(|s| s.starts_with("st_"));
                        anim.chars
                            .iter()
                            .filter(|c| c.has_mouth())
                            .map(move |c| (is_st, c.name.as_str()))
                    });
                if let (Some((false, actor)), None) = (mouth_actors.next(), mouth_actors.next()) {
                    speaker = Some(actor.to_owned());
                }
            }
        }
        let audio = self.audio.borrow();
        let playing = voice.is_some() && audio.voice_playing();
        let lip_sample = audio.voice_lip_sample();
        let fallback_level = (audio.voice_level() * 32768.0).round().clamp(0.0, 32768.0) as u32;
        for anim in scene.cg_anim.iter_mut().chain(self.stand_anims.values_mut().flatten()) {
            let (lip_seq, lip_level) = lip_sample
                .unwrap_or_else(|| (anim.tick / MOUTH_STEP_TICKS + 1, fallback_level));
            anim.tick(speaker.as_deref(), (playing, lip_seq, lip_level));
        }
    }
    fn to_title(&mut self) {
        self.stop_movie_playback();
        self.layer_videos.clear(&mut *self.audio.borrow_mut());
        self.menu_press = None;
        self.audio.borrow_mut().stop_all();
        self.backlog = None;
        self.message_panel_hidden = false;
        self.active_context_menu = None;
        self.pending_save_comment = None;
        self.side_menu.hide_now();
        self.rclick = None;
        self.confirm = None;
        self.route_select = None;
        self.ask = None;
        self.phase = Phase::Title {
            selection: 0,
            hover: None,
        };
        *self.scene.borrow_mut() = Scene::default();
        self.restart_vm(&self.entry_script.clone());
    }
    fn memories_activate(&mut self, item: usize) {
        self.menu_press = None;
        match MEMORIES_MENU[item].0 {
            "Snaps" => {
                self.audio.borrow_mut().stop_all();
                if self.eden_ui {
                    self.phase = Phase::CgGallery(Box::new(CgGallery::open(&self.cg_seen)));
                } else {
                    let entries = self
                        .native_vfs
                        .as_ref()
                        .map(|v| {
                            crate::cgmode::discover_dynamic_cgs(
                                &v.entry_names("sys"),
                                &v.entry_names("bg"),
                            )
                        })
                        .unwrap_or_default();
                    log::info!("CG 鉴赏：发现 {} 张 CG", entries.len());
                    let unlock_all = self.has_progress();
                    let hd = self.is_hd_ui();
                    let mut gallery = CgGallery::open_dynamic(entries, unlock_all, hd);
                    if ["memories/cg/base.png", "memories/cg/thumbBase.png"]
                        .iter()
                        .all(|name| !menu_asset_missing(&*self.resources, name))
                    {
                        gallery.use_subdir();
                    } else {
                        gallery.host_layout = !hd
                            && menu_asset_missing(&*self.resources, &format!("cgmode{}.png", gallery.mode));
                    }
                    self.phase = Phase::CgGallery(Box::new(gallery));
                }
            }
            "Music" => {
                self.audio.borrow_mut().stop_all();
                if self.eden_ui {
                    self.phase = Phase::MusicMenu(Box::new(MusicMenu::open()));
                } else {
                    let mut tracks: Vec<String> = self
                        .native_vfs
                        .as_ref()
                        .map(|v| {
                            v.entry_names("bgm")
                                .into_iter()
                                .filter(|n| {
                                    let low = n.to_ascii_lowercase();
                                    (low.ends_with(".ogg") || low.ends_with(".wav"))
                                        && !low.contains("_radio")
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    tracks.sort();
                    tracks.dedup();
                    let hd = self.is_hd_ui();
                    let mut menu = MusicMenu::open_dynamic(tracks, hd);
                    menu.subdir = ["memories/music/base.png", "memories/music/tracknumber.png"]
                        .iter()
                        .all(|name| !menu_asset_missing(&*self.resources, name));
                    self.phase = Phase::MusicMenu(Box::new(menu));
                }
            }
            "Scene" if self.has_recall_board() => {
                // 通关前每次都先给剧透提示（原程序看 ALL_CLEAR）。
                if global_flag(&self.progress, "ALL_CLEAR") || !self.open_ask(crate::subdir_ui::AskKind::Recall) {
                    self.open_recall_board();
                }
            }
            "Scene" => {
                let entries = self.discover_flashbacks();
                if entries.is_empty() {
                    log::info!("Memories Scene：当前游戏未发现场景回想脚本");
                    return;
                }
                self.audio.borrow_mut().stop_all();
                let hd = self.is_hd_ui();
                self.phase = Phase::FlashbackMenu(Box::new(
                    crate::flashback::FlashbackMenu::open(entries, hd),
                ));
            }
            "Movie" => {
                self.phase = Phase::Game;
                *self.scene.borrow_mut() = Scene::default();
                self.return_to_memories_on_end = true;
                self.vm = None;
                self.restart_vm("memOp.sc");
                // 没有 memOp.sc 的作品（如 ef 系列）用游戏自带的 movie.sc 播片头，不再假定有 op.avi。
                if self.vm.is_none() && self.resources.script("movie.sc").is_some() {
                    self.restart_vm("movie.sc");
                }
                if self.vm.is_none() {
                    let (w, h) = (self.logical_w as i32, self.logical_h as i32);
                    let synthetic = eden_formats::ScriptIr::parse(&format!(
                        ".movie 0 op.avi {w} {h} t\n.end\n"
                    ));
                    let host = EngineHost::with_read_history(
                        Rc::clone(&self.resources),
                        Rc::clone(&self.scene),
                        Rc::clone(&self.audio),
                        Rc::clone(&self.cg_seen),
                        Rc::clone(&self.settings),
                        Rc::clone(&self.read_history),
                        Rc::clone(&self.storage),
                    );
                    let mut vm = Vm::new(host, "memOp.sc", synthetic);
                    vm.seed_globals(&self.progress);
                    self.vm = Some(vm);
                }
            }
            "Return" => self.to_title(),
            other => {
                log::info!(
                    "Memories {other}：未定义条目"
                )
            }
        }
    }
    fn discover_flashbacks(&self) -> Vec<crate::flashback::FlashbackEntry> {
        let Some(vfs) = self.native_vfs.as_ref() else {
            return Vec::new();
        };
        let scripts = vfs.script_names();
        let sys_entries = vfs.entry_names("sys");
        crate::flashback::discover_flashbacks(&scripts, &sys_entries)
    }
    fn has_flashbacks(&self) -> bool {
        self.has_recall_board() || !self.discover_flashbacks().is_empty()
    }
    fn to_memories(&mut self) {
        self.stop_movie_playback();
        self.menu_press = None;
        self.audio.borrow_mut().stop_all();
        self.phase = Phase::Memories { hover: None };
    }
    fn restart_vm(&mut self, script: &str) {
        let key = script.to_ascii_lowercase();
        let Some(ir) = self.resources.script(&key) else {
            log::error!("脚本缺失: {key}");
            return;
        };
        let host = EngineHost::with_read_history(
            Rc::clone(&self.resources),
            Rc::clone(&self.scene),
            Rc::clone(&self.audio),
            Rc::clone(&self.cg_seen),
            Rc::clone(&self.settings),
            Rc::clone(&self.read_history),
            Rc::clone(&self.storage),
        );
        let mut vm = Vm::new(host, key, (*ir).clone());
        vm.seed_globals(&self.progress);
        self.vm = Some(vm);
    }
    pub fn start_new_game(&mut self) {
        let entry = self.entry_script.clone();
        self.start_new_game_at(&entry);
    }
    fn start_new_game_at(&mut self, script: &str) {
        self.route_select = None;
        self.ask = None;
        self.phase = Phase::Game;
        self.backlog = None;
        self.message_panel_hidden = false;
        self.active_context_menu = None;
        self.pending_save_comment = None;
        self.select_hover = None;
        self.select_press = None;
        *self.scene.borrow_mut() = Scene::default();
        self.game_menu = Default::default();
        self.adv_mode = 0;
        self.auto_ticks = 0;
        self.restart_vm(script);
    }
    /// 游戏目录里的 exe（只读一次）。
    fn executables(&self) -> &[Vec<u8>] {
        self.executables.get_or_init(|| self.native_vfs.as_ref().map(|v| v.game_executables()).unwrap_or_default())
    }
    /// 两张图都已就绪时返回；还在加载（WASM）时返回 Err，不缓存推导结果。
    fn image_pair(&self, over: &str, base: &str) -> Result<Option<(Rc<crate::vfs::Image>, Rc<crate::vfs::Image>)>, ()> {
        let get = |name: &str| match self.resources.request_image(name) {
            ResourceState::Ready(img) => Ok(Some(img)),
            ResourceState::Pending => Err(()),
            _ => Ok(None),
        };
        Ok(get(over)?.zip(get(base)?))
    }
    fn fallback_ui(&self) -> Option<&'static crate::profile::WorkFallback> {
        self.native_vfs.as_ref().and_then(|v| v.profile().fallback_ui)
    }
    /// 路线选择数据（按原程序的路线顺序），从 `topmenu\SelectRoute*` 与 exe 推导，结果缓存。
    fn routes(&self) -> Option<Rc<Vec<crate::ui_derive::Route>>> {
        if let Some(cached) = self.derived_routes.borrow().as_ref() {
            return cached.clone();
        }
        let derived = self.derive_routes().ok()?;
        *self.derived_routes.borrow_mut() = Some(derived.clone());
        derived
    }
    fn derive_routes(&self) -> Result<Option<Rc<Vec<crate::ui_derive::Route>>>, ()> {
        use crate::ui_derive::*;
        let Some(vfs) = self.native_vfs.as_ref() else { return Ok(None) };
        let Some((over, base)) = self.image_pair("topmenu/SelectRouteOver.png", "topmenu/SelectRoute.png")? else { return Ok(None) };
        let scripts = vfs.script_names();
        let is_recall = crate::flashback::is_flashback_script;
        let exes = self.executables();
        // 脚本：先看 exe 里的路线脚本表，没有再按命名规律（数量以画面上推出的竖条数为准）。
        let named = exes.iter().find_map(|exe| route_tables(&script_tables(exe, &scripts), is_recall));
        let (starts, skips, bars) = match named {
            Some((starts, skips)) => {
                let Some(bars) = route_bars(&over, &base, starts.len()) else { return Ok(None) };
                (starts, skips, bars)
            }
            None => {
                let Some(found) = (2..=12).find_map(|n| {
                    let (starts, skips) = routes_by_name(&scripts, n)?;
                    Some((starts, skips, route_bars(&over, &base, n)?))
                }) else {
                    return Ok(None);
                };
                found
            }
        };
        // 竖条与路线的对应：exe 的矩形表，没有再用作品兜底顺序，最后才按画面从左到右。
        let n = bars.len();
        let order = exes
            .iter()
            .find_map(|exe| find_rect_table(exe, &bars, n))
            .or_else(|| {
                let screen = self.fallback_ui()?.route_screen_order;
                starts.iter().map(|s| screen.iter().position(|f| f.eq_ignore_ascii_case(s))).collect::<Option<Vec<_>>>()
            })
            .filter(|o| o.len() == n && o.iter().all(|&i| i < n))
            .unwrap_or_else(|| (0..n).collect());
        let routes = starts
            .into_iter()
            .zip(skips)
            .enumerate()
            .map(|(k, (script, skip_script))| Route { hit: bars[order[k]], script, skip_script })
            .collect();
        Ok(Some(Rc::new(routes)))
    }
    /// 回想版面（各块与脚本、EXIT），从 `memories\recall\recall*` 与 exe 推导，结果缓存。
    fn recall_board(&self) -> Option<Rc<crate::ui_derive::RecallBoard>> {
        if let Some(cached) = self.derived_recall.borrow().as_ref() {
            return cached.clone();
        }
        let derived = self.derive_recall().ok()?;
        *self.derived_recall.borrow_mut() = Some(derived.clone());
        derived
    }
    fn derive_recall(&self) -> Result<Option<Rc<crate::ui_derive::RecallBoard>>, ()> {
        use crate::ui_derive::*;
        let Some(vfs) = self.native_vfs.as_ref() else { return Ok(None) };
        let Some((over, base)) = self.image_pair("memories/recall/recallOver.png", "memories/recall/recall.png")? else { return Ok(None) };
        let scripts = vfs.script_names();
        let exes = self.executables();
        let find = |name: &str| scripts.iter().find(|s| s.eq_ignore_ascii_case(name)).cloned();
        // 脚本顺序：exe 的回想脚本表；没有时用作品兜底顺序。两者都没有时各块对应哪个脚本无从得知，
        // 不用版面，退回通用回想列表。
        let from_exe = exes.iter().find_map(|exe| recall_table(&script_tables(exe, &scripts), &scripts, crate::flashback::is_flashback_script));
        let Some(list) = from_exe
            .clone()
            .or_else(|| self.fallback_ui()?.recall_column_order.iter().map(|s| find(s)).collect())
            .filter(|l: &Vec<String>| !l.is_empty())
        else {
            return Ok(None);
        };
        let Some(regions) = regions_with_count(&over, &base, list.len() + 1) else { return Ok(None) };
        let order = if from_exe.is_some() { exes.iter().find_map(|exe| find_rect_table(exe, &regions, list.len())) } else { None };
        Ok(assign_recall(regions, &list, order).map(Rc::new))
    }
    /// 子目录设置页里与坐标表版式不同的部分（音量行、MUTE、角色语音），从底图推导，结果缓存。
    fn subdir_config_rows(&self) -> Option<Rc<crate::config::SubdirRows>> {
        if let Some(cached) = self.derived_config.borrow().as_ref() {
            return cached.clone();
        }
        let derived = self.derive_config_rows().ok()?;
        *self.derived_config.borrow_mut() = Some(derived.clone());
        derived
    }
    fn derive_config_rows(&self) -> Result<Option<Rc<crate::config::SubdirRows>>, ()> {
        use crate::config::{SLIDERS_SUBDIR, VOICE_CHECKS_SUBDIR};
        use crate::ui_derive::{color_dots, locate_template_in, slider_tracks};
        let ready = |name: &str| match self.resources.request_image(name) {
            ResourceState::Ready(img) => Ok(Some(img)),
            ResourceState::Pending => Err(()),
            _ => Ok(None),
        };
        let Some(base) = ready("config/configBase.png")? else { return Ok(None) };
        let half = base.logical_w / 2.0;
        // 右栏音量：推出的条数不少于坐标表、且位置或条数与表不同才取代（前奏诗三行与表一致，不替换）。
        let mut right: Vec<[f32; 4]> = slider_tracks(&base).into_iter().filter(|t| t[0] >= half).collect();
        right.sort_by(|a, b| a[1].total_cmp(&b[1]));
        let table: Vec<(f32, f32)> = SLIDERS_SUBDIR.iter().filter(|s| (17..=19).contains(&s.0)).map(|s| (s.2, s.3)).collect();
        let same = right.len() == table.len()
            && right.iter().zip(&table).all(|(r, &(x, y))| (r[0] - x).abs() <= 8.0 && (r[1] - y).abs() <= 8.0);
        let volume = if right.len() >= table.len() && !same { right } else { Vec::new() };
        let focus = ready("config/muteFocus.png")?;
        let mutes = volume
            .iter()
            .map(|t| focus.as_ref().and_then(|f| locate_template_in(f, &base, [t[0] - 100.0, t[1] - 8.0, t[0], t[3] + 8.0])))
            .collect();
        // 角色语音：底图上与第一项圆点同色的圆点，比坐标表多时取代。
        let (cx, cy) = VOICE_CHECKS_SUBDIR[0];
        let sx = base.w as f32 / base.logical_w.max(1.0);
        let sy = base.h as f32 / base.logical_h.max(1.0);
        let i = (((cy * sy) as u32 * base.w + (cx * sx) as u32) * 4) as usize;
        let color = [base.rgba[i], base.rgba[i + 1], base.rgba[i + 2]];
        let min_x = VOICE_CHECKS_SUBDIR.iter().map(|v| v.0).fold(f32::MAX, f32::min);
        let min_y = VOICE_CHECKS_SUBDIR.iter().map(|v| v.1).fold(f32::MAX, f32::min);
        let max_y = VOICE_CHECKS_SUBDIR.iter().map(|v| v.1).fold(0.0, f32::max);
        let dots = color_dots(&base, color, [min_x - 24.0, min_y - 20.0, base.logical_w, max_y + 20.0]);
        let voices = if dots.len() > VOICE_CHECKS_SUBDIR.len() { dots } else { Vec::new() };
        if volume.is_empty() && voices.is_empty() {
            return Ok(None);
        }
        let hse = crate::settings::hse_channel();
        Ok(Some(Rc::new(crate::config::SubdirRows { volume, mutes, voices, hse })))
    }
    fn flat_voice_rows(
        &self,
        layout: crate::config::ConfigLayout,
    ) -> Option<Rc<crate::config::FlatVoiceRows>> {
        if layout == crate::config::ConfigLayout::Subdir {
            return None;
        }
        if let Some(cached) = self.derived_flat_voices.borrow().as_ref() {
            return cached.clone();
        }
        let base = match self.resources.request_image("configBase.png") {
            ResourceState::Ready(img) => img,
            ResourceState::Pending => return None,
            _ => {
                *self.derived_flat_voices.borrow_mut() = Some(None);
                return None;
            }
        };
        let derived = crate::ui_derive::derive_flat_voice_rows(&base, layout).map(Rc::new);
        if let Some(rows) = &derived {
            log::info!("扁平设置页角色配音推导：{} 项", rows.checks.len());
        }
        *self.derived_flat_voices.borrow_mut() = Some(derived.clone());
        derived
    }
    /// 列表式回看版面：有 `backlog\\base.png` 时从底图推导文字区与按钮，结果缓存。
    fn backlog_layout(&self) -> Option<Rc<crate::subdir_ui::BacklogLayout>> {
        if let Some(cached) = self.derived_backlog.borrow().as_ref() {
            return cached.clone();
        }
        let derived = self.derive_backlog_layout().ok()?;
        *self.derived_backlog.borrow_mut() = Some(derived.clone());
        derived
    }
    fn derive_backlog_layout(&self) -> Result<Option<Rc<crate::subdir_ui::BacklogLayout>>, ()> {
        use crate::subdir_ui::{BacklogButton, BacklogLayout};
        let base = match self.resources.request_image("backlog/base.png") {
            ResourceState::Ready(img) => img,
            ResourceState::Pending => return Err(()),
            _ => return Ok(None),
        };
        let Some(text) = crate::ui_derive::center_panel(&base, 16.0) else { return Ok(None) };
        let mut buttons = Vec::new();
        for button in BacklogButton::ALL {
            match self.resources.request_image(&format!("backlog/{}1.png", button.name())) {
                ResourceState::Ready(img) => {
                    if let Some(r) = crate::ui_derive::locate_template(&img, &base, Some(text)) {
                        buttons.push((button, r));
                    }
                }
                ResourceState::Pending => return Err(()),
                _ => {}
            }
        }
        Ok(Some(Rc::new(BacklogLayout { text, buttons })))
    }
    /// 列表式回看的输入；处理了返回 true，其余（滚轮、Home/End、取消等）交给通用回看。
    fn handle_list_backlog(&mut self, input: Action, layout: &crate::subdir_ui::BacklogLayout) -> bool {
        use crate::subdir_ui::BacklogButton;
        let page = self.backlog_rows.borrow().len().max(1);
        let act = |engine: &mut Self, button: BacklogButton| {
            let Some(view) = &mut engine.backlog else { return };
            match button {
                BacklogButton::Back => engine.exit_backlog(),
                BacklogButton::UpLine => view.older(1),
                BacklogButton::UpPage => view.older(page),
                BacklogButton::DownLine => {
                    view.newer(1);
                }
                BacklogButton::DownPage => {
                    if !view.newer(page) {
                        view.newest();
                    }
                }
            }
        };
        match input {
            Action::MouseMove { x, y } => {
                self.cursor = Some((x, y));
                self.backlog_hover = layout.button_at(x, y);
                true
            }
            Action::Click { .. } => {
                let Some((x, y)) = self.cursor else { return true };
                if let Some(i) = layout.button_at(x, y) {
                    act(self, layout.buttons[i].0);
                } else {
                    let hit = self.backlog_rows.borrow().iter().find(|(r, _)| in_rect(x, y, *r)).map(|(_, i)| *i);
                    let voice = hit.and_then(|i| self.backlog.as_ref()?.entry(i).map(|e| e.voice.clone()));
                    if let Some(voice) = voice {
                        self.play_voice_line(&voice);
                    }
                }
                true
            }
            Action::MouseRelease => true,
            Action::Up => {
                act(self, BacklogButton::UpLine);
                true
            }
            Action::PageUp => {
                act(self, BacklogButton::UpPage);
                true
            }
            Action::PageDown => {
                act(self, BacklogButton::DownPage);
                true
            }
            _ => false,
        }
    }
    /// 标题 START：推得出路线选择数据时先选路线，否则直接开始。
    fn title_new_game(&mut self) {
        match self.routes() {
            Some(routes) if !routes.is_empty() => {
                let rects = routes.iter().map(|r| r.hit).collect();
                self.route_select = Some(crate::subdir_ui::RouteSelect::new(rects));
            }
            _ => self.start_new_game(),
        }
    }
    /// 打开 `ask\` 确认页，按钮从 `*Over.png` 推导；缺素材或推不出时返回 false，由调用方按默认选项继续。
    fn open_ask(&mut self, kind: crate::subdir_ui::AskKind) -> bool {
        use crate::subdir_ui::{Ask, Buttons};
        let name = kind.name();
        let Some(base) = [format!("ask/{name}.png"), format!("ask/{name}Base.png")]
            .into_iter()
            .find(|n| !menu_asset_missing(&*self.resources, n))
        else {
            return false;
        };
        let over = format!("ask/{name}Over.png");
        let Ok(Some((over_img, base_img))) = self.image_pair(&over, &base) else { return false };
        let blur = match self.resources.request_image(&format!("ask/{name}Blur.png")) {
            ResourceState::Ready(img) => Some(img),
            _ => None,
        };
        let Some(rects) = crate::ui_derive::ask_buttons(&over_img, &base_img, blur.as_deref()) else { return false };
        if rects.len() < 2 {
            return false;
        }
        self.ask = Some(Ask { kind, buttons: Buttons::new(rects), base, over });
        true
    }
    fn route_chosen(&mut self, route: usize) {
        if !self.open_ask(crate::subdir_ui::AskKind::Route(route)) {
            self.route_begin(route);
        }
    }
    /// 路线确认页选了“从头开始”：有体验版内容可跳过的路线再问一次。
    fn route_begin(&mut self, route: usize) {
        let Some(entry) = self.routes().and_then(|r| r.get(route).cloned()) else { return };
        if entry.skip_script.is_some() && self.open_ask(crate::subdir_ui::AskKind::Continue(route)) {
            return;
        }
        self.start_new_game_at(&entry.script);
    }
    /// 确认页按钮按阅读顺序：第一个是“继续”一侧（进入回想、从头开始），其余是“返回／另一选项”。
    fn ask_chosen(&mut self, kind: crate::subdir_ui::AskKind, button: usize) {
        use crate::subdir_ui::AskKind;
        self.ask = None;
        match kind {
            AskKind::Recall => {
                if button == 0 {
                    self.open_recall_board();
                }
            }
            AskKind::Route(route) => {
                if button == 0 {
                    self.route_begin(route);
                }
            }
            AskKind::Continue(route) => {
                let Some(entry) = self.routes().and_then(|r| r.get(route).cloned()) else { return };
                let script = if button == 0 { entry.script } else { entry.skip_script.unwrap_or(entry.script) };
                self.start_new_game_at(&script);
            }
        }
    }
    /// 作品自带回想版面：推得出各块与脚本时可用。
    fn has_recall_board(&self) -> bool {
        !menu_asset_missing(&*self.resources, "memories/recall/recall.png") && self.recall_board().is_some()
    }
    fn open_recall_board(&mut self) {
        let Some(board) = self.recall_board() else { return };
        self.audio.borrow_mut().stop_all();
        let hd = self.is_hd_ui();
        self.phase = Phase::FlashbackMenu(Box::new(crate::flashback::FlashbackMenu::open_board(board.slots.clone(), board.exit, hd)));
    }
    fn start_recall(&mut self, script: &str) {
        self.audio.borrow_mut().stop_all();
        self.phase = Phase::Game;
        *self.scene.borrow_mut() = Scene::default();
        self.return_to_memories_on_end = true;
        self.restart_vm(script);
        self.layer_videos.clear(&mut *self.audio.borrow_mut());
        if self.vm.is_none() {
            self.to_memories();
        }
    }
    fn memories_unlocked(&self) -> bool {
        !self.eden_ui || self.has_progress()
    }
    fn resolve_title_assets(&self) -> TitleAssets {
        let idx = title_bg_index(self.has_progress(), self.has_op_seen());
        let candidates = if self.has_progress() {
            [idx, 3, 2, 1, 0]
        } else {
            [idx, 1, 2, 3, 0]
        };
        for n in candidates {
            let flat = format!("topmenu{n}.png");
            if !menu_asset_missing(&*self.resources, &flat) {
                let over_name = format!("topmenu{n}over.png");
                let over = (!menu_asset_missing(&*self.resources, &over_name)).then_some(over_name);
                return TitleAssets {
                    base: Some(flat),
                    over,
                    hits: self.default_title_hits(),
                };
            }
        }
        if self.ui_family() == UiFamily::Classic {
            if let Some(assets) = self.classic_title_assets() {
                return assets;
            }
        }
        let base_candidates: &[&str] = if self.memories_unlocked() {
            &[
                "topmenu/TopMenuA.png",
                "topmenu/topMenuMemories.png",
                "topmenu/topMenu.png",
            ]
        } else {
            &["topmenu/topMenu.png", "topmenu/TopMenuA.png"]
        };
        if let Some(base) = base_candidates
            .iter()
            .find(|name| !menu_asset_missing(&*self.resources, name))
        {
            let over = ["topmenu/TopMenuA0.png", "topmenu/topMenuOver.png"]
                .iter()
                .find(|name| !menu_asset_missing(&*self.resources, name))
                .map(|s| (*s).to_string());
            return TitleAssets {
                base: Some((*base).to_string()),
                over,
                hits: TITLE_HIT_SUBDIR,
            };
        }
        if self.ui_family() == UiFamily::Hd {
            let exists = |name: &str| !menu_asset_missing(&*self.resources, name);
            if let Some(assets) = hd_flat_title(exists, || self.title_has_saves()) {
                return assets;
            }
        }
        TitleAssets {
            base: None,
            over: None,
            hits: self.default_title_hits(),
        }
    }
    /// 有没有任何可读的存档；标题每帧都会问，结果缓存到下次写档或删档。
    fn title_has_saves(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        return true;
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(known) = self.saves_exist.get() {
                return known;
            }
            if !self.file_saves() {
                let found = self.storage.has_saves();
                self.saves_exist.set(Some(found));
                return found;
            }
            let found = std::fs::read_dir(Self::save_dir()).is_ok_and(|entries| {
                entries.flatten().any(|entry| {
                    let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    name.starts_with("eden") && name.ends_with(".sav")
                })
            });
            self.saves_exist.set(Some(found));
            found
        }
    }
    fn default_title_hits(&self) -> [[f32; 4]; 6] {
        match self.ui_family() {
            UiFamily::Classic => TITLE_HIT_CLASSIC,
            _ if self.is_hd_ui() => TITLE_HIT_HD,
            _ => TITLE_HIT,
        }
    }
    /// 800x600 标题底图。有 `title1..5.png` 阶段图的作品（其 `topmenu.png` 是体验版遗留图）
    /// 通关后用带 Memories 的 `title5.png`，之前用 `title1.png`；
    /// 其余作品的 `topmenu2.png` 与 `topmenu.png` 同一美术、多一项 Memories。
    fn classic_title_assets(&self) -> Option<TitleAssets> {
        let exists = |name: &str| !menu_asset_missing(&*self.resources, name);
        let (base, over, memories) = if self.has_progress() && exists("title5.png") {
            ("title5.png", "title5Over.png", true)
        } else if exists("title1.png") {
            ("title1.png", "title1Over.png", false)
        } else if self.memories_unlocked() && exists("topmenu2.png") {
            ("topmenu2.png", "topmenu2Over.png", true)
        } else if exists("topmenu.png") {
            ("topmenu.png", "topmenuOver.png", false)
        } else {
            return None;
        };
        let mut hits = TITLE_HIT_CLASSIC;
        if !memories {
            hits[3] = [0.0; 4];
        }
        Some(TitleAssets {
            base: Some(base.into()),
            over: exists(over).then(|| over.into()),
            hits,
        })
    }
    fn resolve_memories_assets(&self) -> MemoriesAssets {
        if !menu_asset_missing(&*self.resources, "memories.png") {
            return MemoriesAssets {
                base: Some("memories.png".into()),
                ui_layer: None,
                over: self.eden_ui.then(|| "memoriesOver.png".into()),
                subdir: false,
            };
        }
        if !menu_asset_missing(&*self.resources, "memories/base.png")
            && !menu_asset_missing(&*self.resources, "memories/baseUI.png")
        {
            let over = (!menu_asset_missing(&*self.resources, "memories/baseUIOver.png"))
                .then(|| "memories/baseUIOver.png".into());
            return MemoriesAssets {
                base: Some("memories/base.png".into()),
                ui_layer: Some("memories/baseUI.png".into()),
                over,
                subdir: true,
            };
        }
        MemoriesAssets {
            base: None,
            ui_layer: None,
            over: None,
            subdir: false,
        }
    }
    /// 设置页底图上有没有字体切换区。只检查 800x600 底图；底图未就绪时按有处理。
    fn config_has_font_picker(&self, layout: crate::config::ConfigLayout) -> bool {
        if layout != crate::config::ConfigLayout::Classic {
            return true;
        }
        match self.resources.request_image("configBase.png") {
            ResourceState::Ready(base) => has_font_arrows(&base.rgba, base.w, base.h),
            _ => true,
        }
    }
    fn resolve_config_layout(&self) -> Option<crate::config::ConfigLayout> {
        if !menu_asset_missing(&*self.resources, "configBase.png") {
            Some(match self.ui_family() {
                UiFamily::Hd => crate::config::ConfigLayout::Hd,
                UiFamily::Classic => crate::config::ConfigLayout::Classic,
                UiFamily::Standard => crate::config::ConfigLayout::Standard,
            })
        } else if !menu_asset_missing(&*self.resources, "config/configBase.png") {
            Some(crate::config::ConfigLayout::Subdir)
        } else {
            None
        }
    }
    fn title_item_enabled(&self, item: usize) -> bool {
        match TITLE_MENU[item].0 {
            "Memories" => self.memories_unlocked(),
            "Mosaic" => false,
            _ => true,
        }
    }
    fn snapshot_progress(&mut self) {
        if let Some(vm) = &self.vm {
            self.progress = vm.globals().clone();
        }
        self.persist_progress();
    }
    /// 切后台只刷新已提交的已读位，不把正在播放的台词提前记为已读。
    pub fn flush_progress(&mut self) {
        self.read_history.borrow_mut().flush(&*self.storage);
        self.snapshot_progress();
        #[cfg(not(target_arch = "wasm32"))]
        if !self.auto_writer.flush(Duration::from_millis(250)) {
            log::warn!("自动存档仍在写入，后台回调不再等待");
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn finish_saves(&mut self) {
        self.auto_writer.finish();
        self.read_history.borrow_mut().flush(&*self.storage);
    }
    fn title_activate(&mut self, item: usize) {
        self.menu_press = None;
        match TITLE_MENU[item].0 {
            "NewGame" => self.title_new_game(),
            "LoadGame" => self.open_save_load(1),
            "System" => self.open_config(),
            "Memories" => {
                self.phase = Phase::Memories { hover: None };
            }
            "Exit" => self.ask_confirm(crate::subdir_ui::ConfirmAction::Exit),
            other => {
                log::info!(
                    "标题菜单 {other}：Mosaic 属外传项（本篇无资产恒不可达）"
                )
            }
        }
    }
    fn open_config(&mut self) {
        self.rclick = None;
        self.side_menu.hide_now();
        let cfg = crate::config::ConfigState::new(
            &self.settings.borrow(),
            self.atlas.face_name(),
        );
        let prev = std::mem::replace(&mut self.phase, Phase::Game);
        self.phase = Phase::Config(Box::new(cfg), Box::new(prev));
    }
    fn restore_audio_after_config(&mut self) {
        let Some(vm) = &self.vm else { return };
        let snapshot = vm.system_snapshot();
        self.restore_saved_loop_audio(&snapshot);
    }
    fn restore_saved_loop_audio(
        &mut self,
        snapshot: &std::collections::BTreeMap<String, String>,
    ) {
        let s = self.settings.borrow().clone();
        let mut audio = self.audio.borrow_mut();
        Self::restore_loop_audio_backend(&mut *audio, snapshot, &s);
    }
    fn restore_loop_audio_backend(
        audio: &mut dyn crate::audio::AudioBackend,
        snapshot: &std::collections::BTreeMap<String, String>,
        s: &Settings,
    ) {
        if let Some(name) = snapshot
            .get("bgm_Filename")
            .filter(|name| !name.is_empty() && name.as_str() != "*")
        {
            let script_volume = snapshot
                .get("bgm_Volume")
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(100);
            let (resolved, _, pan) = parse_vol_pan(name, 100);
            audio
                .play_bgm(
                    &resolved,
                    script_volume * s.volume_bgm / 100,
                    pan,
                    true,
                    None,
                    None,
                    s.mute_bgm,
                );
        } else {
            audio.stop_bgm(None);
        }
        if let Some(name) = snapshot.get("bgm2_Filename")
            .filter(|name| !name.is_empty() && name.as_str() != "*")
        {
            let volume = snapshot.get("bgm2_Volume")
                .and_then(|value| value.parse::<i64>().ok()).unwrap_or(100);
            let (resolved, _, pan) = parse_vol_pan(name, 100);
            audio.play_bgm2(&resolved, volume * s.volume_bgm / 100, pan, None, None, s.mute_bgm);
        } else {
            audio.stop_bgm2(None);
        }
        for channel in 0..crate::audio::MAX_SE_CHANNELS {
            let key = format!("se{}_Filename", channel + 1);
            if let Some(name) = snapshot
                .get(&key)
                .filter(|name| !name.is_empty() && name.as_str() != "*")
            {
                let (base, muted) = s.se_mix(name);
                let (resolved, volume, pan) = parse_vol_pan(name, base);
                audio
                    .play_se(
                        &resolved,
                        volume,
                        pan,
                        channel,
                        true,
                        Some(1),
                        Some(1),
                        muted,
                    );
            } else {
                audio.stop_se(channel, None);
            }
        }
    }
    fn game_advance_click(&mut self) {
        if self.vm.as_ref().is_some_and(|vm| vm.pragma_enabled("disable_control")) {
            return;
        }
        if self.scene.borrow().movie.is_some() {
            return;
        }
        let (transitioning, scrolling, shaking, shake_click_skippable, panel_fading) = {
            let scene = self.scene.borrow();
            (
                scene.active_tr.is_some(),
                scene.scroll.is_some(),
                scene.shake.is_some(),
                scene.shake_click_skippable(),
                scene.panel_tr.is_some(),
            )
        };
        if transitioning {
            self.scene.borrow_mut().finish_transition();
            return;
        }
        if scrolling {
            let mut scene = self.scene.borrow_mut();
            scene.finish_scroll();
            drop(scene);
            if let Some(vm) = &mut self.vm {
                if matches!(vm.state(), RunState::WaitScroll) {
                    vm.advance_scroll();
                }
            }
            return;
        }
        if shaking {
            if shake_click_skippable {
                self.scene.borrow_mut().finish_shake();
                if let Some(vm) = &mut self.vm {
                    if matches!(vm.state(), RunState::WaitShake) {
                        vm.advance_shake();
                    }
                }
            }
            return;
        }
        if panel_fading {
            self.scene.borrow_mut().finish_panel_transition();
            if let Some(vm) = &mut self.vm {
                if matches!(vm.state(), RunState::WaitFrames(_)) {
                    vm.pump(u32::MAX);
                }
            }
            return;
        }
        let mut scene = self.scene.borrow_mut();
        if let Some(msg) = &mut scene.message {
            if !msg.done() {
                msg.reveal_all();
                return;
            }
        }
        drop(scene);
        self.stop_voice_for_advance();
        if let Some(vm) = &mut self.vm {
            vm.advance_input();
        }
    }
    fn gamemenu_click(&mut self, btn: usize) {
        {
            let s = self.settings.borrow();
            if !s.mute_se {
                let v = s.volume_se;
                drop(s);
                self.audio.borrow_mut().play_aux("click.wav", v, AuxChannel::Ui);
            }
        }
        match btn {
            0 => {
                self.adv_mode = if self.settings.borrow().play_mode == 0 {
                    2
                } else {
                    1
                };
                self.auto_ticks = 0;
            }
            1 => {
                let pc = self.vm.as_ref().map_or(u32::MAX, |v| v.pc());
                if self.game_menu.last_qsave_pc != Some(pc) {
                    self.game_menu.last_qsave_pc = Some(pc);
                    self.adv_mode = 0;
                    let n = self.settings.borrow().quick_save_file_number.clamp(1, 100);
                    let path = Self::save_dir().join(format!("edenPM{n:04}.sav"));
                    match self.quick_save(&path) {
                        Ok(()) => {
                            self.settings.borrow_mut().quick_save_file_number = if n
                                >= 100
                            {
                                1
                            } else {
                                n + 1
                            };
                            self.notify = Some(("nmQuickSave.png".into(), 50));
                        }
                        Err(e) => log::error!("快存失败: {e:?}"),
                    }
                }
            }
            2 => {
                self.adv_mode = 0;
                {
                    let mut a = self.audio.borrow_mut();
                    a.stop_bgm(None);
                    a.stop_bgm2(None);
                    for channel in 0..crate::audio::MAX_SE_CHANNELS { a.stop_se(channel, None); }
                    a.stop_voice();
                }
                self.open_config();
            }
            3 => {
                self.adv_mode = 0;
                self.open_save_load(1);
            }
            4 => {
                self.adv_mode = 0;
                self.open_save_load(0);
            }
            _ => {}
        }
    }
    fn game_menu_allowed(&self) -> bool {
        {
            let scene = self.scene.borrow();
            if scene.movie.is_some() || scene.shake.is_some()
                || scene.active_tr.is_some()
            {
                return false;
            }
        }
        let disable = self
            .vm
            .as_ref()
            .is_some_and(|v| v.pragma_enabled("disable_control"));
        if disable {
            return false;
        }
        match self.vm.as_ref().map(|v| v.state()) {
            Some(RunState::Running) | None => true,
            Some(RunState::WaitFrames(_))
            | Some(RunState::AwaitAutoMessage { .. })
            | Some(RunState::WaitShake)
            | Some(RunState::WaitScroll) => false,
            Some(RunState::AwaitInput) => {
                self.scene.borrow().message.as_ref().is_none_or(|m| m.done())
            }
            Some(RunState::AwaitSelect { .. }) => true,
            Some(RunState::Ended) => false,
        }
    }
    fn vm_prohibit_save(&self) -> bool {
        let Some(vm) = &self.vm else { return false };
        let v = vm
            .locals()
            .get("prohibitSaveLoad")
            .or_else(|| vm.globals().get("prohibitSaveLoad"));
        v.is_some_and(|s| !s.is_empty() && s != "0")
    }
    fn vm_flag(&self, name: &str) -> bool {
        let Some(vm) = &self.vm else { return false };
        let v = vm.locals().get(name).or_else(|| vm.globals().get(name));
        v.is_some_and(|s| !s.is_empty() && s != "0")
    }
    /// 子目录界面族的侧边菜单素材（代替根目录 `gameMenu*.png`）。
    fn has_side_menu(&self) -> bool {
        !menu_asset_missing(&*self.resources, "sidemenu/baseAuto.png")
            && !menu_asset_missing(&*self.resources, "sidemenu/baseSkip.png")
    }
    /// 子目录界面族的右键菜单素材（代替平台弹出菜单）。
    fn has_rclick_menu(&self) -> bool {
        ["rclick/base.png", "rclick/baseItems.png", "rclick/baseOver.png", "rclick/baseBlur.png"]
            .iter()
            .all(|name| !menu_asset_missing(&*self.resources, name))
    }
    fn has_dyn_dialog(&self) -> bool {
        ["dlg/dynTitle.png", "dlg/dynExit.png", "dlg/dynYes.png", "dlg/dynNo.png"]
            .iter()
            .all(|name| !menu_asset_missing(&*self.resources, name))
    }
    fn side_menu_allowed(&self) -> bool {
        self.backlog.is_none() && self.game_menu_allowed() && !self.vm_flag("prohibitSideMenu")
    }
    /// 右键菜单各行能否点。屏幕类选项只有桌面窗口有意义；帮助与官网需要平台能打开外部内容。
    fn rclick_enabled(&self) -> [bool; 17] {
        use crate::subdir_ui::{RcItem, RC_ITEMS};
        let save_ok = !self.vm_prohibit_save();
        let desktop = cfg!(not(any(target_os = "android", target_arch = "wasm32")));
        RC_ITEMS.map(|item| match item {
            RcItem::Panel => self.game_menu_allowed(),
            RcItem::Backlog => self.vm.as_ref().is_some_and(|vm| !vm.backlog().is_empty()),
            RcItem::Auto | RcItem::Skip | RcItem::Config | RcItem::Title | RcItem::Exit => true,
            RcItem::QuickSave | RcItem::Save | RcItem::Load => save_ok,
            RcItem::Fullscreen | RcItem::Windowed | RcItem::Help | RcItem::Website => desktop,
            // 原程序的高精度缩放、抗锯齿开关和汉化说明在本实现里没有对应功能。
            RcItem::HiRes | RcItem::Smoothing | RcItem::AboutPatch => false,
        })
    }
    fn rclick_checked(&self) -> [bool; 17] {
        use crate::subdir_ui::{RcItem, RC_ITEMS};
        RC_ITEMS.map(|item| match item {
            RcItem::Auto => self.adv_mode == 1,
            RcItem::Skip => self.adv_mode == 2,
            RcItem::Fullscreen => self.screen_mode.is_fullscreen(),
            RcItem::Windowed => !self.screen_mode.is_fullscreen(),
            _ => false,
        })
    }
    fn rclick_command(&mut self, item: crate::subdir_ui::RcItem) {
        use crate::subdir_ui::{ConfirmAction, RcItem};
        self.rclick = None;
        match item {
            RcItem::Panel => self.context_menu_command(ContextMenuCommand::ToggleMessagePanel),
            RcItem::Backlog => self.enter_backlog(),
            RcItem::Auto => self.context_menu_command(ContextMenuCommand::ToggleAuto),
            RcItem::Skip => self.context_menu_command(ContextMenuCommand::ToggleSkip),
            RcItem::QuickSave => self.context_menu_command(ContextMenuCommand::QuickSave),
            RcItem::Save => self.context_menu_command(ContextMenuCommand::Save),
            RcItem::Load => self.context_menu_command(ContextMenuCommand::Load),
            RcItem::Config => self.context_menu_command(ContextMenuCommand::Config),
            RcItem::Fullscreen => self.context_menu_command(ContextMenuCommand::ScreenBorderless),
            RcItem::Windowed => self.context_menu_command(ContextMenuCommand::ScreenWindowed),
            RcItem::Help => self.context_menu_command(ContextMenuCommand::Help),
            RcItem::Website => self.context_menu_command(ContextMenuCommand::Website),
            RcItem::Title => self.ask_confirm(ConfirmAction::Title),
            RcItem::Exit => self.ask_confirm(ConfirmAction::Exit),
            RcItem::HiRes | RcItem::Smoothing | RcItem::AboutPatch => {}
        }
    }
    fn side_command(&mut self, cmd: crate::subdir_ui::SideCmd) {
        use crate::subdir_ui::{ConfirmAction, SideCmd};
        if cmd.needs_save() && self.vm_prohibit_save() {
            return;
        }
        match cmd {
            SideCmd::AutoSkip => self.gamemenu_click(0),
            SideCmd::QuickSave => self.gamemenu_click(1),
            SideCmd::TextWindow => self.toggle_message_panel(),
            SideCmd::Save => self.gamemenu_click(4),
            SideCmd::Load => self.gamemenu_click(3),
            SideCmd::System => self.gamemenu_click(2),
            SideCmd::Title => self.ask_confirm(ConfirmAction::Title),
        }
    }
    /// 回标题、退出先弹原生确认框；没有 `dlg\dyn*` 素材的作品维持原来的直接执行。
    fn ask_confirm(&mut self, action: crate::subdir_ui::ConfirmAction) {
        if self.has_dyn_dialog() {
            self.adv_mode = 0;
            self.confirm = Some(crate::subdir_ui::Confirm::new(action));
        } else {
            self.confirm_perform(action);
        }
    }
    fn confirm_perform(&mut self, action: crate::subdir_ui::ConfirmAction) {
        use crate::subdir_ui::ConfirmAction;
        self.confirm = None;
        self.rclick = None;
        self.side_menu.hide_now();
        match action {
            ConfirmAction::Title => self.to_title(),
            ConfirmAction::Exit => self.request_exit(),
        }
    }
    /// 确认框和右键菜单打开时独占输入。返回 true 表示已处理。
    fn handle_overlay_action(&mut self, input: Action) -> bool {
        if let Some(ask) = &mut self.ask {
            let (x, y) = match input {
                Action::MouseMove { x, y } => {
                    self.cursor = Some((x, y));
                    (x, y)
                }
                _ => self.cursor.unwrap_or((-1.0, -1.0)),
            };
            let kind = ask.kind;
            match input {
                Action::MouseMove { .. } => ask.buttons.pointer_moved(x, y),
                Action::Click { .. } => {
                    ask.buttons.pressed(x, y);
                }
                Action::MouseRelease => {
                    if let Some(i) = ask.buttons.released(x, y) {
                        self.ask_chosen(kind, i);
                    }
                }
                Action::Advance => {
                    if let Some(i) = ask.buttons.hover {
                        self.ask_chosen(kind, i);
                    }
                }
                Action::Left | Action::Up => {
                    let n = ask.buttons.rects.len();
                    ask.buttons.hover = Some(ask.buttons.hover.map_or(0, |h| (h + n - 1) % n));
                }
                Action::Right | Action::Down => {
                    let n = ask.buttons.rects.len();
                    ask.buttons.hover = Some(ask.buttons.hover.map_or(0, |h| (h + 1) % n));
                }
                Action::Cancel | Action::RightClick => self.ask = None,
                _ => {}
            }
            return true;
        }
        if self.route_select.is_some() {
            if !matches!(self.phase, Phase::Title { .. }) {
                self.route_select = None;
                return false;
            }
            let Some(route) = &mut self.route_select else { return true };
            let (x, y) = match input {
                Action::MouseMove { x, y } => {
                    self.cursor = Some((x, y));
                    (x, y)
                }
                _ => self.cursor.unwrap_or((-1.0, -1.0)),
            };
            match input {
                Action::MouseMove { .. } => route.buttons.pointer_moved(x, y),
                Action::Click { .. } => {
                    if route.settled() && !route.buttons.pressed(x, y) && crate::subdir_ui::RouteSelect::outside(x) {
                        self.route_select = None;
                    }
                }
                Action::MouseRelease => {
                    if let Some(i) = route.buttons.released(x, y) {
                        self.route_chosen(i);
                    }
                }
                Action::Advance => {
                    if let Some(i) = route.buttons.hover {
                        self.route_chosen(i);
                    }
                }
                Action::Left | Action::Right => {
                    // 按画面上从左到右的顺序移动。
                    let mut order: Vec<usize> = (0..route.buttons.rects.len()).collect();
                    order.sort_by(|&a, &b| route.buttons.rects[a][0].total_cmp(&route.buttons.rects[b][0]));
                    let pos = route.buttons.hover.and_then(|h| order.iter().position(|&o| o == h));
                    let n = order.len();
                    let next = match (pos, input) {
                        (None, _) => 0,
                        (Some(p), Action::Left) => (p + n - 1) % n,
                        (Some(p), _) => (p + 1) % n,
                    };
                    route.buttons.hover = order.get(next).copied();
                }
                Action::Cancel | Action::RightClick => self.route_select = None,
                _ => {}
            }
            return true;
        }
        if !matches!(self.phase, Phase::Game | Phase::Title { .. }) {
            self.confirm = None;
            self.rclick = None;
            return false;
        }
        if let Some(confirm) = &mut self.confirm {
            match input {
                Action::MouseMove { x, y } => {
                    self.cursor = Some((x, y));
                    confirm.pointer_moved(x, y);
                }
                Action::Click { .. } => {
                    let (x, y) = self.cursor.unwrap_or((-1.0, -1.0));
                    confirm.pressed(x, y);
                }
                Action::MouseRelease => {
                    let (x, y) = self.cursor.unwrap_or((-1.0, -1.0));
                    match confirm.released(x, y) {
                        Some(true) => {
                            let action = confirm.action;
                            self.confirm_perform(action);
                        }
                        Some(false) => self.confirm = None,
                        None => {}
                    }
                }
                Action::Cancel | Action::RightClick => self.confirm = None,
                Action::Advance => {
                    let action = confirm.action;
                    self.confirm_perform(action);
                }
                _ => {}
            }
            return true;
        }
        if self.rclick.is_some() {
            let enabled = self.rclick_enabled();
            let Some(menu) = &mut self.rclick else { return true };
            match input {
                Action::MouseMove { x, y } => {
                    self.cursor = Some((x, y));
                    menu.pointer_moved(x, y, &enabled);
                }
                Action::Click { .. } => {
                    let (x, y) = self.cursor.unwrap_or((-1.0, -1.0));
                    if menu.pressed(x, y, &enabled).is_err() {
                        self.rclick = None;
                    }
                }
                Action::MouseRelease => {
                    let (x, y) = self.cursor.unwrap_or((-1.0, -1.0));
                    if let Some(item) = menu.released(x, y, &enabled) {
                        self.rclick_command(item);
                    }
                }
                Action::Cancel | Action::RightClick => self.rclick = None,
                _ => {}
            }
            return true;
        }
        false
    }
    fn file_saves(&self) -> bool {
        cfg!(feature = "player") && self.native_vfs.is_some()
    }
    #[cfg(not(feature = "player"))]
    pub(crate) fn save_dir() -> PathBuf { PathBuf::new() }
    #[cfg(feature = "player")]
    pub(crate) fn save_dir() -> std::path::PathBuf {
        SAVE_DIR.get_or_init(|| {
            let dir = resolve_save_dir();
            #[cfg(not(target_arch = "wasm32"))]
            crate::storage::remove_stale_temps(&dir);
            dir
        }).clone()
    }
    fn open_save_load(&mut self, mode: u8) {
        self.rclick = None;
        self.side_menu.hide_now();
        let page = self.last_save_page;
        let from_game = matches!(self.phase, Phase::Game);
        let mut menu = if self.file_saves() {
            SaveLoadMenu::open(mode, page, from_game)
        } else {
            SaveLoadMenu::open_with_storage(
                mode,
                page,
                from_game,
                Rc::clone(&self.storage),
            )
        };
        menu.family = self.ui_family();
        if menu.family == UiFamily::Hd && self.classic_sheet_stage().is_some() {
            menu.family = UiFamily::Classic;
        }
        if !menu_asset_missing(&*self.resources, "saveload/loadScreen.png")
            && !menu_asset_missing(&*self.resources, "saveload/thumbAreaBase.png")
        {
            menu.use_subdir();
        }
        // 缺整页底图时按标准坐标自绘（小画布由 fallback_stage 缩放）。
        if menu.family == UiFamily::Classic && menu_asset_missing(&*self.resources, save_load_base(&menu))
        {
            menu.family = UiFamily::Standard;
        }
        self.phase = Phase::SaveLoad(Box::new(menu));
    }
    pub fn drain_platform_requests(&mut self) -> Vec<PlatformRequest> {
        self.platform_requests.drain(..).collect()
    }
    pub fn invalidate_resource_image(&self, name: &str) {
        self.resources.invalidate_image(name);
    }
    pub fn platform_response(&mut self, response: PlatformResponse) {
        match response {
            PlatformResponse::ScreenModeApplied { mode, ok } => {
                if self.pending_screen_mode != Some(mode) {
                    return;
                }
                self.pending_screen_mode = None;
                if ok {
                    self.screen_mode = mode;
                    self.settings.borrow_mut().screen_mode = mode.as_setting();
                    persist_settings_to(self.storage.as_ref(), &self.settings.borrow());
                } else {
                    log::warn!("画面模式 {mode:?} 应用失败，保持原模式");
                }
            }
            PlatformResponse::WindowGeometry(geometry) => {
                self.save_window_geometry(geometry);
                if self.pending_exit {
                    self.pending_exit = false;
                    self.quit = true;
                }
            }
            PlatformResponse::ContextMenuClosed {
                request_id,
                command,
            } if self.active_context_menu == Some(request_id) => {
                self.active_context_menu = None;
                if let Some(command) = command {
                    self.context_menu_command(command);
                }
            }
            PlatformResponse::SaveCommentClosed { request_id, comment } => {
                let Some((pending_id, abs)) = self.pending_save_comment.take() else {
                    return;
                };
                if pending_id != request_id {
                    self.pending_save_comment = Some((pending_id, abs));
                    return;
                }
                if let Phase::SaveLoad(menu) = &mut self.phase {
                    let _ = menu.resolve_save_comment(abs, comment);
                }
            }
            _ => {}
        }
    }
    pub fn input(&mut self, event: InputEvent) {
        match event {
            InputEvent::PointerMoved { x, y } => {
                self.handle_action(Action::MouseMove { x, y })
            }
            InputEvent::PointerLeft => self.handle_action(Action::MouseLeft),
            InputEvent::WheelSteps { x, y } => {
                self.handle_action(Action::MouseWheel { dx: x, dy: y })
            }
            InputEvent::PointerButton {
                button: PointerButton::Left,
                state: ButtonState::Pressed,
                click_count,
            } => {
                self.left_pointer_held = true;
                if self.scene.borrow().movie.is_none() {
                    self.handle_action(Action::Click {
                        click_count: click_count.max(1),
                    });
                }
            }
            InputEvent::PointerButton {
                button: PointerButton::Left,
                state: ButtonState::Released,
                ..
            } => {
                self.left_pointer_held = false;
                if !self.finish_movie_from_release() {
                    self.handle_action(Action::MouseRelease);
                }
            }
            InputEvent::PointerButton {
                button: PointerButton::Right,
                state: ButtonState::Released,
                ..
            } => {
                if !self.finish_movie_from_release() {
                    self.handle_action(Action::RightClick);
                }
            }
            InputEvent::PointerButton {
                button: PointerButton::Middle,
                state: ButtonState::Released,
                ..
            } => self.handle_action(Action::MiddleRelease),
            InputEvent::PointerButton { .. } => {}
            InputEvent::Key { key, state: ButtonState::Pressed, repeat } => {
                self.key_pressed(key, repeat)
            }
            InputEvent::Key { key, state: ButtonState::Released, .. } => {
                self.key_released(key)
            }
        }
    }
    fn handle_action(&mut self, input: Action) {
        if self.backlog.is_some() && matches!(self.phase, Phase::Game) {
            self.handle_backlog_action(input);
            return;
        }
        if matches!(input, Action::MouseLeft) {
            self.pointer_left();
            return;
        }
        let input = match (input, self.fallback_stage()) {
            (Action::MouseMove { x, y }, Some(stage)) => {
                let (x, y) = stage.to_stage(x, y);
                Action::MouseMove { x, y }
            }
            (input, _) => input,
        };
        if self.handle_overlay_action(input) {
            return;
        }
        let hd_ui = self.is_hd_ui();
        let title_hits = self.resolve_title_assets().hits;
        let memories_subdir = self.resolve_memories_assets().subdir;
        let cfg_layout = self.resolve_config_layout().unwrap_or(if hd_ui {
            crate::config::ConfigLayout::Hd
        } else {
            crate::config::ConfigLayout::Standard
        });
        let font_picker = self.config_has_font_picker(cfg_layout);
        let cfg_rows = (cfg_layout == crate::config::ConfigLayout::Subdir && matches!(self.phase, Phase::Config(..)))
            .then(|| self.subdir_config_rows())
            .flatten();
        let flat_voices = (cfg_layout != crate::config::ConfigLayout::Subdir && matches!(self.phase, Phase::Config(..)))
            .then(|| self.flat_voice_rows(cfg_layout))
            .flatten();
        let knob_w = self.resources.request_image("config/knob.png").ready().map_or(25.0, |i| i.logical_size().0);
        let config_hit = |x: f32, y: f32| {
            cfg_rows
                .as_ref()
                .and_then(|r| r.hit(x, y))
                .or_else(|| flat_voices.as_ref().and_then(|r| r.hit(x, y)))
                .or_else(|| {
                    crate::config::hit_layout(cfg_layout, x, y).filter(|c| {
                        !cfg_rows.as_ref().is_some_and(|r| r.table_cmd_replaced(*c))
                            && !flat_voices.as_ref().is_some_and(|r| r.table_cmd_replaced(*c))
                    })
                })
        };
        let config_slider = |cmd: u8, x: f32| {
            cfg_rows
                .as_ref()
                .and_then(|r| r.slider_value(cmd, x, knob_w))
                .unwrap_or_else(|| crate::config::slider_value_layout(cfg_layout, cmd, x))
        };
        let (lw, lh) = (self.logical_w, self.logical_h);
        let (gm_dx, gm_dy) = self.game_menu_offset();
        let enabled: Vec<bool> = (0..TITLE_MENU.len())
            .map(|i| self.title_item_enabled(i) && title_hits[i][2] > title_hits[i][0])
            .collect();
        let has_fb = self.has_flashbacks();
        let edition_lines = matches!(self.phase, Phase::Config(..)) && self.has_edition_lines();
        let mut apply_edition = false;
        match (&mut self.phase, input) {
            (Phase::Title { selection, hover }, Action::Up | Action::Left) => {
                loop {
                    *selection = selection
                        .checked_sub(1)
                        .unwrap_or(visible_title_items() - 1);
                    if enabled[*selection] {
                        break;
                    }
                }
                *hover = Some(*selection);
            }
            (Phase::Title { selection, hover }, Action::Down | Action::Right) => {
                loop {
                    *selection = (*selection + 1) % TITLE_MENU.len();
                    if enabled[*selection] {
                        break;
                    }
                }
                *hover = Some(*selection);
            }
            (Phase::Title { selection, hover }, Action::MouseMove { x, y }) => {
                self.cursor = Some((x, y));
                *hover = title_hit_test(&title_hits, x, y).filter(|&i| enabled[i]);
                if let Some(h) = *hover {
                    *selection = h;
                }
            }
            (Phase::Title { selection, hover }, Action::Click { .. }) => {
                self.menu_press = self
                    .cursor
                    .and_then(|(x, y)| title_hit_test(&title_hits, x, y))
                    .filter(|&i| enabled[i]);
                if let Some(i) = self.menu_press {
                    *hover = Some(i);
                    *selection = i;
                }
            }
            (Phase::Title { selection, hover }, Action::MouseRelease) => {
                let pressed = self.menu_press.take();
                let released = self
                    .cursor
                    .and_then(|(x, y)| title_hit_test(&title_hits, x, y))
                    .filter(|&i| enabled[i]);
                if let Some(i) = menu_release_commit(pressed, released) {
                    *hover = Some(i);
                    *selection = i;
                    self.title_activate(i);
                }
            }
            (Phase::Title { selection, hover }, Action::Advance) => {
                let sel = *selection;
                if enabled[sel] {
                    *hover = Some(sel);
                    self.title_activate(sel);
                }
            }
            (Phase::Title { .. }, Action::Cancel) => {
                queue_exit(
                    &mut self.quit,
                    &mut self.pending_exit,
                    &mut self.platform_requests,
                );
            }
            (Phase::SaveLoad(menu), Action::MouseMove { x, y }) => {
                self.cursor = Some((x, y));
                let _ = menu;
            }
            (Phase::SaveLoad(menu), Action::Click { click_count }) => {
                if menu.is_active() {
                    if let Some((x, y)) = self.cursor {
                        let cmd = if menu.subdir {
                            crate::saveload::subdir::hit(menu.mode != 0, menu.confirm.is_some(), x, y)
                        } else {
                            crate::saveload::hit_cmd_for(menu.family, x, y)
                        };
                        menu.pointer_press(cmd, click_count);
                    }
                }
            }
            (Phase::SaveLoad(menu), Action::MouseRelease) => {
                if menu.is_active() {
                    let cmd = self
                        .cursor
                        .map(|(x, y)| if menu.subdir {
                            crate::saveload::subdir::hit(menu.mode != 0, menu.confirm.is_some(), x, y)
                        } else {
                            crate::saveload::hit_cmd_for(menu.family, x, y)
                        })
                        .unwrap_or(0);
                    menu.pointer_release(cmd);
                }
            }
            (Phase::SaveLoad(menu), Action::Advance) => {
                if menu.is_active() {
                    menu.confirm();
                }
            }
            (Phase::SaveLoad(menu), Action::Cancel) => {
                if menu.is_active() {
                    menu.close();
                }
            }
            (Phase::SaveLoad(menu), Action::Up) => {
                if menu.is_active() {
                    menu.key_up()
                }
            }
            (Phase::SaveLoad(menu), Action::Down) => {
                if menu.is_active() {
                    menu.key_down()
                }
            }
            (Phase::SaveLoad(menu), Action::Left) => {
                if menu.is_active() {
                    menu.key_left()
                }
            }
            (Phase::SaveLoad(menu), Action::Right) => {
                if menu.is_active() {
                    menu.key_right()
                }
            }
            (Phase::SaveLoad(menu), Action::PageUp) => {
                if menu.is_active() {
                    menu.turn_page(-1)
                }
            }
            (Phase::SaveLoad(menu), Action::PageDown) => {
                if menu.is_active() {
                    menu.turn_page(1)
                }
            }
            (Phase::SaveLoad(menu), Action::HomeKey) => {
                if menu.is_active() {
                    let first = menu.first_page();
                    menu.jump_page(first);
                }
            }
            (Phase::SaveLoad(menu), Action::EndKey) => {
                if menu.is_active() {
                    let last = menu.last_page();
                    menu.jump_page(last)
                }
            }
            (Phase::Memories { hover }, Action::MouseMove { x, y }) => {
                self.cursor = Some((x, y));
                *hover = memories_hit_test_layout(hd_ui, memories_subdir, x, y)
                    .filter(|&i| i != 3 || has_fb);
            }
            (Phase::Memories { hover }, Action::Click { .. }) => {
                self.menu_press = self
                    .cursor
                    .and_then(|(x, y)| memories_hit_test_layout(hd_ui, memories_subdir, x, y))
                    .filter(|&i| i != 3 || has_fb)
                    .or(*hover);
                if let Some(i) = self.menu_press {
                    *hover = Some(i);
                }
            }
            (Phase::Memories { hover }, Action::MouseRelease) => {
                let pressed = self.menu_press.take();
                let released = self
                    .cursor
                    .and_then(|(x, y)| memories_hit_test_layout(hd_ui, memories_subdir, x, y))
                    .filter(|&i| i != 3 || has_fb)
                    .or(*hover);
                if let Some(i) = menu_release_commit(pressed, released) {
                    self.memories_activate(i);
                }
            }
            (Phase::Memories { .. }, Action::Cancel | Action::Advance) => {
                self.to_title();
            }
            (Phase::FlashbackMenu(fb), Action::MouseMove { x, y }) if !fb.board.is_empty() => {
                self.cursor = Some((x, y));
                fb.hover = fb.board_at(x, y);
            }
            (Phase::FlashbackMenu(fb), Action::Click { .. } | Action::Advance) if !fb.board.is_empty() => {
                let at = match (input, self.cursor) {
                    (Action::Click { .. }, Some((x, y))) => fb.board_at(x, y),
                    (Action::Click { .. }, None) => None,
                    _ => fb.hover,
                };
                match at {
                    Some(i) if i == fb.board.len() => fb.close(),
                    Some(i) => {
                        let script = fb.board[i].1.clone();
                        self.start_recall(&script);
                    }
                    None => {}
                }
            }
            (Phase::FlashbackMenu(fb), Action::Left | Action::Up) if !fb.board.is_empty() => {
                let n = fb.board.len() + 1;
                fb.hover = Some(fb.hover.map_or(0, |h| (h + n - 1) % n));
            }
            (Phase::FlashbackMenu(fb), Action::Right | Action::Down) if !fb.board.is_empty() => {
                let n = fb.board.len() + 1;
                fb.hover = Some(fb.hover.map_or(0, |h| (h + 1) % n));
            }
            (Phase::FlashbackMenu(fb), Action::MouseMove { x, y }) => {
                self.cursor = Some((x, y));
                fb.hover = match crate::flashback::hit_test(lw, lh, x, y) {
                    crate::flashback::FlashbackHit::Cell(c) if fb.page_entry(c).is_some() => Some(c),
                    _ => None,
                };
            }
            (Phase::FlashbackMenu(fb), Action::Click { .. }) => {
                if let Some((x, y)) = self.cursor {
                    match crate::flashback::hit_test(lw, lh, x, y) {
                        crate::flashback::FlashbackHit::Cell(c) => {
                            if let Some(script) = fb.page_entry(c).map(|e| e.script.clone()) {
                                self.audio.borrow_mut().stop_all();
                                self.phase = Phase::Game;
                                *self.scene.borrow_mut() = Scene::default();
                                self.return_to_memories_on_end = true;
                                self.restart_vm(&script);
        self.layer_videos.clear(&mut *self.audio.borrow_mut());
                                if self.vm.is_none() {
                                    self.to_memories();
                                }
                            }
                        }
                        crate::flashback::FlashbackHit::Prev => fb.prev_page(),
                        crate::flashback::FlashbackHit::Next => fb.next_page(),
                        crate::flashback::FlashbackHit::Return => fb.close(),
                        crate::flashback::FlashbackHit::None => {}
                    }
                }
            }
            (Phase::FlashbackMenu(fb), Action::PageUp | Action::Left) => fb.prev_page(),
            (Phase::FlashbackMenu(fb), Action::PageDown | Action::Right) => fb.next_page(),
            (Phase::FlashbackMenu(fb), Action::Cancel) => fb.close(),
            (Phase::FlashbackMenu(fb), Action::Advance) => {
                if let Some(c) = fb.hover {
                    if let Some(script) = fb.page_entry(c).map(|e| e.script.clone()) {
                        self.audio.borrow_mut().stop_all();
                        self.phase = Phase::Game;
                        *self.scene.borrow_mut() = Scene::default();
                        self.return_to_memories_on_end = true;
                        self.restart_vm(&script);
        self.layer_videos.clear(&mut *self.audio.borrow_mut());
                    }
                }
            }
            (Phase::CgGallery(g), Action::MouseMove { x, y }) => {
                self.cursor = Some((x, y));
                let _ = g;
            }
            (Phase::CgGallery(g), Action::Click { .. }) if g.subdir && g.viewer.is_none() => {
                use crate::cgmode::subdir as cs;
                let Some((x, y)) = self.cursor else { return };
                if g.fade < 255 {
                    return;
                }
                if let Some(cell) = (0..g.per_page()).find(|&c| in_rect(x, y, cs::cell_rect(c))) {
                    let seen = self.cg_seen.borrow();
                    if g.cell_unlocked(cell, &seen) {
                        let names = g.viewer_names(cell, &seen);
                        drop(seen);
                        if !names.is_empty() {
                            g.viewer = Some(CgViewer::new(names));
                            viewer_skip_missing(self.resources.as_ref(), g);
                        }
                    }
                    return;
                }
                if let Some(p) = (0..g.pages).find(|&p| in_rect(x, y, cs::dot_rect(p, g.pages, lw))) {
                    g.page = p;
                } else if in_rect(x, y, cs::BTN_PREV) {
                    g.command(2);
                } else if in_rect(x, y, cs::BTN_NEXT) {
                    g.command(3);
                } else if in_rect(x, y, cs::BTN_EXIT) {
                    g.command(4);
                }
            }
            (Phase::CgGallery(g), Action::Click { .. }) => {
                let (x, y) = match self.cursor {
                    Some(p) => p,
                    None => return,
                };
                if g.viewer.is_some() {
                    if let Some(v) = &mut g.viewer {
                        v.advance();
                    }
                    viewer_skip_missing(self.resources.as_ref(), g);
                    return;
                }
                if g.fade < 255 {
                    return;
                }
                for cell in 0..g.per_page() {
                    let (cx, cy) = g.cell_xy(cell);
                    if (cx..cx + crate::cgmode::CELL_W).contains(&x)
                        && (cy..cy + crate::cgmode::CELL_H).contains(&y)
                    {
                        let seen = self.cg_seen.borrow();
                        if g.cell_unlocked(cell, &seen) {
                            let names = g.viewer_names(cell, &seen);
                            drop(seen);
                            if !names.is_empty() {
                                g.viewer = Some(CgViewer::new(names));
                                viewer_skip_missing(self.resources.as_ref(), g);
                            }
                        }
                        return;
                    }
                }
                let (btn_back, btn_next, btn_return) = if g.hd {
                    (
                        crate::cgmode::BTN_BACK_HD,
                        crate::cgmode::BTN_NEXT_HD,
                        crate::cgmode::BTN_RETURN_HD,
                    )
                } else {
                    (
                        crate::cgmode::BTN_BACK,
                        crate::cgmode::BTN_NEXT,
                        crate::cgmode::BTN_RETURN,
                    )
                };
                if in_rect(x, y, btn_back) {
                    g.command(2);
                    return;
                }
                if in_rect(x, y, btn_next) && g.pages >= 2 {
                    g.command(3);
                    return;
                }
                if in_rect(x, y, btn_return) {
                    g.command(4);
                    return;
                }
            }
            (Phase::CgGallery(g), Action::Advance) => {
                if g.viewer.is_some() {
                    if let Some(v) = &mut g.viewer {
                        v.advance();
                    }
                    viewer_skip_missing(self.resources.as_ref(), g);
                }
            }
            (Phase::CgGallery(g), Action::Cancel) => {
                if g.viewer.take().is_none() {
                    g.close();
                }
            }
            (Phase::CgGallery(g), Action::PageUp) => g.command(2),
            (Phase::CgGallery(g), Action::PageDown) => g.command(3),
            (Phase::CgGallery(g), Action::MouseWheel { dx, dy }) => {
                if g.viewer.as_ref().is_none_or(|v| v.fade < 50) {
                    return;
                }
                let (sx, sy) = gallery_wheel_steps(dx, dy);
                let wide = g
                    .viewer
                    .as_ref()
                    .and_then(|v| v.current())
                    .and_then(|n| self.resources.request_image(n).ready())
                    .is_some_and(|i| i.logical_w > lw);
                if wide && sx == 0 {
                    gallery_scroll_for(self.resources.as_ref(), g, sy, 0, lw as i32, lh as i32);
                } else {
                    gallery_scroll_for(self.resources.as_ref(), g, sx, sy, lw as i32, lh as i32);
                }
            }
            (Phase::CgGallery(g), Action::Up) => {
                gallery_scroll_for(self.resources.as_ref(), g, 0, -200, lw as i32, lh as i32)
            }
            (Phase::CgGallery(g), Action::Down) => {
                gallery_scroll_for(self.resources.as_ref(), g, 0, 200, lw as i32, lh as i32)
            }
            (Phase::CgGallery(g), Action::Left) => {
                gallery_scroll_for(self.resources.as_ref(), g, -200, 0, lw as i32, lh as i32)
            }
            (Phase::CgGallery(g), Action::Right) => {
                gallery_scroll_for(self.resources.as_ref(), g, 200, 0, lw as i32, lh as i32)
            }
            (Phase::MusicMenu(m), Action::MouseMove { x, y }) => {
                self.cursor = Some((x, y));
                if m.subdir && m.volume_drag {
                    m.volume = crate::music::subdir::volume_at(x);
                    if m.playing {
                        if let Some(name) = m.track_at(m.playing_abs.max(0) as usize).map(str::to_string) {
                            self.audio.borrow_mut().play_bgm(&name, m.volume, 0, false, None, None, false);
                        }
                    }
                }
            }
            (Phase::MusicMenu(m), Action::MouseRelease) if m.subdir => m.volume_drag = false,
            (Phase::MusicMenu(m), Action::Click { .. }) if m.subdir => {
                use crate::music::subdir as ms;
                let Some((x, y)) = self.cursor else { return };
                if m.fade < 255 {
                    return;
                }
                let play = |audio: &Rc<RefCell<dyn AudioBackend>>, name: Option<String>, volume: i64| {
                    if let Some(name) = name {
                        audio.borrow_mut().play_bgm(&name, volume, 0, false, None, None, false);
                    }
                };
                if let Some(i) = (0..m.subdir_count()).find(|&i| in_rect(x, y, ms::cell_rect(i))) {
                    let name = m.play_abs(i);
                    play(&self.audio, name, m.volume);
                } else if in_rect(x, y, ms::BTN_PLAY) {
                    let abs = m.selected.max(0) as usize;
                    let name = m.play_abs(abs);
                    play(&self.audio, name, m.volume);
                } else if in_rect(x, y, ms::BTN_STOP) {
                    self.audio.borrow_mut().stop_bgm(None);
                    m.stop();
                } else if in_rect(x, y, ms::BTN_PREV) {
                    let name = m.step_abs(-1);
                    play(&self.audio, name, m.volume);
                } else if in_rect(x, y, ms::BTN_NEXT) {
                    let name = m.step_abs(1);
                    play(&self.audio, name, m.volume);
                } else if in_rect(x, y, ms::BTN_EXIT) {
                    m.close();
                } else if in_rect(x, y, [ms::VOLUME[0], ms::VOLUME[1] - 6.0, ms::VOLUME[2], ms::VOLUME[3] + 6.0]) {
                    m.volume = ms::volume_at(x);
                    m.volume_drag = true;
                    if m.playing {
                        let name = m.track_at(m.playing_abs.max(0) as usize).map(str::to_string);
                        play(&self.audio, name, m.volume);
                    }
                }
            }
            (Phase::MusicMenu(m), Action::Click { click_count }) => {
                let (x, y) = match self.cursor {
                    Some(p) => p,
                    None => return,
                };
                if m.fade < 255 {
                    return;
                }
                use crate::music as mus;
                let (btn_prev, btn_play, btn_stop, btn_next, btn_nextpage, btn_exit, track_hit) =
                    if m.hd {
                        (
                            mus::BTN_PREV_HD,
                            mus::BTN_PLAY_HD,
                            mus::BTN_STOP_HD,
                            mus::BTN_NEXT_HD,
                            mus::BTN_NEXTPAGE_HD,
                            mus::BTN_EXIT_HD,
                            mus::TRACK_HIT_HD,
                        )
                    } else {
                        (
                            mus::BTN_PREV,
                            mus::BTN_PLAY,
                            mus::BTN_STOP,
                            mus::BTN_NEXT,
                            mus::BTN_NEXTPAGE,
                            mus::BTN_EXIT,
                            mus::TRACK_HIT,
                        )
                    };
                if in_rect(x, y, btn_prev) {
                    if let Some(name) = m.step(-1) {
                        self.audio
                            .borrow_mut()
                            .play_bgm(&name, 100, 0, false, None, None, false);
                    }
                    return;
                }
                if in_rect(x, y, btn_play) {
                    let row = if m.selected >= 0 { m.selected } else { 0 };
                    if let Some(name) = m.play(row) {
                        self.audio
                            .borrow_mut()
                            .play_bgm(&name, 100, 0, false, None, None, false);
                    }
                    return;
                }
                if in_rect(x, y, btn_stop) {
                    self.audio.borrow_mut().stop_bgm(None);
                    m.stop();
                    return;
                }
                if in_rect(x, y, btn_next) {
                    if let Some(name) = m.step(1) {
                        self.audio
                            .borrow_mut()
                            .play_bgm(&name, 100, 0, false, None, None, false);
                    }
                    return;
                }
                if !m.hd && in_rect(x, y, mus::BTN_MODE) {
                    m.toggle_mode();
                    return;
                }
                if !m.hd && in_rect(x, y, mus::BTN_PREVPAGE) {
                    m.turn_mode(-1);
                    self.audio.borrow_mut().stop_bgm(None);
                    return;
                }
                if in_rect(x, y, btn_nextpage) {
                    m.turn_mode(1);
                    self.audio.borrow_mut().stop_bgm(None);
                    return;
                }
                if in_rect(x, y, btn_exit) {
                    m.close();
                    return;
                }
                let r = track_hit;
                if in_rect(x, y, r) {
                    let row = ((y - r[1]) / mus::ROW_H) as i32;
                    if m.row_track(row).is_some() {
                        if click_count >= 2 || m.hd || m.selected == row {
                            m.selected = row;
                            if let Some(name) = m.play(row) {
                                self.audio
                                    .borrow_mut()
                                    .play_bgm(&name, 100, 0, false, None, None, false);
                            }
                        } else {
                            m.selected = row;
                            if !m.playing {
                                m.highlight = row;
                            }
                        }
                    }
                }
            }
            (Phase::MusicMenu(m), Action::Advance) => {
                if m.selected >= 0 {
                    if let Some(name) = m.play(m.selected) {
                        self.audio
                            .borrow_mut()
                            .play_bgm(&name, 100, 0, false, None, None, false);
                    }
                }
            }
            (Phase::MusicMenu(m), Action::Cancel) => m.close(),
            (Phase::Config(cfg, _), Action::MouseMove { x, y }) => {
                self.cursor = Some((x, y));
                cfg.hover = config_hit(x, y)
                    .filter(|cmd| matches!(* cmd, 100 | 101));
                if let (true, Some(cmd)) = (cfg.is_active(), cfg.drag) {
                    config_slider_set(
                        &self.settings,
                        cmd,
                        config_slider(cmd, x),
                    );
                }
            }
            (Phase::Config(cfg, _), Action::Click { .. }) => {
                if !cfg.is_active() {
                    return;
                }
                let Some((x, y)) = self.cursor else { return };
                let Some(cmd) = config_hit(x, y)
                    .filter(|&cmd| !crate::config::is_edition_widget(cmd) || edition_lines)
                else {
                    return;
                };
                cfg.hover = matches!(cmd, 100 | 101).then_some(cmd);
                cfg.pressed_button = None;
                match cmd {
                    1..=3 | 17..=19 | crate::config::HSE_VOLUME => {
                        cfg.drag = Some(cmd);
                        self.platform_requests
                            .push_back(PlatformRequest::SetPointerCapture {
                                enabled: true,
                            });
                        config_slider_set(
                            &self.settings,
                            cmd,
                            config_slider(cmd, x),
                        );
                    }
                    8 => cfg.screen_mode = 1,
                    9 => cfg.screen_mode = 0,
                    100 => {
                        cfg.pressed_button = Some(100);
                    }
                    101 => {
                        cfg.pressed_button = Some(101);
                    }
                    4 | 5 if !font_picker => {}
                    4 | 5 => {
                        let direction = if cmd == 4 { -1 } else { 1 };
                        match self.atlas.cycle_face(direction) {
                            Ok(face) => {
                                cfg.font_name = face.clone();
                                self.settings.borrow_mut().fontname = face;
                            }
                            Err(err) => log::warn!("字体切换失败: {err:#}"),
                        }
                    }
                    36 => self.settings.borrow_mut().mode_nnl = 0,
                    37 => self.settings.borrow_mut().mode_nnl = 1,
                    _ => config_widget(
                        &self.settings,
                        &self.audio,
                        cmd,
                        cfg_layout == crate::config::ConfigLayout::Subdir,
                        &self.voice_keys,
                    ),
                }
            }
            (Phase::Config(cfg, _), Action::MouseRelease) => {
                let hit = self
                    .cursor
                    .and_then(|(x, y)| config_hit(x, y))
                    .filter(|cmd| matches!(* cmd, 100 | 101));
                cfg.hover = hit;
                if cfg.drag.take().is_some() {
                    self.platform_requests
                        .push_back(PlatformRequest::SetPointerCapture {
                            enabled: false,
                        });
                }
                let pressed = cfg.pressed_button.take();
                if cfg.is_active() && pressed == hit {
                    match pressed {
                        Some(100) => {
                            queue_config_screen_mode(
                                self.screen_mode,
                                &mut self.pending_screen_mode,
                                &mut self.platform_requests,
                                cfg.screen_mode != 0,
                            );
                            persist_settings_to(
                                self.storage.as_ref(),
                                &self.settings.borrow(),
                            );
                            apply_edition = true;
                            cfg.begin_close();
                        }
                        Some(101) => {
                            if let Err(err) = self
                                .atlas
                                .set_face(&cfg.original_font_name)
                            {
                                log::warn!("恢复字体失败: {err:#}");
                            }
                            *self.settings.borrow_mut() = Settings::load_or_default();
                            self.settings.borrow_mut().ensure_voice_keys(&self.voice_keys);
                            cfg.begin_close();
                        }
                        _ => {}
                    }
                }
            }
            (Phase::Config(cfg, _), Action::Advance) => {
                if cfg.is_active() {
                    queue_config_screen_mode(
                        self.screen_mode,
                        &mut self.pending_screen_mode,
                        &mut self.platform_requests,
                        cfg.screen_mode != 0,
                    );
                    persist_settings_to(self.storage.as_ref(), &self.settings.borrow());
                    apply_edition = true;
                    cfg.begin_close();
                }
            }
            (Phase::Config(cfg, _), Action::Cancel) => {
                if cfg.is_active() {
                    if let Err(err) = self.atlas.set_face(&cfg.original_font_name) {
                        log::warn!("恢复字体失败: {err:#}");
                    }
                    *self.settings.borrow_mut() = Settings::load_or_default();
                    self.settings.borrow_mut().ensure_voice_keys(&self.voice_keys);
                    cfg.begin_close();
                }
            }
            (Phase::Game, Action::Click { .. }) => {
                let (x, y) = self.cursor.unwrap_or((-1.0, -1.0));
                let select_count = self.vm.as_ref().and_then(|v| match v.state() {
                    RunState::AwaitSelect { choices } => Some(choices.len()),
                    _ => None,
                });
                if let Some(count) = select_count {
                    self.select_press = select_hit_test(lw, lh, count, x, y);
                    if self.select_press.is_some() {
                        self.select_hover = self.select_press;
                        return;
                    }
                }
                if self.has_side_menu() {
                    let allowed = self.side_menu_allowed();
                    if !self.side_menu.pressed(x, y, allowed) && select_count.is_none() {
                        self.game_advance_click();
                    }
                    return;
                }
                let allowed = self.game_menu_allowed();
                let prohibit = self.vm_prohibit_save();
                match self.game_menu.mouse_offset(x, y, true, allowed, prohibit, gm_dx, gm_dy) {
                    crate::gamemenu::MouseOutcome::Command(i) => self.gamemenu_click(i),
                    crate::gamemenu::MouseOutcome::Consumed => {}
                    crate::gamemenu::MouseOutcome::None => {
                        if select_count.is_none() {
                            self.game_advance_click();
                        }
                    }
                }
            }
            (Phase::Game, Action::MouseRelease) => {
                let (x, y) = self.cursor.unwrap_or((-1.0, -1.0));
                let select_count = self.vm.as_ref().and_then(|v| match v.state() {
                    RunState::AwaitSelect { choices } => Some(choices.len()),
                    _ => None,
                });
                if let Some(count) = select_count {
                    let pressed = self.select_press.take();
                    let released = select_hit_test(lw, lh, count, x, y);
                    if let Some(idx) = menu_release_commit(pressed, released) {
                        self.select_hover = None;
                        if let Some(vm) = &mut self.vm {
                            vm.choose_select(idx);
                        }
                        return;
                    }
                }
                if self.has_side_menu() {
                    if let Some(cmd) = self.side_menu.released(x, y) {
                        self.side_command(cmd);
                    }
                    return;
                }
                let allowed = self.game_menu_allowed();
                let prohibit = self.vm_prohibit_save();
                if let crate::gamemenu::MouseOutcome::Command(i) = self
                    .game_menu
                    .mouse_offset(x, y, false, allowed, prohibit, gm_dx, gm_dy)
                {
                    self.gamemenu_click(i);
                }
            }
            (Phase::Game, Action::Advance) => {
                let select_count = self.vm.as_ref().and_then(|v| match v.state() {
                    RunState::AwaitSelect { choices } => Some(choices.len()),
                    _ => None,
                });
                if let Some(count) = select_count {
                    let idx = self.select_hover.unwrap_or(0).min(count.saturating_sub(1));
                    self.select_hover = None;
                    self.select_press = None;
                    if let Some(vm) = &mut self.vm {
                        vm.choose_select(idx);
                    }
                } else {
                    self.game_advance_click();
                }
            }
            (Phase::Game, Action::Down) => {
                if let Some(RunState::AwaitSelect { choices }) = self.vm.as_ref().map(|v| v.state()) {
                    let n = choices.len().max(1);
                    self.select_hover = Some(self.select_hover.map_or(0, |i| (i + 1) % n));
                }
            }
            (Phase::Game, Action::RightClick) => {
                self.request_context_menu();
            }
            (Phase::Game, Action::MiddleRelease | Action::ToggleMessagePanel) => {
                self.toggle_message_panel();
            }
            (Phase::Game, Action::Up | Action::PageUp) => {
                if let Some(RunState::AwaitSelect { choices }) = self.vm.as_ref().map(|v| v.state()) {
                    let n = choices.len().max(1);
                    self.select_hover = Some(self.select_hover.and_then(|i| i.checked_sub(1)).unwrap_or(n - 1));
                } else {
                    self.enter_backlog();
                }
            }
            (Phase::Game, Action::MouseWheel { dy, .. }) if dy > 0.0 => {
                self.enter_backlog()
            }
            (Phase::Game, Action::MouseWheel { dy, .. }) if dy < 0.0 => {
                self.game_advance_click()
            }
            (Phase::Game, Action::MouseMove { x, y }) => {
                self.cursor = Some((x, y));
                if let Some(RunState::AwaitSelect { choices }) = self.vm.as_ref().map(|v| v.state()) {
                    self.select_hover = select_hit_test(lw, lh, choices.len(), x, y);
                }
                if self.has_side_menu() {
                    let allowed = self.side_menu_allowed();
                    self.side_menu.pointer_moved(x, y, allowed);
                    return;
                }
                let allowed = self.game_menu_allowed();
                let prohibit = self.vm_prohibit_save();
                if let crate::gamemenu::MouseOutcome::Command(i) = self
                    .game_menu
                    .mouse_offset(x, y, false, allowed, prohibit, gm_dx, gm_dy)
                {
                    self.gamemenu_click(i);
                }
            }
            (_, Action::CtrlHeld(on)) => self.fast_forward = on,
            _ => {}
        }
        if apply_edition && edition_lines {
            self.apply_edition_setting();
        }
    }
    /// 脚本带 `[e]`/`[j]` 两套演出写法时，设置页才有演出脚本选项。
    fn has_edition_lines(&self) -> bool {
        self.native_vfs.as_ref().is_some_and(|vfs| vfs.has_edition_lines())
    }
    /// 设置页确定后：原程序把演出脚本选项同时写进全局变量 `EYE_SEQ_DEFAULT = 2 + modeNNL`。
    fn apply_edition_setting(&mut self) {
        let value = (2 + i64::from(self.settings.borrow().mode_nnl != 0)).to_string();
        if self.progress.get("EYE_SEQ_DEFAULT") == Some(&value) {
            return;
        }
        self.progress.insert("EYE_SEQ_DEFAULT".into(), value.clone());
        if let Some(vm) = &mut self.vm {
            vm.seed_globals(&std::iter::once(("EYE_SEQ_DEFAULT".to_string(), value)).collect());
        }
        self.persist_progress();
    }
    fn key_pressed(&mut self, key: InputKey, repeat: bool) {
        if self.scene.borrow().movie.is_some() {
            if !repeat {
                self.movie_key_armed = true;
            }
            return;
        }
        let action = match key {
            InputKey::Enter => Action::Advance,
            InputKey::Space if matches!(self.phase, Phase::Title { .. }) => {
                Action::Advance
            }
            InputKey::Space => Action::ToggleMessagePanel,
            InputKey::Escape => Action::Cancel,
            InputKey::ArrowUp => Action::Up,
            InputKey::ArrowDown => Action::Down,
            InputKey::ArrowLeft => Action::Left,
            InputKey::ArrowRight => Action::Right,
            InputKey::PageUp => Action::PageUp,
            InputKey::PageDown => Action::PageDown,
            InputKey::Home => Action::HomeKey,
            InputKey::End => Action::EndKey,
            InputKey::Control => Action::CtrlHeld(true),
            InputKey::F5 => {
                let path = Self::save_dir().join("eden0001.sav");
                if let Err(err) = self.quick_save(&path) {
                    log::error!("快速存档失败 {}: {err:?}", path.display());
                }
                return;
            }
            InputKey::F9 => {
                let path = Self::save_dir().join("eden0001.sav");
                if path.exists() {
                    if let Err(err) = self.load(&path) {
                        log::error!("快速读档失败 {}: {err:?}", path.display());
                    }
                }
                return;
            }
            InputKey::Character(_) | InputKey::Other => return,
        };
        self.handle_action(action);
    }
    fn key_released(&mut self, key: InputKey) {
        if key == InputKey::Control {
            self.fast_forward = false;
        }
        if self.scene.borrow().movie.is_some() {
            let armed = std::mem::take(&mut self.movie_key_armed);
            if armed {
                self.finish_movie_from_release();
            }
        }
    }
    fn finish_movie_from_release(&mut self) -> bool {
        let skip_allowed = self
            .scene
            .borrow()
            .movie
            .as_ref()
            .map(|movie| match movie {
                crate::scene::MovieState::Pending(request)
                | crate::scene::MovieState::Playing(request) => request.skip_allowed,
            });
        let Some(skip_allowed) = skip_allowed else {
            return false;
        };
        if skip_allowed {
            if let Some(vm) = &mut self.vm {
                vm.mark_movie_interrupted();
            }
            self.finish_movie_wait();
        }
        true
    }
    fn pointer_left(&mut self) {
        self.cursor = None;
        self.menu_press = None;
        match &mut self.phase {
            Phase::Title { hover, .. } | Phase::Memories { hover } => *hover = None,
            Phase::FlashbackMenu(fb) => fb.hover = None,
            Phase::Config(cfg, _) => cfg.hover = None,
            Phase::Game => self.game_menu.pointer_left(),
            _ => {}
        }
    }
    fn next_platform_request_id(&mut self) -> RequestId {
        let id = self.next_request_id;
        self.next_request_id = self.next_request_id.wrapping_add(1).max(1);
        id
    }
    fn request_context_menu(&mut self) {
        if self.active_context_menu.is_some() || !matches!(self.phase, Phase::Game)
            || self.backlog.is_some() || self.scene.borrow().movie.is_some()
            || self.vm.as_ref().is_some_and(|vm| vm.pragma_enabled("disable_control"))
        {
            return;
        }
        if self.has_rclick_menu() {
            self.side_menu.hide_now();
            self.rclick = Some(crate::subdir_ui::RClickMenu::open(self.cursor, self.logical_w, self.logical_h));
            return;
        }
        let request_id = self.next_platform_request_id();
        self.active_context_menu = Some(request_id);
        self.platform_requests
            .push_back(PlatformRequest::ShowContextMenu {
                request_id,
                state: ContextMenuState {
                    panel_hidden: self.message_panel_hidden,
                    panel_toggle_enabled: self.game_menu_allowed(),
                    auto_checked: self.adv_mode == 1,
                    skip_checked: self.adv_mode == 2,
                    save_load_enabled: !self.vm_prohibit_save(),
                    screen_mode: self.screen_mode,
                },
            });
    }
    fn context_menu_command(&mut self, command: ContextMenuCommand) {
        match command {
            ContextMenuCommand::ReturnToTitle => self.to_title(),
            ContextMenuCommand::ToggleMessagePanel => self.toggle_message_panel(),
            ContextMenuCommand::ToggleAuto => {
                self.adv_mode = if self.adv_mode == 1 { 0 } else { 1 };
                self.auto_ticks = 0;
            }
            ContextMenuCommand::ToggleSkip => {
                self.adv_mode = if self.adv_mode == 2 { 0 } else { 2 };
                self.auto_ticks = 0;
            }
            ContextMenuCommand::QuickSave => self.gamemenu_click(1),
            ContextMenuCommand::Save => self.gamemenu_click(4),
            ContextMenuCommand::Load => self.gamemenu_click(3),
            ContextMenuCommand::Config => self.gamemenu_click(2),
            ContextMenuCommand::ScreenBorderless => {
                self.context_screen_mode(ScreenMode::Borderless)
            }
            ContextMenuCommand::ScreenWindowed => {
                self.context_screen_mode(ScreenMode::Windowed)
            }
            ContextMenuCommand::Help => {
                self.platform_requests.push_back(PlatformRequest::OpenHelp)
            }
            ContextMenuCommand::Website => {
                self.platform_requests
                    .push_back(PlatformRequest::OpenUrl {
                        url: "http://www.minori.ph/".into(),
                    });
            }
            ContextMenuCommand::Exit => self.request_exit(),
        }
    }
    fn request_screen_mode(&mut self, mode: ScreenMode) {
        if self.screen_mode == mode {
            return;
        }
        self.pending_screen_mode = Some(mode);
        self.platform_requests
            .push_back(PlatformRequest::SetScreenMode {
                mode,
            });
    }
    fn context_screen_mode(&mut self, mode: ScreenMode) {
        if self.screen_mode.is_fullscreen() {
            self.request_screen_mode(ScreenMode::Windowed);
        } else {
            self.request_screen_mode(mode);
        }
    }
    pub fn request_exit(&mut self) {
        queue_exit(&mut self.quit, &mut self.pending_exit, &mut self.platform_requests);
    }
    pub fn notify_focus_lost(&mut self) {
        #[cfg(target_os = "android")]
        self.audio.borrow_mut().set_paused(true);
        #[cfg(target_os = "android")]
        self.movie.borrow_mut().set_paused(true);
        self.layer_videos.set_paused(true);
        self.focused = false;
        self.menu_press = None;
        if self.pending_exit || self.quit {
            return;
        }
        if self.screen_mode.is_fullscreen() {
            self.request_screen_mode(ScreenMode::Windowed);
        }
    }
    pub fn notify_focus_gained(&mut self) {
        #[cfg(target_os = "android")]
        self.audio.borrow_mut().set_paused(false);
        #[cfg(target_os = "android")]
        self.movie.borrow_mut().set_paused(false);
        self.layer_videos.set_paused(false);
        self.focused = true;
    }
    fn background_progress_allowed(&self) -> bool {
        background_progress_allowed(self.focused, &self.settings)
    }
    fn stop_voice_for_advance(&mut self) {
        stop_voice_on_advance(&self.settings, &self.audio);
    }
    fn save_window_geometry(&mut self, geometry: WindowGeometry) {
        let window_mode = if geometry.maximized {
            3
        } else {
            self.screen_mode.as_setting()
        };
        {
            let mut settings = self.settings.borrow_mut();
            settings.window_x = i64::from(geometry.x);
            settings.window_y = i64::from(geometry.y);
            settings.window_width = i64::from(geometry.width);
            settings.window_height = i64::from(geometry.height);
            settings.window_mode = window_mode;
        }
        persist_settings_to(self.storage.as_ref(), &self.settings.borrow());
    }
    fn toggle_message_panel(&mut self) {
        self.adv_mode = 0;
        self.auto_ticks = 0;
        self.message_panel_hidden = !self.message_panel_hidden;
    }
    fn enter_backlog(&mut self) {
        if !matches!(self.phase, Phase::Game)
            || self.vm.as_ref().is_some_and(|vm| vm.pragma_enabled("disable_control"))
        {
            return;
        }
        let entries = self
            .vm
            .as_ref()
            .map(|vm| vm.backlog().to_vec())
            .unwrap_or_default();
        if let Some(view) = BacklogView::new(entries) {
            self.adv_mode = 0;
            self.auto_ticks = 0;
            self.audio.borrow_mut().stop_voice();
            self.backlog = Some(view);
        }
    }
    fn exit_backlog(&mut self) {
        self.backlog_hover = None;
        self.backlog_rows.borrow_mut().clear();
        let captured = self.backlog.as_ref().is_some_and(|view| view.dragging_gauge);
        self.backlog = None;
        self.audio.borrow_mut().stop_voice();
        if captured {
            self.platform_requests
                .push_back(PlatformRequest::SetPointerCapture {
                    enabled: false,
                });
        }
    }
    fn handle_backlog_action(&mut self, input: Action) {
        if let Some(layout) = self.backlog_layout() {
            if self.handle_list_backlog(input, &layout) {
                return;
            }
        }
        match input {
            Action::MouseMove { x, y } => {
                self.cursor = Some((x, y));
                let lh = self.logical_h;
                if let Some(view) = &mut self.backlog {
                    if view.dragging_gauge {
                        view.set_from_gauge_y_for(y, lh);
                    }
                }
            }
            Action::MouseLeft => self.cursor = None,
            Action::Click { .. } => {
                let gauge = gauge_rect_for(self.logical_w, self.logical_h);
                let lh = self.logical_h;
                let on_gauge = self
                    .cursor
                    .is_some_and(|(x, y)| in_rect(x, y, gauge));
                if on_gauge {
                    if let (Some((_, y)), Some(view)) = (
                        self.cursor,
                        &mut self.backlog,
                    ) {
                        view.dragging_gauge = true;
                        view.set_from_gauge_y_for(y, lh);
                        self.platform_requests
                            .push_back(PlatformRequest::SetPointerCapture {
                                enabled: true,
                            });
                    }
                } else {
                    self.play_backlog_voice();
                }
            }
            Action::MouseRelease => {
                if let Some(view) = &mut self.backlog {
                    if view.dragging_gauge {
                        view.dragging_gauge = false;
                        self.platform_requests
                            .push_back(PlatformRequest::SetPointerCapture {
                                enabled: false,
                            });
                    }
                }
            }
            Action::MouseWheel { dy, .. } if dy > 0.0 => {
                if let Some(view) = &mut self.backlog {
                    view.older(dy.abs().round().max(1.0) as usize);
                }
            }
            Action::MouseWheel { dy, .. } if dy < 0.0 => {
                let stay = self
                    .backlog
                    .as_mut()
                    .is_some_and(|view| view.newer(dy.abs().round().max(1.0) as usize));
                if !stay {
                    self.exit_backlog();
                }
            }
            Action::Up | Action::PageUp => {
                if let Some(view) = &mut self.backlog {
                    view.older(1);
                }
            }
            Action::Down | Action::PageDown => {
                if !self.backlog.as_mut().is_some_and(|view| view.newer(1)) {
                    self.exit_backlog();
                }
            }
            Action::HomeKey => {
                if let Some(view) = &mut self.backlog {
                    view.oldest();
                }
            }
            Action::EndKey => {
                if let Some(view) = &mut self.backlog {
                    view.newest();
                }
            }
            Action::Advance => self.play_backlog_voice(),
            Action::Cancel | Action::RightClick => self.exit_backlog(),
            Action::CtrlHeld(on) => self.fast_forward = on,
            _ => {}
        }
    }
    fn play_backlog_voice(&mut self) {
        let voice = self
            .backlog
            .as_ref()
            .map(|view| view.current().voice.clone())
            .unwrap_or_default();
        self.play_voice_line(&voice);
    }
    fn play_voice_line(&mut self, voice: &str) {
        if self.settings.borrow().backlog_voice_playback == 0 {
            return;
        }
        if voice.is_empty() {
            return;
        }
        crate::host::play_line(&mut *self.audio.borrow_mut(), &self.settings.borrow(),
                               &self.voice_keys, voice, &[]);
    }
    pub fn quick_save(&mut self, path: &Path) -> anyhow::Result<()> {
        self.save_to(path, self.save_label("クイックセーブ", "快速存档"))
    }
    /// 宿主自己写的存档备注跟随当前游戏语言。
    fn save_label(&self, ja: &'static str, zh: &'static str) -> &'static str {
        if self.native_vfs.as_ref().is_some_and(|v| v.is_chinese()) { zh } else { ja }
    }
    fn save_to(&mut self, path: &Path, comment: &str) -> anyhow::Result<()> {
        self.save_impl(path, comment, false)
    }
    fn save_impl(&mut self, path: &Path, comment: &str, automatic: bool) -> anyhow::Result<()> {
        let Some(vm) = &self.vm else {
            anyhow::bail!("VM 未运行");
        };
        let mut body = if automatic {
            vm.save_data_limited(self.settings.borrow().auto_save_backlog_limit.max(0) as usize)
        } else { vm.save_data() };
        let live = self.scene.borrow();
        let settled = vm.host().inline.settled(&live);
        let scene = settled.as_ref().unwrap_or(&live);
        // 显示每秒才更新一次；落盘取本帧的百分秒，包含刚执行 .set 的情况。
        if scene.frame.as_deref() == Some(crate::stage_fx::FINDER_FRAME) {
            body.variables.retain(|(key, _)| key != "frameParam");
            body.variables.push(("frameParam".into(), scene.finder.centis.to_string()));
        }
        body.variables.retain(|(key, _)| {
            key != crate::scene::NamedLayers::SAVE_KEY
                && key != crate::stage_fx::WalkScroll::SAVE_KEY
                && key != "tr_Mask"
                && key != crate::scene::Scene::ACTIVE_CHARS_SAVE_KEY
        });
        if let Some(walk) = &scene.walk {
            body.variables.push((crate::stage_fx::WalkScroll::SAVE_KEY.into(), ron::to_string(walk)?));
        }
        if let Some(mask) = &scene.tr.mask {
            body.variables.push(("tr_Mask".into(), mask.clone()));
        }
        if !scene.named_layers.is_empty() {
            body.variables.push((crate::scene::NamedLayers::SAVE_KEY.into(), ron::to_string(&scene.named_layers)?));
        }
        if !scene.active_chars.is_empty() {
            body.variables.push((
                crate::scene::Scene::ACTIVE_CHARS_SAVE_KEY.into(),
                ron::to_string(&scene.active_chars)?,
            ));
        }
        drop(live);
        self.saves_exist.set(Some(true));
        let file = eden_formats::SaveFile {
            header: eden_formats::SaveHeader {
                comment: comment.into(),
                route: [0; 4],
            },
            body,
        };
        #[cfg(not(target_arch = "wasm32"))]
        if automatic {
            use crate::saveload::auto_writer::{Job, preview};
            // 只缩采背景，不做全屏 GPU 回读。压缩和文件 I/O 在串行工作线程完成。
            let image = self.scene.borrow().bg.as_ref().and_then(|bg| match self.resources.request_image(&bg.name) {
                crate::resource::ResourceState::Ready(img) => Some(img),
                _ => None,
            });
            let job = Job {
                path: path.to_owned(), file,
                port: self.native_vfs.as_ref().is_some_and(|vfs| vfs.has_script_overrides()),
                pixels: preview(image.as_deref()),
            };
            let thumb = path.with_extension("png");
            self.resources.invalidate_image(&thumb.to_string_lossy());
            if self.file_saves() { return self.auto_writer.submit(job); }
            let (bytes,png) = job.encode()?;
            self.write_persistent(&thumb, &png)?;
            return self.write_persistent(path, &bytes);
        }
        let bytes = if self
            .native_vfs
            .as_ref()
            .is_some_and(|vfs| vfs.has_script_overrides())
        {
            eden_formats::write_port_sav(&file)
        } else {
            eden_formats::write_sav(&file)
        };
        #[cfg(target_arch = "wasm32")]
        {
            let save_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "存档路径没有有效文件名: {}", path.display()
                    )
                })?;
            self.platform_requests
                .push_back(PlatformRequest::PersistSave {
                    save_name: save_name.to_owned(),
                    bytes,
                });
            log::info!("Web 存档已进入异步持久化队列 → {save_name}");
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.write_persistent(path, &bytes)?;
            #[cfg(feature = "player")]
            {
                let vp = self.viewport();
                let (draw, mask_tr) = self.compose(&vp);
                let names: Vec<&str> = draw
                    .sprites
                    .iter()
                    .chain(draw.sprites2.iter())
                    .map(|s| s.image.as_str())
                    .chain(draw.effects.iter().map(|effect| effect.image.as_str()))
                    .chain(mask_tr.as_ref().map(|m| m.mask.as_str()))
                    .collect();
                self.renderer.prefetch(self.resources.as_ref(), &names);
                match self
                    .renderer
                    .render_thumbnail_png_sized(
                        &draw,
                        mask_tr.as_ref(),
                        &mut self.atlas,
                        self.resources.as_ref(),
                        self.logical_w.round() as u32,
                        self.logical_h.round() as u32,
                    )
                {
                    Ok(png) => {
                        let thumb = path.with_extension("png");
                        self.write_persistent(&thumb, &png)?;
                        self.resources.invalidate_image(&thumb.to_string_lossy());
                        if let Some(name) = thumb.file_name().and_then(|name| name.to_str())
                        {
                            self.resources.invalidate_image(&format!("~save/{name}"));
                        }
                        log::info!("缩略图 → {}", thumb.display());
                    }
                    Err(e) => log::warn!("缩略图渲染失败: {e:?}"),
                }
            }
            log::info!("存档 → {}", path.display());
            Ok(())
        }
    }
    pub fn load(&mut self, path: &Path) -> anyhow::Result<()> {
        let bytes = self.read_persistent(path)?;
        let file = eden_formats::read_save_file(&bytes)?;
        let script = file
            .body
            .variables
            .iter()
            .find(|(k, _)| k == "script_Filename")
            .map(|(_, v)| v.clone())
            .ok_or_else(|| anyhow::anyhow!("存档缺 script_Filename"))?;
        self.restart_vm(&script);
        self.layer_videos.clear(&mut *self.audio.borrow_mut());
        self.audio.borrow_mut().stop_voice();
        self.stage_clips.clear();
        self.stand_anims.clear();
        let (snapshot, pc) = {
            let Some(vm) = &mut self.vm else { unreachable!() };
            vm.restore_save(&file.body);
            let scene = Scene::rebuild_from_system(&vm.system_snapshot());
            if scene.frame.as_deref() == Some(crate::stage_fx::FINDER_FRAME) {
                vm.set_local("finderCounter", scene.finder.seconds().to_string());
            }
            *self.scene.borrow_mut() = scene;
            let _ = vm.step();
            vm.host_mut().inline.advance(&mut self.scene.borrow_mut(), true);
            (vm.system_snapshot(), vm.pc())
        };
        self.restore_saved_loop_audio(&snapshot);
        self.phase = Phase::Game;
        self.backlog = None;
        self.message_panel_hidden = false;
        self.active_context_menu = None;
        self.pending_save_comment = None;
        self.game_menu = Default::default();
        self.adv_mode = 0;
        self.auto_ticks = 0;
        log::info!("读档 ← {}（{}:{}）", path.display(), script, pc);
        Ok(())
    }
    /// 组装一帧逻辑绘制数据，包含震屏状态，不执行窗口呈现和调试自动操作。
    pub fn compose_frame(&mut self) -> (FrameDraw, Option<MaskTransitionDraw>) {
        self.frame_no += 1;
        if std::env::var_os("EDEN_TRACE").is_some() && self.frame_no % 300 == 0 {
            log::info!(
                "[trace] frame {} +{:.2}s phase={}", self.frame_no, self.start.elapsed()
                .as_secs_f32(), self.phase_variant()
            );
        }
        self.redraw_frame()
    }

    /// 由宿主管理页面生命周期，翻页时传入默认值。原生播放器保持默认值。
    pub fn set_display_text(&mut self, text: DisplayText) {
        if text != self.display_text {
            self.display_text = text;
            self.shake_snapshot = None;
        }
    }

    /// 重排当前画面，不推进脚本、调度器和光标动画。
    pub fn redraw_frame(&mut self) -> (FrameDraw, Option<MaskTransitionDraw>) {
        let vp = self.viewport();
        let (mut draw, mut mask_tr) = self.compose(&vp);
        let shaking = self.scene.borrow().shake.is_some();
        if !shaking {
            self.shake_snapshot = None;
        } else if self.shake_snapshot.is_none() {
            self.shake_snapshot = Some(ShakeSnapshot {
                draw: draw.clone(),
                mask: mask_tr.clone(),
            });
        }
        if let Some(snapshot) = &self.shake_snapshot {
            draw = snapshot.draw.clone();
            mask_tr = snapshot.mask.clone();
        }
        let (shx, shy, zoomed, zoom_amt) = self.scene.borrow().shake_visual();
        if zoomed {
            scale_frame_draw(&mut draw, mask_tr.as_mut(), zoom_amt, self.logical_w, self.logical_h);
        }
        if shx != 0.0 || shy != 0.0 {
            translate_frame_draw(&mut draw, mask_tr.as_mut(), shx, shy);
        }
        draw.rotation = self.scene.borrow().shake_rotation();
        (draw, mask_tr)
    }
    #[cfg(feature = "player")]
    pub fn render(&mut self) {
        let vp = self.viewport();
        let (draw, mask_tr) = self.compose_frame();
        let names: Vec<&str> = draw
            .sprites
            .iter()
            .chain(draw.sprites2.iter())
            .map(|s| s.image.as_str())
            .chain(draw.effects.iter().map(|effect| effect.image.as_str()))
            .chain(mask_tr.as_ref().map(|m| m.mask.as_str()))
            .collect();
        self.renderer.prefetch(self.resources.as_ref(), &names);
        let now = self.start.elapsed();
        let shot = self
            .shots
            .iter()
            .position(|(t, _)| *t <= now)
            .map(|i| self.shots.remove(i));
        if let Some((_, path)) = &shot {
            if let Err(e) = self
                .renderer
                .render_offscreen(
                    &vp,
                    &draw,
                    mask_tr.as_ref(),
                    &mut self.atlas,
                    self.resources.as_ref(),
                    path,
                )
            {
                log::error!("离屏截图失败: {e:?}");
            }
        }
        if let Some(every) = self.auto_advance_every {
            if now >= self.next_auto {
                self.next_auto = now + every;
                if matches!(
                    self.phase, Phase::Title { .. } | Phase::SaveLoad(_) |
                    Phase::Memories { .. } | Phase::CgGallery(_) | Phase::MusicMenu(_) | Phase::FlashbackMenu(_)
                ) {
                    self.input(InputEvent::Key {
                        key: InputKey::Enter,
                        state: ButtonState::Pressed,
                        repeat: false,
                    });
                } else if self.scene.borrow().movie.is_some() {
                    self.game_advance_click();
                } else {
                    let typing = {
                        let mut s = self.scene.borrow_mut();
                        match &mut s.message {
                            Some(m) if !m.done() => {
                                m.reveal_all();
                                true
                            }
                            _ => false,
                        }
                    };
                    if !typing {
                        if let Some(vm) = &mut self.vm {
                            vm.advance_input();
                        }
                    }
                }
            }
        }
        while self.rclicks_at.first().is_some_and(|t| *t <= now) {
            self.rclicks_at.remove(0);
            self.handle_action(Action::RightClick);
        }
        loop {
            let next_hover = self.hovers_at.first().map(|(t, _, _)| *t);
            let next_click = self.clicks_at.first().copied();
            match (next_hover, next_click) {
                (Some(h), Some(c)) if h <= c && h <= now => {
                    let (_, x, y) = self.hovers_at.remove(0);
                    self.input(InputEvent::PointerMoved { x, y });
                }
                (_, Some(c)) if c <= now => {
                    self.clicks_at.remove(0);
                    self.input(InputEvent::PointerButton {
                        button: PointerButton::Left,
                        state: ButtonState::Pressed,
                        click_count: 1,
                    });
                    self.input(InputEvent::PointerButton {
                        button: PointerButton::Left,
                        state: ButtonState::Released,
                        click_count: 1,
                    });
                }
                _ => break,
            }
        }
        if let Some((t, path)) = &self.save_at {
            if now >= *t {
                let path = path.clone();
                self.save_at = None;
                if let Err(e) = self.quick_save(&path) {
                    log::error!("EDEN_SAVE 快存失败: {e:?}");
                }
            }
        }
        if let Some(until) = self.exit_after {
            if now >= until {
                self.quit = true;
            }
        }
        if let Some(path) = std::env::var_os("EDEN_DUMP_ATLAS") {
            let (aw, ah) = self.atlas.atlas_dims();
            let data = self.atlas.atlas_data().to_vec();
            let path = std::path::PathBuf::from(path);
            let _ = std::fs::write(&path, encode_gray_png(&data, aw, ah));
            std::env::remove_var("EDEN_DUMP_ATLAS");
            log::info!("图集导出 → {}", path.display());
        }
        if let Err(e) = self
            .renderer
            .render(
                &vp,
                &draw,
                mask_tr.as_ref(),
                &mut self.atlas,
                self.resources.as_ref(),
            )
        {
            log::error!("渲染失败: {e:?}");
        }
    }
    fn compose_scene_layer(
        &mut self,
        vp: &Viewport,
        sprites: &mut Vec<SpriteDraw>,
        glyphs: &mut Vec<GlyphQuad>,
        panel_sprites2: &mut Vec<SpriteDraw>,
        panel_glyphs2: &mut Vec<GlyphQuad>,
        mask_tr: &mut Option<MaskTransitionDraw>,
        effects: &mut Vec<EffectSpriteDraw>,
        layer_movies: &mut Vec<(String, crate::video::MovieFrame)>,
        stage_fade: &mut Option<StageFade>,
        fg_rotation: &mut Option<(std::ops::Range<usize>, crate::stage_fx::FgRotation)>,
    ) {
        // 列表式回看叠在当前画面上，不回放旧画面，也不画消息框。
        let list_backlog = self.backlog.is_some() && self.backlog_layout().is_some();
        let scene = self
            .backlog
            .as_ref()
            .filter(|_| !list_backlog)
            .map(|view| view.scene().clone())
            .unwrap_or_else(|| self.scene.borrow().clone());
        let backlog_active = self.backlog.is_some() && !list_backlog;
        let panel_hidden = self.message_panel_hidden || list_backlog;
        let cur_stage = scene.stage_snapshot();
        if let (Some(prev), Some(tr)) = (&scene.prev_stage, &scene.active_tr) {
            let same_walk = scene.walk.is_some() && prev.bg == cur_stage.bg;
            let start = sprites.len();
            self.push_stage_layers(prev, 1.0, sprites, layer_movies, false, same_walk.then_some(&scene));
            let split = sprites.len();
            let range = self.push_stage_layers(&cur_stage, 1.0, sprites, layer_movies, false, Some(&scene));
            *fg_rotation = scene.rotation.clone().map(|r| (range, r));
            *stage_fade = Some(StageFade {
                old: start..split,
                new: split..sprites.len(),
                kind: tr.spec.kind,
                progress: (u64::from(tr.t) * u64::from(tr.speed) / 10) as u32,
            });
            if matches!(tr.spec.kind, 1 | 18) {
                *mask_tr = tr.spec.mask.clone().map(|mask| MaskTransitionDraw {
                    mask, rect: [0.0, 0.0, self.logical_w, self.logical_h],
                });
            }
        } else {
            let range = self.push_stage_layers(
                &cur_stage,
                1.0,
                sprites,
                layer_movies,
                scene.active_tr.is_none(),
                Some(&scene),
            );
            *fg_rotation = scene.rotation.clone().map(|r| (range, r));
        }
        if let Some(effect) = &scene.cross_fade {
            for (image, alpha) in effect.layers() {
                let Some(image) = image.filter(|_| alpha > 0.0) else { continue };
                sprites.push(self.bg_sprite_alpha(&crate::scene::BgSlot {
                    name: image.to_owned(), win_x: 0, win_y: 0,
                }, alpha));
            }
        }
        self.push_frame_layers(&scene, sprites);
        if scene.movie.is_some() {
            sprites.push(SpriteDraw::full_sized("BLACK.png", self.logical_w, self.logical_h));
        } else {
            let family = self.ui_family();
            let hd = family == UiFamily::Hd;
            let panel1_name = scene
                .panel_override
                .as_deref()
                .unwrap_or_else(|| panel_asset(1));
            // 标准界面固定 183；HD 与 800x600 的消息窗按图高贴底。
            let panel1_h = if family != UiFamily::Standard {
                self.resources
                    .request_image(panel1_name)
                    .ready()
                    .map(|i| i.logical_h)
                    .unwrap_or(if hd { 264.0 } else { 183.0 })
            } else {
                183.0
            };
            let panel1_rect = if family != UiFamily::Standard {
                [0.0, self.logical_h - panel1_h, self.logical_w, panel1_h]
            } else {
                panel_rect_for_mode(1)
            };
            let font_size = if hd { 24.0 } else { 22.0 };
            let ruby_size = if hd { 11.0 } else { 10.0 };
            if let Some(panel_tr) = &scene.panel_tr {
                if !panel_hidden || backlog_active {
                    let alpha = scene.panel_alpha();
                    let awaiting = !backlog_active
                        && self
                            .vm
                            .as_ref()
                            .is_some_and(|vm| {
                                matches!(vm.state(), RunState::AwaitInput)
                            });
                    push_panel_layer_ex(
                        &mut self.atlas,
                        self.resources.as_ref(),
                        self.frame_no,
                        vp,
                        sprites,
                        glyphs,
                        &self.display_text,
                        scene.message.as_ref(),
                        panel_tr.from,
                        panel1_name,
                        panel1_rect,
                        family,
                        font_size,
                        ruby_size,
                        1.0 - alpha,
                        awaiting,
                    );
                    push_panel_layer_ex(
                        &mut self.atlas,
                        self.resources.as_ref(),
                        self.frame_no,
                        vp,
                        panel_sprites2,
                        panel_glyphs2,
                        &self.display_text,
                        scene.message.as_ref(),
                        panel_tr.to,
                        panel1_name,
                        panel1_rect,
                        family,
                        font_size,
                        ruby_size,
                        alpha,
                        awaiting,
                    );
                }
            } else {
                let (
                    panel_img,
                    panel_rect,
                    msg_box,
                    name_box,
                ): (&str, [f32; 4], &TextBox, Option<&TextBox>) = match scene.panel_mode
                {
                    1 => {
                        if hd {
                            (panel1_name, panel1_rect, &MSG_BOX_HD, Some(&NAME_BOX_HD))
                        } else {
                            (panel1_name, panel1_rect, &MSG_BOX_PANEL1, Some(&NAME_BOX_PANEL1))
                        }
                    }
                    2 => {
                        if family != UiFamily::Standard {
                            (
                                panel_asset(2),
                                [0.0, 0.0, self.logical_w, self.logical_h],
                                &MSG_BOX_HD_FULL,
                                Some(&NAME_BOX_HD_FULL),
                            )
                        } else {
                            (
                                panel_asset(2),
                                panel_rect_for_mode(2),
                                &MSG_BOX_FULL,
                                Some(&NAME_BOX_FULL),
                            )
                        }
                    }
                    3 => (panel_asset_for(family, 3), [0.0, self.logical_h - 75.0, self.logical_w, 75.0], &MSG_BOX_BAR, Some(&NAME_BOX_BAR)),
                    5 => (panel_asset_for(family, 5), [0.0, self.logical_h - 75.0, self.logical_w, 75.0], &MSG_BOX_BAR, Some(&NAME_BOX_BAR)),
                    4 => (panel_asset(4), [0.0, 0.0, self.logical_w, self.logical_h], if hd { &MSG_BOX_HD_FULL } else { &MSG_BOX_FULL2 }, None),
                    6 => (panel_asset_for(family, 6), [0.0, self.logical_h - 75.0, self.logical_w, 75.0], &MSG_BOX_BAR, Some(&NAME_BOX_BAR)),
                    _ => ("", [0.0; 4], &MSG_BOX_PANEL1, None),
                };
                let classic = (family == UiFamily::Classic)
                    .then(|| classic_message_boxes(scene.panel_mode, panel1_h));
                let (msg_box, name_box) = match &classic {
                    Some((body, name)) => (body, name.as_ref()),
                    None => (msg_box, name_box),
                };
                if panel_text_visible(scene.panel_mode) && !panel_img.is_empty()
                    && (!panel_hidden || backlog_active)
                {
                    sprites
                        .push(SpriteDraw {
                            image: panel_img.into(),
                            rect: panel_rect,
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: [1.0; 4],
                        });
                }
                if panel_text_visible(scene.panel_mode)
                    && (!panel_hidden || backlog_active)
                {
                    if let Some(msg) = &scene.message {
                        let display = &self.display_text;
                        let name = display.name(msg, scene.panel_mode);
                        if let (Some(box_), Some(shown)) = (name_box, name.as_deref()) {
                            glyphs
                                .extend(
                                    layout_inner(
                                            &mut self.atlas,
                                            vp,
                                            shown,
                                            box_,
                                            font_size,
                                            ruby_size,
                                            [1.0, 1.0, 1.0, 1.0],
                                            hd, 0, None, false, display.speaker.is_some(),
                                        )
                                        .quads,
                                );
                        }
                        let first_line = usize::from(
                            !hd && name.is_some() && scene.panel_mode == 1,
                        );
                        let body = layout_inner(
                            &mut self.atlas,
                            vp,
                            display.body.as_deref().unwrap_or(&msg.body),
                            msg_box,
                            font_size,
                            ruby_size,
                            [1.0, 1.0, 1.0, 1.0],
                            true,
                            first_line,
                            display.body.is_none().then_some(msg.revealed),
                            true,
                            display.body.is_some(),
                        );
                        glyphs.extend(body.quads);
                        let awaiting = !backlog_active
                            && self
                                .vm
                                .as_ref()
                                .is_some_and(|vm| {
                                    matches!(vm.state(), RunState::AwaitInput)
                                });
                        if msg.done() && awaiting {
                            if let Some((pen_x, line_top)) = body.cursor {
                                const CURSOR_FRAME: f32 = 22.0;
                                let strip = if (scene.panel_mode == 2
                                    || scene.panel_mode == 4) && !msg.is_read
                                {
                                    "pauseAnimeNextPage.png"
                                } else {
                                    "pauseAnime.png"
                                };
                                let strip_w = self
                                    .resources
                                    .request_image(strip)
                                    .ready()
                                    .map(|image| image.logical_w)
                                    .unwrap_or(264.0);
                                let frames = (strip_w / CURSOR_FRAME).max(1.0) as u64;
                                let x = ((pen_x + 5.0) as i32 & !1) as f32;
                                let y = line_top + 31.0 - CURSOR_FRAME + 2.0;
                                let f = ((self.frame_no / 10) % frames) as f32;
                                sprites
                                    .push(SpriteDraw {
                                        image: strip.into(),
                                        rect: [x, y, CURSOR_FRAME, CURSOR_FRAME],
                                        uv: [
                                            f * CURSOR_FRAME / strip_w,
                                            0.0,
                                            CURSOR_FRAME / strip_w,
                                            1.0,
                                        ],
                                        color: [1.0; 4],
                                    });
                            }
                        }
                    }
                }
            }
            if self.backlog.is_none() {
                if let Some(RunState::AwaitSelect { choices }) = self.vm.as_ref().map(|v| v.state()) {
                    let choices = choices.clone();
                    let has_focus = self.resources.request_image("SelectFocus.png").ready().is_some();
                    let has_blur = self.resources.request_image("SelectBLur.png").ready().is_some();
                    for (idx, ch) in choices.iter().enumerate() {
                        let rect = select_choice_rect(self.logical_w, self.logical_h, choices.len(), idx);
                        let hovered = self.select_hover == Some(idx);
                        let bg_img = if hovered {
                            if has_focus { "SelectFocus.png" } else { "~select-hover" }
                        } else if has_blur {
                            "SelectBLur.png"
                        } else {
                            "~select-bg"
                        };
                        panel_sprites2.push(SpriteDraw {
                            image: bg_img.into(),
                            rect: [rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1]],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: [1.0; 4],
                        });
                        let translated = self.display_text.choices.get(idx).and_then(Option::as_deref);
                        let label = translated.unwrap_or(&ch.text);
                        let text_w = label.chars().count() as f32 * 24.0;
                        let tx = rect[0] + ((rect[2] - rect[0]) - text_w).max(24.0) * 0.5;
                        let ty = rect[1] + 6.0;
                        let out = layout_inner(
                            &mut self.atlas,
                            vp,
                            label,
                            &TextBox {
                                ox: 0.0,
                                oy: 0.0,
                                rect: [tx, ty, rect[2] - 12.0, rect[3]],
                            },
                            24.0,
                            8.0,
                            [1.0, 1.0, 1.0, 1.0],
                            true,
                            0,
                            None,
                            true,
                            translated.is_some(),
                        );
                        panel_glyphs2.extend(out.quads);
                    }
                }
            }
        }
        if let Some(firefly) = &scene.firefly {
            for particle in &firefly.particles {
                let alpha = particle.alpha as u32 * firefly.alpha as u32 / 255;
                if alpha == 0 {
                    continue;
                }
                effects
                    .push(EffectSpriteDraw {
                        image: firefly.image_name(particle.texture),
                        x: particle.x,
                        y: particle.y,
                        alpha: alpha as u16,
                    });
            }
        }
        for snow in [&scene.snow, &scene.effect_snow].into_iter().flatten() {
            for p in &snow.particles {
                if snow.alpha == 0 {
                    continue;
                }
                effects.push(EffectSpriteDraw {
                    image: crate::scene::SNOW_IMAGES[p.texture % 3].to_string(),
                    x: p.x,
                    y: p.y,
                    alpha: snow.alpha,
                });
            }
        }
        if let Some(snow2) = &scene.snow2 {
            self.push_snow2(snow2, effects);
        }
        // `.cutin` 图层 z=80100，比选项和消息窗都高。
        if let Some(name) = &scene.cutin.shown {
            if let Some(sprite) = self.natural_sprite(name, 0.0, 0.0) {
                panel_sprites2.push(sprite);
            }
        }
    }
    /// 按图片自身的逻辑尺寸放在 (x, y)；图片还没读好就不画。
    fn natural_sprite(&self, image: &str, x: f32, y: f32) -> Option<SpriteDraw> {
        let img = self.resources.request_image(image).ready()?;
        Some(SpriteDraw {
            image: image.to_owned(),
            rect: [x, y, img.logical_w, img.logical_h],
            uv: [0.0, 0.0, 1.0, 1.0],
            color: [1.0; 4],
        })
    }
    /// `.frame` 帧图（画在前景之上、消息窗之下）、取景框计时 HUD，以及 `.effect Cutin` 的滑入图。
    fn push_frame_layers(&self, scene: &crate::scene::Scene, sprites: &mut Vec<SpriteDraw>) {
        use crate::stage_fx::*;
        if let Some(cutin) = &scene.effect_cutin {
            sprites.push(SpriteDraw {
                image: cutin.image.clone(),
                rect: [cutin.x as f32, cutin.y as f32, cutin.w as f32, cutin.h as f32],
                uv: [0.0, 0.0, 1.0, 1.0],
                color: [1.0; 4],
            });
        }
        if let Some(rain) = &scene.rain {
            let [r, g, b] = RAIN_COLOR;
            for drop in rain.drops.iter().filter(|d| d.alpha > 0) {
                let color = [r, g, b, drop.alpha as f32 / 255.0];
                sprites.extend(drop.runs().map(|[x, y, len]| SpriteDraw {
                    image: "~white".into(),
                    rect: [x as f32, y as f32, 1.0, len as f32],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color,
                }));
            }
        }
        let Some(frame) = &scene.frame else { return };
        sprites.extend(self.natural_sprite(frame, 0.0, 0.0));
        if frame != FINDER_FRAME {
            return;
        }
        let [cw, ch] = FINDER_DIGIT_CELL;
        let rows = self
            .resources
            .request_image(FINDER_DIGITS)
            .ready()
            .map_or(11.0, |img| (img.logical_h / ch).max(1.0));
        for (digit, (x, y)) in scene.finder.digits().into_iter().zip(FINDER_DIGIT_POS) {
            let v0 = digit as f32 / rows;
            sprites.push(SpriteDraw {
                image: FINDER_DIGITS.into(),
                rect: [x, y, cw, ch],
                uv: [0.0, v0, 1.0, 1.0 / rows],
                color: [1.0; 4],
            });
        }
        let [bx, by, bw, bh] = FINDER_BATTERY_RECT;
        sprites.push(SpriteDraw {
            image: scene.finder.battery().into(),
            rect: [bx, by, bw, bh],
            uv: [0.0, 0.0, 1.0, 1.0],
            color: [1.0; 4],
        });
    }
    fn push_snow2(&self, snow2: &crate::stage_fx::Snow2Effect, effects: &mut Vec<EffectSpriteDraw>) {
        let (w, h) = (self.logical_w.round() as i32, self.logical_h.round() as i32);
        let sizes: Vec<(i32, i32)> = (0..3u8)
            .map(|tier| {
                self.resources
                    .request_image(&snow2.image(tier))
                    .ready()
                    .map_or((0, 0), |img| (img.logical_w.round() as i32, img.logical_h.round() as i32))
            })
            .collect();
        let mut push = |tier: u8, x: i32, y: i32, alpha: i32| {
            if alpha <= 0 {
                return;
            }
            let (tw, th) = sizes[tier.min(2) as usize];
            let (x, y) = if snow2.mirrored { (w - tw - x, h - th - y) } else { (x, y) };
            effects.push(EffectSpriteDraw {
                image: snow2.image(tier),
                x,
                y,
                alpha: alpha.min(255) as u16,
            });
        };
        if snow2.trails {
            for &(tier, x, y, alpha) in &snow2.stamps {
                push(tier, x, y, alpha);
            }
        } else {
            let global = snow2.alpha.clamp(0, 256);
            for p in snow2.particles.iter().filter(|p| p.alive) {
                push(p.tier, p.x, p.y, p.alpha * global / 256);
            }
        }
    }
    fn compose(&mut self, vp: &Viewport) -> (FrameDraw, Option<MaskTransitionDraw>) {
        let mut sprites: Vec<SpriteDraw> = Vec::new();
        let mut glyphs: Vec<GlyphQuad> = Vec::new();
        let mut sprites2: Vec<SpriteDraw> = Vec::new();
        let mut glyphs2: Vec<GlyphQuad> = Vec::new();
        let mut effects: Vec<EffectSpriteDraw> = Vec::new();
        let mut stage_fade = None;
        let mut fg_rotation = None;
        let mut layer_movies: Vec<(String, crate::video::MovieFrame)> = Vec::new();
        let mut mask_tr: Option<MaskTransitionDraw> = None;
        let under = match &self.phase {
            Phase::SaveLoad(menu) => Some(menu.from_game),
            Phase::Config(_, prev) => Some(matches!(** prev, Phase::Game)),
            _ => None,
        };
        match under {
            Some(true) => {
                self.compose_scene_layer(
                    vp,
                    &mut sprites,
                    &mut glyphs,
                    &mut sprites2,
                    &mut glyphs2,
                    &mut mask_tr,
                    &mut effects,
                    &mut layer_movies,
                    &mut stage_fade,
                    &mut fg_rotation,
                )
            }
            Some(false) => {
                let assets = self.resolve_title_assets();
                sprites
                    .push(SpriteDraw {
                        image: assets.base.unwrap_or_else(|| "~host-panel".into()),
                        rect: [0.0, 0.0, self.logical_w, self.logical_h],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: [1.0; 4],
                    });
            }
            None => {}
        }
        // 下面画的宿主回退界面按 1024x640 排版，小画布上画完再整体缩放；底层剧情不动。
        let stage = self.fallback_stage();
        let drawn = (sprites.len(), sprites2.len(), glyphs.len(), glyphs2.len());
        let hd_ui = self.is_hd_ui();
        let title_assets = self.resolve_title_assets();
        let memories_assets = self.resolve_memories_assets();
        let config_layout = self.resolve_config_layout();
        let cfg_rows = (config_layout == Some(crate::config::ConfigLayout::Subdir) && matches!(self.phase, Phase::Config(..)))
            .then(|| self.subdir_config_rows())
            .flatten();
        let flat_voices = config_layout
            .filter(|&l| l != crate::config::ConfigLayout::Subdir && matches!(self.phase, Phase::Config(..)))
            .and_then(|l| self.flat_voice_rows(l));
        let voice_keys = Rc::clone(&self.voice_keys);
        let (lw, lh) = match stage {
            Some(stage) => (stage.w, stage.h),
            None => (self.logical_w, self.logical_h),
        };
        let (gm_dx, gm_dy) = self.game_menu_offset();
        let is_chinese = self.native_vfs.as_ref().is_some_and(|v| v.is_chinese());
        let mem_unlocked = self.memories_unlocked();
        let has_fb = self.has_flashbacks();
        let edition_lines = matches!(self.phase, Phase::Config(..)) && self.has_edition_lines();
        match &mut self.phase {
            Phase::Title { selection, hover } => {
                let alpha = (self.title_fade as f32 / 255.0).clamp(0.0, 1.0);
                let item = *hover;
                let fallback = title_assets.base.is_none();
                #[cfg(feature = "player")]
                {
                    let mut prefetch_names: Vec<&str> = Vec::new();
                    if let Some(base) = title_assets.base.as_deref() {
                        prefetch_names.push(base);
                    }
                    if item.is_some() {
                        if let Some(over) = title_assets.over.as_deref() {
                            prefetch_names.push(over);
                        }
                    }
                    if !prefetch_names.is_empty() {
                        self.renderer.prefetch(self.resources.as_ref(), &prefetch_names);
                    }
                }
                let base_name = title_assets
                    .base
                    .clone()
                    .unwrap_or_else(|| "~host-panel".into());
                sprites
                    .push(SpriteDraw {
                        image: base_name,
                        rect: [0.0, 0.0, lw, lh],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: [alpha, alpha, alpha, alpha],
                    });
                let hits = title_assets.hits;
                if let Some(i) = item {
                    let r = hits[i];
                    if let Some(over_name) = title_assets.over.as_deref().filter(|_| !fallback && r[2] > r[0]) {
                        sprites
                            .push(SpriteDraw {
                                image: over_name.into(),
                                rect: [r[0], r[1], r[2] - r[0], r[3] - r[1]],
                                uv: [
                                    r[0] / lw,
                                    r[1] / lh,
                                    (r[2] - r[0]) / lw,
                                    (r[3] - r[1]) / lh,
                                ],
                                color: [alpha, alpha, alpha, alpha],
                            });
                    } else if r[2] > r[0] {
                        sprites.push(SpriteDraw {
                            image: "~select-hover".into(),
                            rect: [r[0], r[1], r[2] - r[0], r[3] - r[1]],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: [1.0, 1.0, 1.0, 0.35 * alpha],
                        });
                    }
                }
                if fallback {
                    let labels = if is_chinese {
                        ["开始游戏", "读取存档", "设置", "鉴赏", "", "退出"]
                    } else {
                        ["はじめから", "ロード", "設定", "おまけ", "", "終了"]
                    };
                    for (i, label) in labels.into_iter().enumerate() {
                        if label.is_empty() || hits[i][2] <= hits[i][0] { continue; }
                        let enabled = i != 3 || mem_unlocked;
                        menu_button(&mut self.atlas, vp, &mut sprites, &mut glyphs,
                            hits[i], label, item.unwrap_or(*selection) == i && enabled,
                            if enabled { alpha } else { alpha * 0.45 });
                    }
                }
            }
            Phase::SaveLoad(menu) if menu.subdir => {
                use crate::saveload::subdir as sd;
                let a = menu.alpha();
                let ac = [a; 4];
                let m = if menu.mode == 0 { "save" } else { "load" };
                let load = menu.mode != 0;
                let hover = self.cursor.map_or(0, |(x, y)| sd::hit(load, menu.confirm.is_some(), x, y));
                for name in [format!("saveload/{m}DefaultBackground.png"), format!("saveload/{m}Screen.png"), format!("saveload/{m}Text.png")] {
                    sprites2.push(SpriteDraw { image: name, rect: [0.0, 0.0, lw, lh], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                }
                let text_over = format!("saveload/{m}TextOver.png");
                // 当前页与悬停的页码、翻页按钮取 *TextOver 的同位置。
                let mut lit: Vec<[f32; 4]> = vec![sd::page_rect(menu.page)];
                match hover {
                    2 => lit.push(sd::PREV),
                    3 => lit.push(sd::NEXT),
                    4 => lit.push(sd::RETURN),
                    c @ 40..=59 => lit.push(sd::page_rect(usize::from(c - 40))),
                    _ => {}
                }
                for r in lit {
                    sprites2.push(sheet_part(&text_over, r, lw, lh, a));
                }
                if load {
                    let (label, label_over) = if menu.page == sd::QUICK_PAGE {
                        ("saveload/loadQuick.png", "saveload/loadQuickOver.png")
                    } else {
                        ("saveload/loadUser.png", "saveload/loadUserOver.png")
                    };
                    let label = if hover == 60 { label_over } else { label };
                    if let Some(img) = self.resources.request_image(label).ready() {
                        let (w, h) = img.logical_size();
                        sprites2.push(SpriteDraw { image: label.into(), rect: [sd::LABEL_POS[0], sd::LABEL_POS[1], w, h], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                    }
                    if (120..125).contains(&hover) {
                        if let Some(img) = self.resources.request_image("saveload/loadAutoOver.png").ready() {
                            let (w, h) = img.logical_size();
                            sprites2.push(SpriteDraw { image: "saveload/loadAutoOver.png".into(), rect: [sd::AUTO_LABEL_POS[0], sd::AUTO_LABEL_POS[1], w, h], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                        }
                    }
                }
                let page_img = format!("saveload/page{:02}.png", menu.page + 1);
                if let Some(img) = self.resources.request_image(&page_img).ready() {
                    let (w, h) = img.logical_size();
                    sprites2.push(SpriteDraw { image: page_img, rect: [sd::PAGE_IMAGE_POS[0], sd::PAGE_IMAGE_POS[1], w, h], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                }
                sprites2.push(SpriteDraw {
                    image: "saveload/thumbAreaBase.png".into(),
                    rect: [0.0, sd::THUMB_AREA_Y, lw, 200.0],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color: ac,
                });
                if load {
                    sprites2.push(SpriteDraw { image: "saveload/loadAthumbBase.png".into(), rect: [0.0, 0.0, lw, lh], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                }
                let item_over = format!("saveload/{m}ItemOver.png");
                let slot_text = |atlas: &mut GlyphAtlas, glyphs: &mut Vec<GlyphQuad>, slot: &crate::saveload::SaveSlot, r: [f32; 4], size: f32| {
                    let mut text = slot.timestamp.clone();
                    if !slot.comment.is_empty() {
                        if !text.is_empty() { text.push_str("\\n"); }
                        text.push_str(&slot.comment);
                    }
                    let quads = layout_ex(atlas, vp, &text, &TextBox { ox: 0.0, oy: 0.0, rect: r }, size, 4.0, [0.15, 0.15, 0.2, a], false, 0, None).quads;
                    glyphs.extend(quads);
                };
                for (i, slot) in menu.slots.iter().enumerate() {
                    let r = sd::slot_rect(i);
                    if slot.exists {
                        sprites2.push(SpriteDraw { image: slot.thumb.to_string_lossy().into_owned(), rect: [r[0] + sd::THUMB_OFF[0], r[1] + sd::THUMB_OFF[1], sd::THUMB_W, sd::THUMB_H], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                        slot_text(&mut self.atlas, &mut glyphs2, slot, [r[0] + sd::TEXT_OFF[0], r[1] + sd::TEXT_OFF[1], r[2] - 6.0, r[3]], 15.0);
                    }
                    if hover == 100 + i as u8 || menu.selection == i as i32 {
                        sprites2.push(sheet_part(&item_over, r, lw, lh, a));
                    }
                }
                if load {
                    for (i, (_, slot)) in menu.autos.iter().enumerate() {
                        let r = sd::auto_rect(i);
                        sprites2.push(SpriteDraw { image: slot.thumb.to_string_lossy().into_owned(), rect: [r[0] + sd::AUTO_THUMB_OFF[0], r[1] + sd::AUTO_THUMB_OFF[1], sd::AUTO_THUMB_W, sd::AUTO_THUMB_H], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                        slot_text(&mut self.atlas, &mut glyphs2, slot, [r[0] + sd::AUTO_TEXT_OFF[0], r[1] + sd::AUTO_TEXT_OFF[1], r[2] - 4.0, r[3]], 13.0);
                        if hover == 120 + i as u8 {
                            sprites2.push(sheet_part("saveload/loadItemOver.png", r, lw, lh, a));
                        }
                    }
                }
                if let Some((kind, _)) = menu.confirm {
                    push_dyn_dialog(&mut sprites2, kind, hover, lw, lh, a);
                }
            }
            Phase::SaveLoad(menu) if menu_asset_missing(&*self.resources, save_load_base(menu)) => {
                let a = menu.alpha();
                let ac = [a; 4];
                sprites2.push(menu_rect([0.0, 0.0, lw, lh], "~host-panel", a));
                let labels = if is_chinese {
                    ["保存", "读档", "空存档", "上一页", "下一页", "返回", "删除"]
                } else {
                    ["セーブ", "ロード", "空き", "前へ", "次へ", "戻る", "削除"]
                };
                let title = format!("{}  ·  {}/10", labels[usize::from(menu.mode != 0)], menu.page + 1);
                menu_label(&mut self.atlas, vp, &mut glyphs2, [65.0, 10.0, lw, 43.0], &title, a);
                for (i, slot) in menu.slots.iter().enumerate() {
                    let mut rect = crate::saveload::slot_rects(menu.family)[i];
                    if menu.family == UiFamily::Standard { rect[1] -= 21.0; rect[3] -= 21.0; }
                    let label = format!("{:02}  {}", menu.page * 10 + i + 1,
                        if slot.exists { &slot.comment } else { labels[2] });
                    menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2,
                        rect, if slot.exists { "" } else { &label }, menu.selection == i as i32, a);
                    if slot.exists {
                        let text_rect = [rect[0], rect[1], rect[2] - 148.0, rect[3]];
                        menu_label(&mut self.atlas, vp, &mut glyphs2, text_rect, &label, a);
                        sprites2.push(SpriteDraw {
                            image: slot.thumb.to_string_lossy().into_owned(),
                            rect: [rect[2] - 142.0, rect[1] + 8.0, 128.0, 80.0],
                            uv: [0.0, 0.0, 1.0, 1.0], color: ac,
                        });
                    }
                }
                let controls = if menu.family != UiFamily::Standard {
                    crate::saveload::sheet_geometry(menu.family).controls
                } else {
                    [[532.0, 580.0, 662.0, 612.0], [662.0, 580.0, 800.0, 612.0], [800.0, 580.0, 894.0, 612.0]]
                };
                for (rect, label) in controls.into_iter().zip(&labels[3..6]) {
                    menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2, rect, label, false, a);
                }
                if menu.selection >= 0 && menu.slots[menu.selection as usize].exists {
                    menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2,
                        crate::saveload::delete_btn_rect(menu.family), labels[6], false, a);
                }
            }
            Phase::SaveLoad(menu) => {
                let a = menu.alpha();
                let ac = [a; 4];
                let slot_rects = crate::saveload::slot_rects(menu.family);
                let sheet = crate::saveload::sheet_geometry(menu.family);
                if menu.family != UiFamily::Standard {
                    if let Some(stage) = stage {
                        sprites2.push(SpriteDraw {
                            image: "~host-panel".into(),
                            rect: stage.canvas_rect(),
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: [0.0, 0.0, 0.0, a],
                        });
                    }
                    sprites2.push(SpriteDraw {
                        image: save_load_base(menu).into(),
                        rect: [0.0, 0.0, lw, lh],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: ac,
                    });
                    let title_img = if menu.mode == 0 { "saveloadSave.png" } else { "saveloadLoad.png" };
                    sprites2.push(SpriteDraw {
                        image: title_img.into(),
                        rect: sheet.title,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: ac,
                    });
                } else {
                    sprites2
                        .push(SpriteDraw {
                            image: save_load_base(menu).into(),
                            rect: [0.0, 0.0, lw, lh],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                }
                for (i, s) in menu.slots.iter().enumerate() {
                    let r = slot_rects[i];
                    let img = if s.exists {
                        s.thumb.to_string_lossy().into_owned()
                    } else {
                        "notsaved.png".into()
                    };
                    sprites2
                        .push(SpriteDraw {
                            image: img,
                            rect: [r[0] + 10.0, r[1] + 8.0, 128.0, 80.0],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                    if !s.exists {
                        continue;
                    }
                    let abs = (menu.page * 10 + i) as i32;
                    let red = abs == menu.oldest || abs == menu.newest;
                    let color = if red {
                        [1.0, 0.0, 0.0, a]
                    } else {
                        [0.0, 0.0, 0.0, a]
                    };
                    let mut text = s.timestamp.clone();
                    if !s.comment.is_empty() {
                        // 排版只认转义写法，真换行符会画成缺字框。
                        text.push_str("\\n");
                        text.push_str(&s.comment);
                    }
                    let quads = layout_ex(
                            &mut self.atlas,
                            vp,
                            &text,
                            &TextBox {
                                ox: 0.0,
                                oy: 0.0,
                                rect: [r[0] + 150.0, r[1] + 4.0, r[2] - 4.0, r[3]],
                            },
                            19.0,
                            8.0,
                            color,
                            false,
                            0,
                            None,
                        )
                        .quads;
                    glyphs2.extend(quads);
                }
                if menu.selection >= 0 {
                    let r = slot_rects[menu.selection as usize];
                    sprites2
                        .push(SpriteDraw {
                            image: "saveloadSelect.png".into(),
                            rect: [r[0], r[1], 344.0, 98.0],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                    if menu.slots.get(menu.selection as usize).is_some_and(|s| s.exists) {
                        let dr = crate::saveload::delete_btn_rect(menu.family);
                        let (pad, size) = if menu.family == UiFamily::Classic {
                            (16.0, 15.0)
                        } else {
                            (10.0, 20.0)
                        };
                        sprites2.push(SpriteDraw {
                            image: "~host-panel".into(),
                            rect: [dr[0], dr[1], dr[2] - dr[0], dr[3] - dr[1]],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: [0.75 * a, 0.2 * a, 0.2 * a, 0.9 * a],
                        });
                        // 800x600 的按钮只放得下两个汉字。
                        let label = match (is_chinese, menu.family) {
                            (false, _) => "Delete",
                            (true, UiFamily::Classic) => "删除",
                            (true, _) => "删除存档",
                        };
                        let quads = layout_ex(
                            &mut self.atlas,
                            vp,
                            label,
                            &TextBox { ox: 0.0, oy: 0.0, rect: [dr[0] + pad, dr[1] + 6.0, dr[2], dr[3]] },
                            size,
                            6.0,
                            [1.0, 1.0, 1.0, a],
                            true,
                            0,
                            None,
                        ).quads;
                        glyphs2.extend(quads);
                    }
                }
                if menu.family != UiFamily::Standard {
                    if menu.page <= 9 {
                        let name = format!("saveload_Page{}.png", menu.page);
                        let mut rect = sheet.page;
                        // 800x600 的页码图按原尺寸画（第 0 页是较宽的快速存档图）。
                        if menu.family == UiFamily::Classic {
                            if let Some(image) = self.resources.request_image(&name).ready() {
                                (rect[2], rect[3]) = image.logical_size();
                            }
                        }
                        sprites2.push(SpriteDraw {
                            image: name,
                            rect,
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                    }
                    sprites2.push(SpriteDraw {
                        image: "saveloadButtons.png".into(),
                        rect: sheet.buttons,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: ac,
                    });
                } else {
                    if menu.page <= 9 {
                        let tab = format!("slpage0{}.png", menu.page);
                        let (tw, u0) = if menu.mode == 0 {
                            (78.0, 42.0 / 120.0)
                        } else {
                            (120.0, 0.0)
                        };
                        sprites2
                            .push(SpriteDraw {
                                image: tab,
                                rect: [crate::saveload::tab_x(menu.mode), 580.0, tw, 40.0],
                                uv: [u0, 0.0, tw / 120.0, 1.0],
                                color: ac,
                            });
                    }
                    let left_on = menu.can_turn(-1);
                    let right_on = menu.can_turn(1);
                    let seg = |x0: f32, x1: f32| SpriteDraw {
                        image: "slmenu0.png".into(),
                        rect: [512.0 + x0, 579.0, x1 - x0, 61.0],
                        uv: [x0 / 512.0, 0.0, (x1 - x0) / 512.0, 1.0],
                        color: ac,
                    };
                    if left_on {
                        sprites2.push(seg(0.0, 128.0));
                    }
                    sprites2.push(seg(128.0, 176.0));
                    if right_on {
                        sprites2.push(seg(176.0, 280.0));
                    }
                    sprites2.push(seg(280.0, 512.0));
                }
            }
            Phase::Memories { hover } => {
                let fallback = memories_assets.base.is_none();
                sprites
                    .push(SpriteDraw {
                        image: memories_assets
                            .base
                            .clone()
                            .unwrap_or_else(|| "~host-panel".into()),
                        rect: [0.0, 0.0, lw, lh],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: [1.0; 4],
                    });
                if let Some(ui_layer) = memories_assets.ui_layer.clone() {
                    sprites.push(SpriteDraw {
                        image: ui_layer,
                        rect: [0.0, 0.0, lw, lh],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: [1.0; 4],
                    });
                }
                let hits = if memories_assets.subdir {
                    MEMORIES_HIT_SUBDIR
                } else if hd_ui {
                    MEMORIES_HIT_HD
                } else {
                    MEMORIES_HIT
                };
                if fallback {
                    let labels = if is_chinese {
                        ["CG 鉴赏", "影片鉴赏", "音乐鉴赏", "场景回想", "返回"]
                    } else {
                        ["CG", "ムービー", "音楽", "回想", "戻る"]
                    };
                    for (i, label) in labels.into_iter().enumerate() {
                        let enabled = i != 3 || has_fb;
                        let r = hits[i];
                        menu_button(
                            &mut self.atlas,
                            vp,
                            &mut sprites,
                            &mut glyphs,
                            r,
                            label,
                            *hover == Some(i) && enabled,
                            if enabled { 1.0 } else { 0.4 },
                        );
                    }
                } else {
                    for &i in hover.iter() {
                        if i == 3 && !has_fb {
                            continue;
                        }
                        let r = hits[i];
                        if let Some(over_img) = memories_assets.over.as_deref() {
                            sprites
                                .push(SpriteDraw {
                                    image: over_img.into(),
                                    rect: [r[0], r[1], r[2] - r[0], r[3] - r[1]],
                                    uv: [
                                        r[0] / lw,
                                        r[1] / lh,
                                        (r[2] - r[0]) / lw,
                                        (r[3] - r[1]) / lh,
                                    ],
                                    color: [1.0; 4],
                                });
                        } else {
                            sprites.push(SpriteDraw {
                                image: "~select-hover".into(),
                                rect: [r[0], r[1], r[2] - r[0], r[3] - r[1]],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: [1.0, 1.0, 1.0, 0.35],
                            });
                        }
                    }
                }
            }
            Phase::FlashbackMenu(fb) if !fb.board.is_empty() => {
                let a = fb.alpha();
                sprites.push(SpriteDraw {
                    image: "memories/recall/recall.png".into(),
                    rect: [0.0, 0.0, lw, lh],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color: [a; 4],
                });
                let hover = fb.hover.map(|i| fb.board.get(i).map_or(fb.board_exit, |(r, _)| *r));
                if let Some(r) = hover {
                    sprites.push(sheet_part("memories/recall/recallOver.png", r, lw, lh, a));
                }
            }
            Phase::FlashbackMenu(fb) => {
                let a = fb.alpha();
                let bg = ["flash0.png", "memories\\recall\\recall.png", "memories.png"]
                    .into_iter()
                    .find(|name| !menu_asset_missing(&*self.resources, name))
                    .unwrap_or("~host-panel");
                sprites.push(SpriteDraw {
                    image: bg.into(),
                    rect: [0.0, 0.0, lw, lh],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color: [a, a, a, a],
                });
                sprites2.push(menu_rect([0.0, 0.0, lw, lh], "~host-panel", a * 0.72));
                let title = if is_chinese {
                    format!("场景回想  ·  {}/{}", fb.page + 1, fb.pages)
                } else {
                    format!("シーン回想  ·  {}/{}", fb.page + 1, fb.pages)
                };
                menu_label(&mut self.atlas, vp, &mut glyphs2, [lw * 0.08, lh * 0.04, lw * 0.92, lh * 0.12], &title, a);
                let cells = crate::flashback::cell_rects(lw, lh);
                for (i, rect) in cells.iter().enumerate() {
                    let Some(entry) = fb.page_entry(i) else { continue; };
                    menu_button(
                        &mut self.atlas,
                        vp,
                        &mut sprites2,
                        &mut glyphs2,
                        *rect,
                        &entry.label,
                        fb.hover == Some(i),
                        a,
                    );
                    if let Some(thumb) = &entry.thumb {
                        if self.resources.request_image(thumb).ready().is_some() {
                            let th = (rect[3] - rect[1] - 12.0).max(24.0);
                            let tw = th * 1.6;
                            sprites2.push(SpriteDraw {
                                image: thumb.clone(),
                                rect: [rect[2] - tw - 8.0, rect[1] + 6.0, tw, th],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: [a; 4],
                            });
                        }
                    }
                }
                let ctrls = crate::flashback::control_rects(lw, lh);
                let labels = if is_chinese {
                    ["上一页", "下一页", "返回"]
                } else {
                    ["前へ", "次へ", "戻る"]
                };
                for (i, rect) in ctrls.iter().enumerate() {
                    menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2, *rect, labels[i], false, a);
                }
            }
            Phase::CgGallery(g) if g.subdir && g.viewer.is_none() => {
                use crate::cgmode::subdir as cs;
                let a = g.alpha();
                let ac = [a; 4];
                for name in ["memories/cg/BG.png", "memories/cg/base.png"] {
                    sprites.push(SpriteDraw { image: name.into(), rect: [0.0, 0.0, lw, lh], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                }
                sprites.push(SpriteDraw { image: "memories/cg/thumbBase.png".into(), rect: [0.0, 0.0, lw, 360.0], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                let seen = self.cg_seen.borrow();
                for cell in 0..g.per_page() {
                    if g.cell_entry(cell).is_none() {
                        break;
                    }
                    if g.cell_unlocked(cell, &seen) {
                        let r = cs::thumb_rect(cell);
                        sprites.push(SpriteDraw {
                            image: g.cell_thumb(cell).unwrap_or_default(),
                            rect: [r[0], r[1], r[2] - r[0], r[3] - r[1]],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                    }
                }
                drop(seen);
                let cursor = self.cursor;
                let hovered = |r: [f32; 4]| cursor.is_some_and(|(x, y)| in_rect(x, y, r));
                for p in 0..g.pages {
                    let r = cs::dot_rect(p, g.pages, lw);
                    let image = if p == g.page || hovered(r) { "memories/cg/selectOver.png" } else { "memories/cg/select.png" };
                    sprites.push(menu_rect(r, image, a));
                }
                for b in [cs::BTN_PREV, cs::BTN_EXIT, cs::BTN_NEXT] {
                    if hovered(b) {
                        sprites.push(sheet_part("memories/cg/baseOver.png", b, lw, lh, a));
                    }
                }
            }
            Phase::CgGallery(g) => {
                if let Some(v) = &g.viewer {
                    let alpha = v.alpha();
                    if let Some(name) = v.current() {
                        let (tw, th) = self
                            .resources
                            .request_image(name)
                            .ready()
                            .map(|i| i.logical_size())
                            .unwrap_or((lw, lh));
                        let x = (v.win_x as f32).clamp(0.0, (tw - lw).max(0.0));
                        let y = (v.win_y as f32).clamp(0.0, (th - lh).max(0.0));
                        sprites
                            .push(SpriteDraw {
                                image: name.to_string(),
                                rect: [0.0, 0.0, lw, lh],
                                uv: [
                                    x / tw,
                                    y / th,
                                    lw.min(tw) / tw,
                                    lh.min(th) / th,
                                ],
                                color: [alpha, alpha, alpha, alpha],
                            });
                    }
                } else {
                    let a = g.alpha();
                    let ac = [a, a, a, a];
                    let base = format!("cgmode{}.png", g.mode);
                    let cg_fallback = menu_asset_missing(&*self.resources, &base);
                    if !cg_fallback {
                        sprites
                            .push(SpriteDraw {
                                image: base,
                                rect: [0.0, 0.0, lw, lh],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: ac,
                            });
                    } else {
                        sprites.push(menu_rect([0.0, 0.0, lw, lh], "~host-panel", a));
                        let title = if is_chinese {
                            format!("CG 鉴赏  ·  {}/{}", g.page + 1, g.pages)
                        } else {
                            format!("CG 鑑賞  ·  {}/{}", g.page + 1, g.pages)
                        };
                        menu_label(&mut self.atlas, vp, &mut glyphs2, [64.0, 24.0, lw - 64.0, 76.0], &title, a);
                        let (b_back, b_next, b_ret) = if g.hd {
                            (crate::cgmode::BTN_BACK_HD, crate::cgmode::BTN_NEXT_HD, crate::cgmode::BTN_RETURN_HD)
                        } else {
                            (crate::cgmode::BTN_BACK, crate::cgmode::BTN_NEXT, crate::cgmode::BTN_RETURN)
                        };
                        let labels = if is_chinese { ["上一页", "下一页", "返回"] } else { ["前へ", "次へ", "戻る"] };
                        menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2, b_back, labels[0], false, a);
                        menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2, b_next, labels[1], false, a);
                        menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2, b_ret, labels[2], false, a);
                    }
                    let sheet = format!("cgmode{}box.png", g.mode);
                    let has_sheet = !g.hd
                        && self
                            .resources
                            .request_image(&sheet)
                            .ready()
                            .is_some();
                    let seen = self.cg_seen.borrow();
                    for cell in 0..g.per_page() {
                        if g.cell_entry(cell).is_none() {
                            break;
                        }
                        let (x, y) = g.cell_xy(cell);
                        if has_sheet {
                            sprites
                                .push(SpriteDraw {
                                    image: sheet.clone(),
                                    rect: [x, y, crate::cgmode::CELL_W, crate::cgmode::CELL_H],
                                    uv: [
                                        x / lw,
                                        y / lh,
                                        crate::cgmode::CELL_W / lw,
                                        crate::cgmode::CELL_H / lh,
                                    ],
                                    color: ac,
                                });
                        }
                        if g.cell_unlocked(cell, &seen) {
                            let thumb = g.cell_thumb(cell).unwrap_or_default();
                            if let Some(image) = self.resources.request_image(&thumb).ready() {
                                // 缩略图按原比例放进格子（ef 的缩略图是 4:3），不拉伸。
                                let (tw, th) = crate::cgmode::fit_thumb(image.w, image.h);
                                sprites
                                    .push(SpriteDraw {
                                        image: thumb,
                                        rect: [
                                            x + (crate::cgmode::THUMB_W - tw) * 0.5,
                                            y + (crate::cgmode::THUMB_H - th) * 0.5,
                                            tw,
                                            th,
                                        ],
                                        uv: [0.0, 0.0, 1.0, 1.0],
                                        color: ac,
                                    });
                            } else {
                                sprites
                                    .push(SpriteDraw {
                                        image: "BLACK.png".into(),
                                        rect: [
                                            x,
                                            y,
                                            crate::cgmode::THUMB_W,
                                            crate::cgmode::THUMB_H,
                                        ],
                                        uv: [0.0, 0.0, 1.0, 1.0],
                                        color: [0.0, 1.0, 0.0, 100.0 / 255.0 * a],
                                    });
                            }
                        } else {
                            sprites
                                .push(SpriteDraw {
                                    image: "BLACK.png".into(),
                                    rect: [
                                        x,
                                        y,
                                        crate::cgmode::THUMB_W,
                                        crate::cgmode::THUMB_H,
                                    ],
                                    uv: [0.0, 0.0, 1.0, 1.0],
                                    color: [
                                        0x20 as f32 / 255.0,
                                        0x20 as f32 / 255.0,
                                        0x20 as f32 / 255.0,
                                        a,
                                    ],
                                });
                        }
                    }
                    let page_img = format!("cgpage{}{:02}.png", g.mode, g.page + 1);
                    if let Some(img) = self.resources.request_image(&page_img).ready() {
                        let (pw, ph) = img.logical_size();
                        let (px, py) = if g.hd { (64.0, 660.0) } else { (491.0, 575.0) };
                        sprites
                            .push(SpriteDraw {
                                image: page_img,
                                rect: [px, py, pw, ph],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: ac,
                            });
                    }
                    let menu = format!("cgmode{}menu.png", g.mode);
                    if let Some(img) = self.resources.request_image(&menu).ready() {
                        let (mw, mh) = img.logical_size();
                        sprites
                            .push(SpriteDraw {
                                image: menu,
                                rect: [lw - mw, lh - mh, mw, mh],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: ac,
                            });
                    }
                }
            }
            Phase::MusicMenu(m) if m.subdir => {
                use crate::music::subdir as ms;
                let a = m.alpha();
                let ac = [a; 4];
                for name in ["memories/music/base.png", "memories/music/tracknumber.png"] {
                    sprites.push(SpriteDraw { image: name.into(), rect: [0.0, 0.0, lw, lh], uv: [0.0, 0.0, 1.0, 1.0], color: ac });
                }
                let cursor = self.cursor;
                let hovered = |r: [f32; 4]| cursor.is_some_and(|(x, y)| in_rect(x, y, r));
                for i in 0..m.subdir_count() {
                    let r = ms::cell_rect(i);
                    if m.playing_abs == i as i32 || hovered(r) {
                        sprites.push(sheet_part("memories/music/tracknumberOver.png", r, lw, lh, a));
                    }
                }
                for b in [ms::BTN_PLAY, ms::BTN_STOP, ms::BTN_PREV, ms::BTN_NEXT, ms::BTN_EXIT] {
                    let lit = hovered(b) || (b == ms::BTN_PLAY && m.playing);
                    if lit {
                        sprites.push(sheet_part("memories/music/baseOver.png", b, lw, lh, a));
                    }
                }
                sprites.push(SpriteDraw {
                    image: "memories/music/knob.png".into(),
                    rect: [ms::knob_x(m.volume), ms::VOLUME[1], ms::KNOB, ms::KNOB],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color: ac,
                });
                let shown = if m.playing_abs >= 0 { m.playing_abs } else { m.selected };
                if let Some(name) = (shown >= 0).then(|| m.track_at(shown as usize)).flatten() {
                    let stem = name.rsplit(['/', '\\']).next().unwrap_or(name);
                    let stem = stem.rsplit_once('.').map_or(stem, |(s, _)| s);
                    let label = format!("{:03}  {stem}", shown + 1);
                    let r = ms::TITLE;
                    let quads = layout_ex(&mut self.atlas, vp, &label, &TextBox { ox: 0.0, oy: 0.0, rect: [r[0] + 36.0, r[1] + 8.0, r[2] - 8.0, r[3]] }, 18.0, 4.0, [1.0, 1.0, 1.0, a], false, 0, None).quads;
                    glyphs2.extend(quads);
                }
            }
            Phase::MusicMenu(m) => {
                let a = m.alpha();
                let ac = [a, a, a, a];
                let base = m.base();
                let music_fallback = menu_asset_missing(&*self.resources, &base);
                if !music_fallback {
                    sprites
                        .push(SpriteDraw {
                            image: base,
                            rect: [0.0, 0.0, lw, lh],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                } else {
                    sprites.push(menu_rect([0.0, 0.0, lw, lh], "~host-panel", a));
                    let title = if is_chinese {
                        format!("音乐鉴赏  ·  {}/{}", m.mode + 1, m.page_count())
                    } else {
                        format!("音楽鑑賞  ·  {}/{}", m.mode + 1, m.page_count())
                    };
                    // 非 HD 回退版面的曲目列表从 y=34 开始，标题放在它上方。
                    let (ty0, ty1) = if m.hd { (20.0, 64.0) } else { (2.0, 32.0) };
                    menu_label(&mut self.atlas, vp, &mut glyphs2, [96.0, ty0, lw - 96.0, ty1], &title, a);
                    let track_hit = if m.hd { crate::music::TRACK_HIT_HD } else { crate::music::TRACK_HIT };
                    for row in 0..crate::music::MODE_TRACKS {
                        let abs = m.mode * crate::music::MODE_TRACKS + row;
                        let Some(name) = m.track_at(abs) else { continue; };
                        let y0 = track_hit[1] + crate::music::ROW_H * row as f32;
                        menu_button(
                            &mut self.atlas,
                            vp,
                            &mut sprites2,
                            &mut glyphs2,
                            [track_hit[0], y0, track_hit[2], y0 + crate::music::ROW_H - 2.0],
                            &format!("{:02}  {name}", abs + 1),
                            m.highlight == row as i32 || m.selected == row as i32,
                            a,
                        );
                    }
                    let (next_r, exit_r) = if m.hd {
                        (crate::music::BTN_NEXTPAGE_HD, crate::music::BTN_EXIT_HD)
                    } else {
                        (crate::music::BTN_NEXTPAGE, crate::music::BTN_EXIT)
                    };
                    let (next_l, exit_l) = if is_chinese { ("下一页", "返回") } else { ("次へ", "戻る") };
                    menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2, next_r, next_l, false, a);
                    menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2, exit_r, exit_l, false, a);
                }
                if (0..16).contains(&m.highlight) {
                    let (nx, ny) = if m.hd {
                        (134.0, 102.0 + 32.0 * m.highlight as f32)
                    } else {
                        (99.0, 40.0 + 32.0 * m.highlight as f32)
                    };
                    sprites
                        .push(SpriteDraw {
                            image: "musicNote.png".into(),
                            rect: [nx, ny, 10.0, 15.0],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                }
                if m.playing && !m.hd {
                    let secs = m.elapsed;
                    draw_digits(
                        &mut sprites,
                        "musicLargeFont.png",
                        32.0,
                        48.0,
                        (secs / 60) as u32,
                        crate::music::TIME_MIN_AT,
                        ac,
                    );
                    draw_digits(
                        &mut sprites,
                        "musicLargeFont.png",
                        32.0,
                        48.0,
                        secs % 60,
                        crate::music::TIME_SEC_AT,
                        ac,
                    );
                    let track = (m.playing_abs.max(0) as usize)
                        % crate::music::MODE_TRACKS + 1;
                    draw_digits(
                        &mut sprites,
                        "musicSmallFont.png",
                        16.0,
                        16.0,
                        track as u32,
                        crate::music::TRACK_NO_AT,
                        ac,
                    );
                    for (i, &lvl) in m.spectrum.iter().enumerate() {
                        let h = (lvl * 75.0).round();
                        if h < 1.0 {
                            continue;
                        }
                        let x = crate::music::METER_RECT[0] + 8.0 * i as f32;
                        let y1 = crate::music::METER_RECT[3];
                        sprites
                            .push(SpriteDraw {
                                image: "BLACK.png".into(),
                                rect: [x, y1 - h, 8.0, h],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: [
                                    0x64 as f32 / 255.0,
                                    0x4B as f32 / 255.0,
                                    0x32 as f32 / 255.0,
                                    a,
                                ],
                            });
                        sprites
                            .push(SpriteDraw {
                                image: "BLACK.png".into(),
                                rect: [x + 1.0, y1 - h - 1.0, 6.0, 1.0],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: [1.0, 1.0, 1.0, a],
                            });
                    }
                }
            }
            Phase::Config(cfg, _) if config_layout.is_none() => {
                let a = cfg.alpha();
                sprites2.push(menu_rect([0.0, 0.0, lw, lh], "~host-panel", a));
                let settings = self.settings.borrow();
                let widgets = if hd_ui { crate::config::WIDGETS_HD } else { crate::config::WIDGETS };
                let labels = if is_chinese {
                    ["未读速度", "已读速度", "自动速度", "↑", "↓", "自动", "手动",
                        "全屏", "窗口", "快进动画", "画面效果", "文字阴影", "立绘动画", "回看语音",
                        "推进时停止语音", "后台推进", "BGM", "语音", "音效",
                        "静音", "试听", "角色", "保存", "取消", "设置"]
                } else {
                    ["未読速度", "既読速度", "自動速度", "↑", "↓", "自動", "手動",
                        "全画面", "ウィンドウ", "スキップ表示", "画面効果", "文字の影", "立ち絵演出",
                        "履歴の音声", "送りで音声を停止", "背景で進行", "BGM", "音声", "効果音",
                        "消音", "試聴", "音声", "保存", "取消", "設定"]
                };
                menu_label(&mut self.atlas, vp, &mut glyphs2, [40.0, 16.0, lw, 49.0], labels[24], a);
                for &(x0, y0, x1, y1, cmd) in widgets {
                    let (label, checked, value) = match cmd {
                        1..=3 | 17..=19 => {
                            let value = match cmd {
                                1 => settings.message_speed_tbr,
                                2 => settings.message_speed_read,
                                3 => settings.message_speed_autoplay,
                                17 => settings.volume_bgm,
                                18 => settings.volume_voice,
                                _ => settings.volume_se,
                            };
                            (labels[(cmd - 1) as usize], false, Some(value.clamp(0, 100)))
                        }
                        8 | 9 => (labels[(cmd - 1) as usize], cfg.screen_mode == i64::from(cmd == 8), None),
                        20..=22 => (labels[19], [settings.mute_bgm, settings.mute_voice, settings.mute_se][(cmd - 20) as usize], None),
                        23..=25 => (labels[20], false, None),
                        cmd if crate::config::voice_cmd_index(cmd).is_some() => {
                            let idx = crate::config::voice_cmd_index(cmd).unwrap();
                            let key = crate::settings::voice_key_at(&voice_keys, idx);
                            (labels[21], settings.voice_flag(&key), None)
                        }
                        100 | 101 => (labels[(cmd - 78) as usize], cfg.hover == Some(cmd), None),
                        _ => (labels[(cmd - 1) as usize], crate::config::check_state(&settings, cmd), None),
                    };
                    let label = if let Some(value) = value { format!("{label}  {value}%") }
                        else if let Some(idx) = crate::config::voice_cmd_index(cmd) { format!("{label} {}", idx + 1) }
                        else { label.to_owned() };
                    menu_button(&mut self.atlas, vp, &mut sprites2, &mut glyphs2,
                        [x0, y0, x1, y1], &label, checked, a);
                    if let Some(value) = value {
                        let edge = x0 + (x1 - x0) * value as f32 / 100.0;
                        sprites2.push(menu_rect([x0, y1 - 4.0, edge, y1], "~select-hover", a));
                    }
                }
            }
            Phase::Config(cfg, _) if config_layout == Some(crate::config::ConfigLayout::Subdir) => {
                let a = cfg.alpha();
                let ac = [a; 4];
                sprites2.push(SpriteDraw {
                    image: "config/configBase.png".into(),
                    rect: [0.0, 0.0, lw, lh],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color: ac,
                });
                if let Some((img_name, x, y, dw, dh)) = match cfg.hover {
                    Some(100) => Some(("config/buttonOK.png", 555.0, 350.0, 159.0, 131.0)),
                    Some(101) => Some(("config/buttonCancel.png", 555.0, 495.0, 159.0, 57.0)),
                    _ => None,
                } {
                    let (bw, bh) = self
                        .resources
                        .request_image(img_name)
                        .ready()
                        .map(|i| i.logical_size())
                        .unwrap_or((dw, dh));
                    sprites2.push(SpriteDraw {
                        image: img_name.into(),
                        rect: [x, y, bw, bh],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: ac,
                    });
                }
                let s = self.settings.borrow();
                let vals = [
                    s.message_speed_tbr,
                    s.message_speed_read,
                    s.message_speed_autoplay,
                    s.volume_bgm,
                    s.volume_voice,
                    s.volume_se,
                ];
                let (kw, kh) = self
                    .resources
                    .request_image("config/knob.png")
                    .ready()
                    .map(|i| i.logical_size())
                    .unwrap_or((25.0, 24.0));
                for (i, &(cmd, _hit_x0, base_x, y)) in crate::config::SLIDERS_SUBDIR.iter().enumerate() {
                    let v = crate::config::slider_mirror(
                        crate::config::ConfigLayout::Subdir,
                        cmd,
                        vals[i].clamp(0, 100),
                    );
                    let derived = cfg_rows.as_ref().filter(|_| (17..=19).contains(&cmd)).and_then(|r| {
                        let row = (cmd - 17) as usize;
                        let t = r.volume.get(row)?;
                        Some((r.knob_x(row, v, kw)?, (t[1] + t[3] - kh) / 2.0))
                    });
                    let (x, y) = derived.unwrap_or((base_x + (201.0 * v as f32 / 100.0), y));
                    sprites2.push(SpriteDraw {
                        image: "config/knob.png".into(),
                        rect: [x, y, kw, kh],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: ac,
                    });
                }
                let (mw, mh) = self
                    .resources
                    .request_image("config/muteFocus.png")
                    .ready()
                    .map(|i| i.logical_size())
                    .unwrap_or((40.0, 38.0));
                let muted = [s.mute_bgm, s.mute_voice, s.mute_se, s.mute_hse];
                if let Some(rows) = cfg_rows.as_ref().filter(|r| !r.volume.is_empty()) {
                    // H 场景音效行（第 4 行）的旋钮。
                    if rows.hse {
                        if let (Some(t), Some(x)) = (rows.volume.get(3), rows.knob_x(3, s.volume_hse.clamp(0, 100), kw)) {
                            sprites2.push(SpriteDraw {
                                image: "config/knob.png".into(),
                                rect: [x, (t[1] + t[3] - kh) / 2.0, kw, kh],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: ac,
                            });
                        }
                    }
                    // 底图上画着 MUTE：静音时盖常亮图，否则盖淡图。
                    for (i, m) in rows.mutes.iter().enumerate().take(rows.rows()) {
                        let Some(m) = m else { continue };
                        sprites2.push(SpriteDraw {
                            image: if muted[i] { "config/muteFocus.png" } else { "config/muteBlur.png" }.into(),
                            rect: [m[0], m[1], m[2] - m[0], m[3] - m[1]],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                    }
                }
                for (i, &(x, y)) in crate::config::MUTE_CHECKS_SUBDIR.iter().enumerate() {
                    if cfg_rows.as_ref().is_some_and(|r| !r.volume.is_empty()) {
                        break;
                    }
                    if muted[i] {
                        sprites2.push(SpriteDraw {
                            image: "config/muteFocus.png".into(),
                            rect: [x, y, mw, mh],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                    }
                }
                let (cw, ch) = self
                    .resources
                    .request_image("config/checkbox.png")
                    .ready()
                    .map(|i| i.logical_size())
                    .unwrap_or((9.0, 13.0));
                let mut draw_check = |cx: f32, cy: f32| {
                    sprites2.push(SpriteDraw {
                        image: "config/checkbox.png".into(),
                        rect: [cx - cw * 0.5, cy - ch * 0.5, cw, ch],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: ac,
                    });
                };
                let voices: Vec<(f32, f32)> = match cfg_rows.as_ref().filter(|r| !r.voices.is_empty()) {
                    Some(r) => r.voices.clone(),
                    None => crate::config::VOICE_CHECKS_SUBDIR.to_vec(),
                };
                for (i, &(cx, cy)) in voices.iter().enumerate().take(crate::config::MAX_VOICE_TOGGLES) {
                    let key = crate::settings::voice_key_at(&voice_keys, i);
                    if s.voice_flag(&key) {
                        draw_check(cx, cy);
                    }
                }
                for &(cmd, cx, cy) in crate::config::CHECKS_SUBDIR.iter() {
                    if crate::config::check_state(&s, cmd) {
                        draw_check(cx, cy);
                    }
                }
                if cfg.screen_mode == 0 {
                    draw_check(274.0, 520.0);
                } else {
                    draw_check(390.0, 520.0);
                }
                drop(s);
                let face_box = TextBox {
                    ox: 0.0,
                    oy: 0.0,
                    rect: [258.0, 250.0, 474.0, 282.0],
                };
                let sample_box = TextBox {
                    ox: 0.0,
                    oy: 0.0,
                    rect: [258.0, 284.0, 474.0, 340.0],
                };
                let sample_text = if is_chinese {
                    "字体预览\\n　简体中文示例"
                } else {
                    "フォント表示\\n　サンプル表示"
                };
                let display_font = cfg.font_name.rsplit(['/', '\\']).next().unwrap_or(&cfg.font_name);
                glyphs2.extend(
                    layout_ex(
                        &mut self.atlas,
                        vp,
                        display_font,
                        &face_box,
                        18.0,
                        8.0,
                        [1.0, 1.0, 1.0, a],
                        false,
                        0,
                        None,
                    )
                    .quads,
                );
                glyphs2.extend(
                    layout_ex(
                        &mut self.atlas,
                        vp,
                        sample_text,
                        &sample_box,
                        18.0,
                        0.0,
                        [1.0, 1.0, 1.0, a],
                        false,
                        0,
                        None,
                    )
                    .quads,
                );
            }
            Phase::Config(cfg, _) => {
                let a = cfg.alpha();
                let ac = [a; 4];
                let layout = config_layout.unwrap_or(crate::config::ConfigLayout::Standard);
                let geometry = crate::config::art_geometry(layout);
                // 800x600 各作品的角色语音开关个数不同，只在底图画了方框的位置打勾。
                let voice_base = (layout == crate::config::ConfigLayout::Classic)
                    .then(|| self.resources.request_image("configBase.png"))
                    .and_then(|state| match state {
                        ResourceState::Ready(image) => Some(image),
                        _ => None,
                    });
                sprites2
                    .push(SpriteDraw {
                        image: "configBase.png".into(),
                        rect: [0.0, 0.0, lw, lh],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: ac,
                    });
                let hover_xy = match cfg.hover {
                    Some(cmd @ (100 | 101)) => Some(geometry.hover[usize::from(cmd - 100)]),
                    _ => None,
                };
                if let Some((x, y)) = hover_xy {
                    let (cw, ch) = self
                        .resources
                        .request_image("circle.png")
                        .ready()
                        .map(|i| i.logical_size())
                        .unwrap_or((74.0, 58.0));
                    sprites2
                        .push(SpriteDraw {
                            image: "circle.png".into(),
                            rect: [x, y, cw, ch],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                }
                let s = self.settings.borrow();
                let vals = [
                    s.message_speed_tbr,
                    s.message_speed_read,
                    s.message_speed_autoplay,
                    s.volume_bgm,
                    s.volume_voice,
                    s.volume_se,
                ];
                let (kw, kh) = self
                    .resources
                    .request_image("knob.png")
                    .ready()
                    .map(|i| i.logical_size())
                    .unwrap_or((15.0, 25.0));
                for (i, &(_cmd, _hit_x0, base_x, y)) in geometry.sliders.iter().enumerate() {
                    let v = vals[i].clamp(0, 100);
                    let x = base_x + (200 * v / 100) as f32;
                    sprites2
                        .push(SpriteDraw {
                            image: "knob.png".into(),
                            rect: [x, y, kw, kh],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: ac,
                        });
                }
                let (cw, ch) = self
                    .resources
                    .request_image("checkmark.png")
                    .ready()
                    .map(|i| i.logical_size())
                    .unwrap_or((21.0, 32.0));
                for (i, &(x, y)) in geometry.mute_checks.iter().enumerate() {
                    if [s.mute_bgm, s.mute_voice, s.mute_se][i] {
                        sprites2
                            .push(SpriteDraw {
                                image: "checkmark.png".into(),
                                rect: [x, y, cw, ch],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: ac,
                            });
                    }
                }
                if let Some(fv) = flat_voices.as_ref() {
                    for (i, &(x, y)) in fv.checks.iter().enumerate() {
                        let key = crate::settings::voice_key_at(&voice_keys, i);
                        if s.voice_flag(&key) {
                            sprites2.push(SpriteDraw {
                                image: "checkmark.png".into(),
                                rect: [x, y, cw, ch],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: ac,
                            });
                        }
                    }
                } else {
                    for (i, &(x, y)) in geometry.voice_checks.iter().enumerate() {
                        let boxed = voice_base.as_ref().is_none_or(|base| {
                            has_checkbox(&base.rgba, base.w, base.h, x as u32 + 1, y as u32 + 12)
                        });
                        let key = crate::settings::voice_key_at(&voice_keys, i);
                        if boxed && s.voice_flag(&key) {
                            sprites2.push(SpriteDraw {
                                image: "checkmark.png".into(),
                                rect: [x, y, cw, ch],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: ac,
                            });
                        }
                    }
                }
                for &(cmd, x, y) in geometry.checks.iter() {
                    if crate::config::is_edition_widget(cmd) && !edition_lines {
                        continue;
                    }
                    if crate::config::check_state(&s, cmd) {
                        sprites2
                            .push(SpriteDraw {
                                image: "checkmark.png".into(),
                                rect: [x, y, cw, ch],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: ac,
                            });
                    }
                }
                let (sm_x, sm_y) = geometry.screen[usize::from(cfg.screen_mode != 0)];
                sprites2
                    .push(SpriteDraw {
                        image: "checkmark.png".into(),
                        rect: [sm_x, sm_y, cw, ch],
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: ac,
                    });
                drop(s);
                let font_picker = voice_base
                    .as_ref()
                    .is_none_or(|base| has_font_arrows(&base.rgba, base.w, base.h));
                if font_picker {
                    let face_box = TextBox { ox: 0.0, oy: 0.0, rect: geometry.face_box };
                    let sample_box = TextBox { ox: 0.0, oy: 0.0, rect: geometry.sample_box };
                    let (sample_text, sample_size, sample_ruby) = match layout {
                        crate::config::ConfigLayout::Standard => ("地球で最後の\\n　　　　恋物語", 22.0, 10.0),
                        _ if is_chinese => ("字体预览\\n　简体中文", 18.0, 0.0),
                        _ => ("フォント表示\\n　サンプル", 18.0, 0.0),
                    };
                    let white = [1.0, 1.0, 1.0, a];
                    let atlas = &mut self.atlas;
                    let display_font = cfg.font_name.rsplit(['/', '\\']).next().unwrap_or(&cfg.font_name);
                    glyphs2.extend(layout_ex(atlas, vp, display_font, &face_box, 20.0, 10.0, white, false, 0, None).quads);
                    glyphs2.extend(
                        layout_ex(atlas, vp, sample_text, &sample_box, sample_size, sample_ruby, white, false, 0, None).quads,
                    );
                }
            }
            Phase::Game => {
                self.compose_scene_layer(
                    vp,
                    &mut sprites,
                    &mut glyphs,
                    &mut sprites2,
                    &mut glyphs2,
                    &mut mask_tr,
                    &mut effects,
                    &mut layer_movies,
                    &mut stage_fade,
                    &mut fg_rotation,
                );
                if self.scene.borrow().movie.is_some() {
                    self.push_movie_subtitles(vp, &mut sprites2, &mut glyphs2);
                }
                if self.backlog.is_none() && self.scene.borrow().movie.is_none() && !self.has_side_menu() {
                    let play_mode = self.settings.borrow().play_mode;
                    if let Some((rect, a)) = self.game_menu.back_draw_offset(gm_dx, gm_dy) {
                        let base = if play_mode != 0 {
                            "gameMenuBackAuto.png"
                        } else {
                            "gameMenuBack.png"
                        };
                        sprites
                            .push(SpriteDraw {
                                image: base.into(),
                                rect,
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: [a, a, a, a],
                            });
                    }
                    for i in 0..crate::gamemenu::BUTTONS.len() {
                        if let Some((rect, a)) = self.game_menu.button_draw_offset(i, gm_dx, gm_dy) {
                            let name = if i == 0 && play_mode != 0 {
                                "gameMenuAuto.png"
                            } else {
                                crate::gamemenu::BTN_NAMES[i]
                            };
                            sprites
                                .push(SpriteDraw {
                                    image: name.into(),
                                    rect,
                                    uv: [0.0, 0.0, 1.0, 1.0],
                                    color: [a, a, a, a],
                                });
                        }
                    }
                }
                let list_layout = self.backlog.as_ref().and_then(|_| self.backlog_layout());
                if let (Some(view), Some(layout)) = (&self.backlog, list_layout) {
                    sprites2.push(SpriteDraw { image: "backlog/base.png".into(), rect: [0.0, 0.0, lw, lh], uv: [0.0, 0.0, 1.0, 1.0], color: [1.0; 4] });
                    if let Some(i) = self.backlog_hover {
                        if let Some((button, r)) = layout.buttons.get(i) {
                            sprites2.push(SpriteDraw {
                                image: format!("backlog/{}1.png", button.name()),
                                rect: [r[0], r[1], r[2] - r[0], r[3] - r[1]],
                                uv: [0.0, 0.0, 1.0, 1.0],
                                color: [1.0; 4],
                            });
                        }
                    }
                    // 从当前条往上排，最新的在最下面；放不下的整条不画。
                    let area = layout.text;
                    let (size, ruby) = if lh >= 720.0 { (24.0, 11.0) } else { (22.0, 10.0) };
                    let mut bottom = area[3];
                    let mut rows = Vec::new();
                    let mut index = view.index() as isize;
                    while index >= 0 {
                        let Some(entry) = view.entry(index as usize) else { break };
                        let mut quads = Vec::new();
                        let mut y = 0.0f32;
                        let speaker = crate::render::text::plain_text(&entry.speaker);
                        if !speaker.trim().is_empty() {
                            let out = layout_ex(&mut self.atlas, vp, &speaker, &crate::render::text::TextBox { ox: 0.0, oy: 0.0, rect: [area[0], 0.0, area[2], 4096.0] }, size, ruby, [1.0, 0.86, 0.55, 1.0], true, 0, None);
                            y = out.quads.iter().map(|q| q.rect[1] + q.rect[3]).fold(0.0, f32::max) + 4.0;
                            quads.extend(out.quads);
                        }
                        let out = layout_ex(&mut self.atlas, vp, &entry.body, &crate::render::text::TextBox { ox: 0.0, oy: 0.0, rect: [area[0], y, area[2], 4096.0] }, size, ruby, [1.0; 4], true, 0, None);
                        let height = out.quads.iter().map(|q| q.rect[1] + q.rect[3]).fold(y, f32::max);
                        quads.extend(out.quads);
                        let top = bottom - height;
                        if top < area[1] && !rows.is_empty() {
                            break;
                        }
                        for mut q in quads {
                            q.rect[1] += top;
                            glyphs2.push(q);
                        }
                        rows.push(([area[0], top, area[2], bottom], index as usize));
                        bottom = top - size * 0.75;
                        index -= 1;
                    }
                    *self.backlog_rows.borrow_mut() = rows;
                } else if let Some(view) = &self.backlog {
                    sprites
                        .push(SpriteDraw {
                            image: "backlogGauge.png".into(),
                            rect: gauge_rect_for(lw, lh),
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: [1.0; 4],
                        });
                    sprites
                        .push(SpriteDraw {
                            image: "ball.png".into(),
                            rect: [lw - 16.0, view.ball_y_for(lh), 14.0, 14.0],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: [1.0; 4],
                        });
                }
                if let Some((name, _)) = &self.notify {
                    sprites
                        .push(SpriteDraw {
                            image: name.clone(),
                            rect: [0.0, lh - 32.0, 20.0, 32.0],
                            uv: [0.0, 0.0, 1.0, 1.0],
                            color: [1.0; 4],
                        });
                }
            }
        }
        self.push_subdir_overlays(&mut sprites2);
        if let Some(stage) = stage {
            // 宿主自绘界面铺满排版区的背景仍铺满画布，其余（含 800x600 底图）按比例摆放。
            let canvas = [0.0, 0.0, self.logical_w, self.logical_h];
            let full = [0.0, 0.0, crate::layout::STAGE_W, crate::layout::STAGE_H];
            for sprite in sprites.iter_mut().skip(drawn.0).chain(sprites2.iter_mut().skip(drawn.1)) {
                sprite.rect = if stage.w == crate::layout::STAGE_W && sprite.rect == full { canvas } else { stage.place(sprite.rect) };
            }
            for glyph in glyphs.iter_mut().skip(drawn.2).chain(glyphs2.iter_mut().skip(drawn.3)) {
                glyph.rect = stage.place(glyph.rect);
            }
        }
        (
            FrameDraw {
                sprites,
                glyphs,
                sprites2,
                glyphs2,
                effects,
                movie: self.movie.borrow().current_frame(),
                layer_movies,
                rotation: 0.0,
                stage_fade,
                fg_rotation,
            },
            mask_tr,
        )
    }
}
impl Engine {
    fn phase_variant(&self) -> &str {
        match self.phase {
            Phase::Title { .. } => "Title",
            Phase::Game => "Game",
            Phase::SaveLoad(_) => "SaveLoad",
            Phase::Config(..) => "Config",
            Phase::Memories { .. } => "Memories",
            Phase::CgGallery(_) => "CgGallery",
            Phase::MusicMenu(_) => "MusicMenu",
            Phase::FlashbackMenu(_) => "FlashbackMenu",
        }
    }
    fn push_movie_subtitles(
        &mut self,
        vp: &Viewport,
        sprites2: &mut Vec<SpriteDraw>,
        glyphs2: &mut Vec<GlyphQuad>,
    ) {
        let Some(sub) = self.movie_subtitle.as_ref() else {
            return;
        };
        let Some(pos) = self.movie.borrow().position() else {
            return;
        };
        let cues = sub.active_cues(pos.as_millis() as u64);
        if cues.is_empty() {
            return;
        }
        let (lw, lh) = (self.logical_w, self.logical_h);
        let sx = lw / sub.play_res_x.max(1.0);
        let sy = lh / sub.play_res_y.max(1.0);
        let mut bottom_stack = 0.0f32;
        let mut top_stack = 0.0f32;
        for cue in cues {
            let size = cue
                .font_size
                .map(|fs| (fs * sy).clamp(18.0, 36.0))
                .unwrap_or_else(|| (lh * 0.04).clamp(20.0, 30.0));
            let lines: Vec<&str> = cue.text.lines().collect();
            if lines.is_empty() {
                continue;
            }
            let line_h = size * 1.28;
            let total_h = lines.len() as f32 * line_h;
            let max_w = lines
                .iter()
                .map(|line| {
                    line.chars()
                        .map(|c| self.atlas.advance_logical(c, size, vp.scale))
                        .sum::<f32>()
                })
                .fold(0.0f32, f32::max)
                .min(lw * 0.9);
            let pad_x = 14.0;
            let pad_y = 6.0;
            let (base_x, base_y) = if let Some((px, py)) = cue.pos {
                let cx = (px * sx).clamp(max_w * 0.5 + pad_x, lw - max_w * 0.5 - pad_x);
                let cy = (py * sy).clamp(pad_y, lh - total_h - pad_y);
                (cx - max_w * 0.5, cy)
            } else {
                use eden_formats::ass::AssAlignment::*;
                let x = match cue.alignment {
                    BottomLeft | MiddleLeft | TopLeft => lw * 0.05,
                    BottomRight | MiddleRight | TopRight => (lw * 0.95 - max_w).max(lw * 0.05),
                    _ => ((lw - max_w) * 0.5).max(lw * 0.05),
                };
                let y = match cue.alignment {
                    TopLeft | TopCenter | TopRight => {
                        let y = 24.0 + top_stack;
                        top_stack += total_h + pad_y * 2.0 + 6.0;
                        y
                    }
                    MiddleLeft | MiddleCenter | MiddleRight => ((lh - total_h) * 0.5).max(20.0),
                    _ => {
                        let y = (lh - 34.0 - total_h - bottom_stack).max(20.0);
                        bottom_stack += total_h + pad_y * 2.0 + 6.0;
                        y
                    }
                };
                (x, y)
            };
            sprites2.push(SpriteDraw {
                image: "~host-panel".into(),
                rect: [
                    (base_x - pad_x).max(0.0),
                    (base_y - pad_y).max(0.0),
                    (max_w + pad_x * 2.0).min(lw),
                    (total_h + pad_y * 2.0).min(lh),
                ],
                uv: [0.0, 0.0, 1.0, 1.0],
                color: [1.0, 1.0, 1.0, 0.55 * cue.color[3]],
            });
            for (li, line) in lines.iter().enumerate() {
                let lw_line: f32 = line
                    .chars()
                    .map(|c| self.atlas.advance_logical(c, size, vp.scale))
                    .sum();
                let lx = match cue.alignment {
                    eden_formats::ass::AssAlignment::BottomLeft
                    | eden_formats::ass::AssAlignment::MiddleLeft
                    | eden_formats::ass::AssAlignment::TopLeft => base_x,
                    eden_formats::ass::AssAlignment::BottomRight
                    | eden_formats::ass::AssAlignment::MiddleRight
                    | eden_formats::ass::AssAlignment::TopRight => {
                        base_x + (max_w - lw_line).max(0.0)
                    }
                    _ => base_x + ((max_w - lw_line) * 0.5).max(0.0),
                };
                let box_ = TextBox {
                    ox: 0.0,
                    oy: 0.0,
                    rect: [lx, base_y + li as f32 * line_h, (lx + lw_line + 16.0).min(lw), lh],
                };
                glyphs2.extend(
                    layout_ex(
                        &mut self.atlas,
                        vp,
                        line,
                        &box_,
                        size,
                        0.0,
                        cue.color,
                        true,
                        0,
                        None,
                    )
                    .quads,
                );
            }
        }
    }
    fn bg_sprite(&self, bg: &crate::scene::BgSlot) -> SpriteDraw {
        self.bg_sprite_alpha(bg, 1.0)
    }
    fn push_stage_layers(
        &self,
        stage: &crate::scene::StageLayers,
        alpha: f32,
        sprites: &mut Vec<SpriteDraw>,
        layer_movies: &mut Vec<(String, crate::video::MovieFrame)>,
        draw_cg_anim: bool,
        scene: Option<&Scene>,
    ) -> std::ops::Range<usize> {
        let stage_start = sprites.len();
        let walk = scene.and_then(|s| s.walk.as_ref());
        let current_clip = |name: &str| {
            let (clip, ticks) = self.stage_clips.get(name)?.as_ref()?;
            Some((clip, clip.frame_at(*ticks, eden_vm::Scheduler::DEFAULT_TPS)))
        };
        let sync_frame = stage.fg_layers.iter()
            .find_map(|name| current_clip(name).map(|(_, i)| i));
        let rotating = scene.is_some_and(|s| s.rotation.is_some());
        let (lw, lh) = (self.logical_w, self.logical_h);
        let stand_frame = stage.stands.iter().find_map(|stand| {
            if !walk?.matches_char(&stand.resource) { return None; }
            let (clip, ticks) = self.stage_clips.get(&stand.resource)?.as_ref()?;
            Some((clip.position_at(*ticks, eden_vm::Scheduler::DEFAULT_TPS), clip.frame_count()))
        });
        if let Some(bg) = &stage.bg {
            let sprite = self.bg_sprite_alpha(bg, alpha);
            if let Some(walk) = walk {
                push_wrapped(sprites, sprite, walk.uv_offset(walk.far));
            } else {
                sprites.push(sprite);
            }
            if draw_cg_anim {
                if let Some(anim) = scene.and_then(|s| s.cg_anim.as_ref()) {
                    self.push_face_patches(anim, sprites);
                }
            }
        } else if let Some(far_name) = walk.and_then(|w| w.bg_far.as_deref()) {
            let bg = crate::scene::BgSlot { name: far_name.to_owned(), win_x: 0, win_y: 0 };
            let sprite = self.bg_sprite_alpha(&bg, alpha);
            let walk = walk.unwrap();
            push_wrapped(sprites, sprite, walk.uv_offset(walk.far));
        }
        let (bg_x, bg_y) = stage.bg.as_ref().map(|b| (b.win_x as f32, b.win_y as f32)).unwrap_or((0.0, 0.0));
        for stand in &stage.stands {
            if !stand.visible || stand.alpha == 0 {
                continue;
            }
            let sa = alpha * (stand.alpha as f32 / 255.0);
            if let Some(movie_file) = stand.movie.as_deref() {
                if let Some(frame) = self.layer_videos.frame(movie_file) {
                    let key = crate::layer_video::layer_movie_key(movie_file);
                    let (w, h, offsets) = if !stand.resource.is_empty() {
                        self.resources
                            .request_image(&stand.resource)
                            .ready()
                            .map(|img| (img.logical_w, img.logical_h, img.offsets))
                            .unwrap_or((frame.width as f32, frame.height as f32, [0; 4]))
                    } else {
                        (frame.width as f32, frame.height as f32, [0; 4])
                    };
                    let [ol, or, _ot, ob] = offsets;
                    let rect = if ol == 0
                        && or == 0
                        && ob == 0
                        && stand.x == 0
                        && stand.y_off == 0
                        && w >= lw
                    {
                        [0.0, 0.0, lw, lh]
                    } else {
                        let full_w = ol as f32 + w + or as f32;
                        let draw_x = stand.x as f32 - full_w * 0.5 + ol as f32;
                        let draw_y = lh + stand.y_off as f32 - ob as f32 - h;
                        [draw_x, draw_y, w, h]
                    };
                    if !layer_movies.iter().any(|(k, _)| k == &key) {
                        layer_movies.push((key.clone(), frame));
                    }
                    sprites.push(SpriteDraw {
                        image: crate::layer_video::layer_movie_sprite_name(&key),
                        rect,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: [sa; 4],
                    });
                    continue;
                }
            }
            if stand.resource.is_empty() {
                continue;
            }
            let Some(img) = self.resources.request_image(&stand.resource).ready() else {
                continue;
            };
            let [ol, or, _ot, ob] = img.offsets;
            let first = sprites.len();
            if ol == 0 && or == 0 && ob == 0 && stand.x == 0 && stand.y_off == 0 && img.logical_w >= lw {
                let (tw, th) = img.logical_size();
                let sx = bg_x.clamp(0.0, (tw - lw).max(0.0));
                let sy = bg_y.clamp(0.0, (th - lh).max(0.0));
                let sprite = SpriteDraw {
                    image: stand.resource.clone(),
                    rect: [0.0, 0.0, lw, lh],
                    uv: [sx / tw, sy / th, lw.min(tw) / tw, lh.min(th) / th],
                    color: [sa; 4],
                };
                if let Some(walk) = walk.filter(|w| w.bg_near.as_ref().is_none_or(|near| {
                    crate::image_fx::base_name(&stand.resource).eq_ignore_ascii_case(near)
                })) {
                    push_wrapped(sprites, sprite, walk.uv_offset(walk.near));
                } else {
                    sprites.push(sprite);
                }
            } else {
                let full_w = ol as f32 + img.logical_w + or as f32;
                let draw_x = stand.x as f32 - full_w * 0.5 + ol as f32;
                let sway_y = walk
                    .filter(|w| w.matches_char(&stand.resource))
                    .map_or(0.0, |w| w.char_sway_y(stand_frame, (img.logical_h - lh) as i32));
                let draw_y = lh + stand.y_off as f32 - ob as f32 - img.logical_h + sway_y;
                sprites.push(SpriteDraw {
                    image: stand.resource.clone(),
                    rect: [draw_x, draw_y, img.logical_w, img.logical_h],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color: [sa; 4],
                });
            }
            if draw_cg_anim && sprites.len() == first + 1 {
                if let Some(Some(anim)) = self.stand_anims.get(&stand.resource) {
                    self.push_face_patches(anim, sprites);
                }
            }
        }
        if let Some(overlay) = walk.and_then(|w| w.overlay.as_deref()) {
            if let Some(img) = self.resources.request_image(overlay).ready() {
                let (tw, th) = img.logical_size();
                sprites.push(SpriteDraw {
                    image: overlay.to_owned(),
                    rect: [0.0, 0.0, lw, lh],
                    uv: [0.0, 0.0, lw.min(tw) / tw, lh.min(th) / th],
                    color: [alpha; 4],
                });
            }
        }
        let fg_start = sprites.len();
        for name in &stage.fg_layers {
            let Some(img) = self.resources.request_image(name).ready() else {
                continue;
            };
            let (tw, th) = img.logical_size();
            if rotating {
                sprites.push(SpriteDraw {
                    image: name.clone(), rect: [0.0, 0.0, tw, th],
                    uv: [0.0, 0.0, 1.0, 1.0], color: [alpha; 4],
                });
            } else if tw >= lw && th >= lh {
                let (sx, sy) = if let Some(walk) = walk {
                    ((walk.sway() * (tw-lw)).trunc(), walk.foreground_y(th - lh, sync_frame))
                } else {
                    ((stage.fg_x as f32).clamp(0.0, tw-lw), (stage.fg_y as f32).clamp(0.0, th-lh))
                };
                sprites.push(SpriteDraw {
                    image: name.clone(),
                    rect: [0.0, 0.0, lw, lh],
                    uv: [sx / tw, sy / th, lw.min(tw) / tw, lh.min(th) / th],
                    color: [alpha; 4],
                });
            } else {
                let [ol, or, _ot, ob] = img.offsets;
                let draw_x = if ol != 0 || or != 0 {
                    lw * 0.5 - (ol as f32 + tw + or as f32) * 0.5 + ol as f32
                } else {
                    (lw - tw) * 0.5
                };
                let draw_y = if ob != 0 { lh - ob as f32 - th } else { lh - th };
                sprites.push(SpriteDraw {
                    image: name.clone(),
                    rect: [draw_x, draw_y, tw, th],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color: [alpha; 4],
                });
            }
            if draw_cg_anim {
                if let Some(Some(anim)) = self.stand_anims.get(name) {
                    self.push_face_patches(anim, sprites);
                }
            }
        }
        if let Some(prefix) = &stage.fg_prefix {
            if let Some(img) = self.resources.request_image(prefix).ready() {
                let (tw, th) = img.logical_size();
                let sx = (stage.fg_x as f32).clamp(0.0, (tw - lw).max(0.0));
                let sy = (stage.fg_y as f32).clamp(0.0, (th - lh).max(0.0));
                sprites.push(SpriteDraw {
                    image: prefix.clone(),
                    rect: [0.0, 0.0, lw, lh],
                    uv: [sx / tw, sy / th, lw.min(tw) / tw, lh.min(th) / th],
                    color: [alpha; 4],
                });
            }
        }
        if let Some(vfs) = &self.native_vfs {
            for sprite in &mut sprites[stage_start..] {
                let Some((clip, index)) = current_clip(&sprite.image) else { continue };
                let base = crate::image_fx::base_name(&sprite.image);
                if let Some(key) = vfs.sqz_image(base, clip, index) {
                    sprite.image = match crate::image_fx::split(&sprite.image) {
                        Some((_, fx)) => crate::image_fx::decorate(&key, &fx),
                        None => key,
                    };
                }
            }
        }
        fg_start..sprites.len()
    }
    fn push_face_patches(&self, anim: &crate::scene::CgAnim, sprites: &mut Vec<SpriteDraw>) {
        let Some(vfs) = &self.native_vfs else { return };
        let Some(parent) = sprites.last() else { return };
        let Some(img) = self.resources.request_image(&parent.image).ready() else { return };
        let Some(ani) = vfs.ani(&anim.png) else { return };
        let [u, v, uw, vh] = parent.uv;
        let [x, y, w, h] = parent.rect;
        let color = parent.color;
        let fx = crate::image_fx::split(&parent.image).map(|(_, fx)| fx);
        let sx = w / (uw * img.logical_w);
        let sy = h / (vh * img.logical_h);
        let mut push = |idx: usize| {
            let Some((key, px, py, pw, ph)) = vfs.ani_frame_image(&anim.png, &ani, idx) else {
                return;
            };
            sprites.push(SpriteDraw {
                image: fx.as_ref().map_or_else(|| key.clone(), |f| crate::image_fx::decorate(&key, f)),
                rect: [
                    x + (px - u * img.logical_w) * sx,
                    y + (py - v * img.logical_h) * sy,
                    pw * sx, ph * sy,
                ],
                uv: [0.0, 0.0, 1.0, 1.0],
                color,
            });
        };
        for c in &anim.chars {
            if c.eye.state != 0 {
                if let Some(idx) = c.eye_frames.get(c.eye.state as usize).copied().flatten() {
                    push(idx);
                }
            }
            if c.mouth.state != 0 {
                if let Some(idx) = c.mouth_frames.get(c.mouth.state as usize).copied().flatten() {
                    push(idx);
                }
            }
        }
    }
    fn bg_sprite_alpha(&self, bg: &crate::scene::BgSlot, alpha: f32) -> SpriteDraw {
        let (lw, lh) = (self.logical_w, self.logical_h);
        let (tw, th) = self
            .resources
            .request_image(&bg.name)
            .ready()
            .map(|i| i.logical_size())
            .unwrap_or((lw, lh));
        let x = (bg.win_x as f32).clamp(0.0, (tw - lw).max(0.0));
        let y = (bg.win_y as f32).clamp(0.0, (th - lh).max(0.0));
        SpriteDraw {
            image: bg.name.clone(),
            rect: [0.0, 0.0, lw, lh],
            uv: [x / tw, y / th, lw.min(tw) / tw, lh.min(th) / th],
            color: [alpha, alpha, alpha, alpha],
        }
    }
}
/// 水平循环取样，在纹理右边缘拆成两个四边形，避免改变全局采样器。
fn push_wrapped(sprites: &mut Vec<SpriteDraw>, mut s: SpriteDraw, offset: i64) {
    let span = s.uv[2];
    let width = s.rect[2];
    let u = (s.uv[0] + (offset as f64 * span as f64 / width as f64).rem_euclid(1.0) as f32).fract();
    s.uv[0] = u;
    if u + span > 1.0 {
        let mut left = s.clone();
        left.uv[2] = 1.0 - u;
        left.rect[2] = width * left.uv[2] / span;
        s.rect[0] += left.rect[2];
        s.rect[2] -= left.rect[2];
        s.uv[0] = 0.0;
        s.uv[2] -= left.uv[2];
        sprites.push(left);
    }
    sprites.push(s);
}
impl Engine {
    /// 子目录界面族的侧边菜单、右键菜单与确认框，画在最上层。
    fn push_subdir_overlays(&self, sprites: &mut Vec<SpriteDraw>) {
        use crate::subdir_ui::{RClickMenu, RC_CHECK_OFF_X, RC_CHECK_ON_X, RC_CHECK_X, RC_ROW_Y, RC_SIZE, SIDE_ITEMS, SIDE_POS, SIDE_SIZE};
        let part = |image: &str, origin: [f32; 2], size: [f32; 2], r: [f32; 4], a: f32| SpriteDraw {
            image: image.into(),
            rect: [origin[0] + r[0], origin[1] + r[1], r[2] - r[0], r[3] - r[1]],
            uv: [r[0] / size[0], r[1] / size[1], (r[2] - r[0]) / size[0], (r[3] - r[1]) / size[1]],
            color: [a; 4],
        };
        if matches!(self.phase, Phase::Game) && self.side_menu.visible() && self.has_side_menu() {
            let a = self.side_menu.progress();
            let origin = self.side_menu.origin();
            let base = if self.settings.borrow().play_mode != 0 { "sidemenu/baseAuto.png" } else { "sidemenu/baseSkip.png" };
            sprites.push(part(base, origin, SIDE_SIZE, [0.0, 0.0, SIDE_SIZE[0], SIDE_SIZE[1]], a));
            if let Some(i) = self.side_menu.hover {
                let r = SIDE_ITEMS[i];
                let local = [r[0] - SIDE_POS[0], r[1] - SIDE_POS[1], r[2] - SIDE_POS[0], r[3] - SIDE_POS[1]];
                sprites.push(part("sidemenu/over.png", origin, SIDE_SIZE, local, a));
            }
        }
        if matches!(self.phase, Phase::Game) && self.backlog.is_none() {
        if let Some(menu) = &self.rclick {
            let enabled = self.rclick_enabled();
            let checked = self.rclick_checked();
            let origin = menu.origin;
            sprites.push(part("rclick/base.png", origin, RC_SIZE, [0.0, 0.0, RC_SIZE[0], RC_SIZE[1]], 1.0));
            let check = |sprites: &mut Vec<SpriteDraw>, x: f32, y: f32| {
                sprites.push(SpriteDraw {
                    image: "rclick/checkmark.png".into(),
                    rect: [origin[0] + x, origin[1] + y, 32.0, 32.0],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color: [1.0; 4],
                });
            };
            for i in 0..RC_ROW_Y.len() {
                let image = if !enabled[i] {
                    "rclick/baseBlur.png"
                } else if menu.hover == Some(i) {
                    "rclick/baseOver.png"
                } else {
                    "rclick/baseItems.png"
                };
                sprites.push(part(image, origin, RC_SIZE, RClickMenu::row_local(i), 1.0));
                if checked[i] {
                    check(sprites, RC_CHECK_X, RC_ROW_Y[i]);
                }
            }
            let x = if self.message_panel_hidden { RC_CHECK_OFF_X } else { RC_CHECK_ON_X };
            check(sprites, x, RC_ROW_Y[0]);
        }
        }
        if let Some(confirm) = &self.confirm {
            push_dyn_dialog(sprites, confirm.kind, confirm.hover, self.logical_w, self.logical_h, 1.0);
        }
        let (lw, lh) = (self.logical_w, self.logical_h);
        if let Some(route) = &self.route_select {
            use crate::subdir_ui::ROUTE_PANEL_X;
            let p = route.progress();
            let left = [0.0, 0.0, ROUTE_PANEL_X, lh];
            sprites.push(sheet_part("topmenu/SelectRoute.png", left, lw, lh, p));
            let dx = (1.0 - p) * (lw - ROUTE_PANEL_X);
            let mut panel = sheet_part("topmenu/SelectRoute.png", [ROUTE_PANEL_X, 0.0, lw, lh], lw, lh, 1.0);
            panel.rect[0] += dx;
            sprites.push(panel);
            if route.settled() {
                if let Some(i) = route.buttons.hover {
                    sprites.push(sheet_part("topmenu/SelectRouteOver.png", route.buttons.rects[i], lw, lh, 1.0));
                }
            }
        }
        if let Some(ask) = &self.ask {
            sprites.push(SpriteDraw { image: ask.base.clone(), rect: [0.0, 0.0, lw, lh], uv: [0.0, 0.0, 1.0, 1.0], color: [1.0; 4] });
            if let Some(i) = ask.buttons.hover {
                sprites.push(sheet_part(&ask.over, ask.buttons.rects[i], lw, lh, 1.0));
            }
        }
    }
}
/// 数一数整屏素材里前 `max` 个格子中有几个画了东西（按顺序数到第一个空格子为止）。
fn count_marked_cells(img: &crate::vfs::Image, max: usize, rect: fn(usize) -> [f32; 4]) -> usize {
    let sx = img.w as f32 / img.logical_w.max(1.0);
    let sy = img.h as f32 / img.logical_h.max(1.0);
    (0..max)
        .take_while(|&i| {
            let r = rect(i);
            let (x0, y0) = ((r[0] * sx) as u32, (r[1] * sy) as u32);
            let (x1, y1) = (((r[2] * sx) as u32).min(img.w), ((r[3] * sy) as u32).min(img.h));
            (y0..y1).any(|y| (x0..x1).any(|x| img.rgba[((y * img.w + x) * 4 + 3) as usize] > 0))
        })
        .count()
}
fn save_load_base(menu: &SaveLoadMenu) -> &'static str {
    if menu.subdir {
        return if menu.mode == 0 { "saveload/saveScreen.png" } else { "saveload/loadScreen.png" };
    }
    match (menu.family != UiFamily::Standard, menu.mode) {
        (true, _) => "saveloadBase.png",
        (false, 0) => "saveBase0.png",
        (false, _) => "loadBase0.png",
    }
}

fn menu_asset_missing(resources: &dyn ResourceStore, name: &str) -> bool {
    matches!(resources.request_image(name), ResourceState::Missing | ResourceState::Failed(_))
}

/// 整屏素材（与画布同尺寸）里取一块 [x0, y0, x1, y1] 画在原位，用于 *Over 图的悬停高亮。
fn sheet_part(image: &str, r: [f32; 4], lw: f32, lh: f32, alpha: f32) -> SpriteDraw {
    let x0 = r[0].clamp(0.0, lw);
    let y0 = r[1].clamp(0.0, lh);
    let x1 = r[2].clamp(x0, lw);
    let y1 = r[3].clamp(y0, lh);
    SpriteDraw {
        image: image.into(),
        rect: [x0, y0, x1 - x0, y1 - y0],
        uv: [x0 / lw, y0 / lh, (x1 - x0) / lw, (y1 - y0) / lh],
        color: [alpha; 4],
    }
}

/// 子目录界面族的确认框：压暗画面，居中画 `dlg/dyn*.png` 与是/否按钮（悬停 200/201 换 Over 图）。
fn push_dyn_dialog(sprites: &mut Vec<SpriteDraw>, kind: crate::saveload::dlg::Kind, hover: u8, lw: f32, lh: f32, a: f32) {
    use crate::saveload::dlg;
    sprites.push(SpriteDraw { image: "~host-panel".into(), rect: [0.0, 0.0, lw, lh], uv: [0.0, 0.0, 1.0, 1.0], color: [0.0, 0.0, 0.0, 0.45 * a] });
    sprites.push(menu_rect(dlg::BOX, kind.image(), a));
    let yes = if hover == 200 { "dlg/dynYesOver.png" } else { "dlg/dynYes.png" };
    let no = if hover == 201 { "dlg/dynNoOver.png" } else { "dlg/dynNo.png" };
    sprites.push(menu_rect(dlg::YES, yes, a));
    sprites.push(menu_rect(dlg::NO, no, a));
}

fn menu_rect(r: [f32; 4], image: &str, alpha: f32) -> SpriteDraw {
    SpriteDraw {
        image: image.into(), rect: [r[0], r[1], r[2] - r[0], r[3] - r[1]],
        uv: [0.0, 0.0, 1.0, 1.0], color: [alpha; 4],
    }
}

fn menu_label(atlas: &mut GlyphAtlas, vp: &Viewport, glyphs: &mut Vec<GlyphQuad>,
    r: [f32; 4], label: &str, alpha: f32,
) {
    let width = (r[2] - r[0] - 10.0).max(1.0);
    let height = r[3] - r[1];
    let max_chars = ((width / 12.0) as usize).saturating_sub(1).max(1);
    let mut text: String = label.lines().next().unwrap_or("").chars().take(max_chars).collect();
    if label.lines().next().is_some_and(|line| line.chars().count() > max_chars) {
        text.pop();
        text.push('…');
    }
    // The dialogue line breaker reserves an additional character cell.
    let size = (width / (text.chars().count() as f32 + 1.0)).min(20.0).min(height - 4.0);
    let rect = [r[0] + 5.0, r[1] + (height - size) / 2.0, r[2] - 5.0, r[3]];
    let textbox = TextBox { ox: 0.0, oy: 0.0, rect };
    glyphs.extend(layout_ex(atlas, vp, &text, &textbox, size, 0.0,
        [1.0, 1.0, 1.0, alpha], false, 0, None).quads);
}

fn menu_button(atlas: &mut GlyphAtlas, vp: &Viewport, sprites: &mut Vec<SpriteDraw>,
    glyphs: &mut Vec<GlyphQuad>, mut r: [f32; 4], label: &str, selected: bool, alpha: f32,
) {
    r[2] -= 2.0;
    r[3] -= 2.0;
    sprites.push(menu_rect(r, if selected { "~select-hover" } else { "~select-bg" }, alpha));
    menu_label(atlas, vp, glyphs, r, label, alpha);
}

fn scale_frame_draw(
    draw: &mut FrameDraw,
    mask: Option<&mut MaskTransitionDraw>,
    inset: f32,
    logical_w: f32,
    logical_h: f32,
) {
    let inset = inset.clamp(0.0, logical_h * 0.5 - 1.0);
    let sx = (logical_w - 2.0 * inset).max(1.0) / logical_w;
    let sy = (logical_h - 2.0 * inset).max(1.0) / logical_h;
    let scale = |rect: &mut [f32; 4]| {
        rect[0] = inset + rect[0] * sx;
        rect[1] = inset + rect[1] * sy;
        rect[2] *= sx;
        rect[3] *= sy;
    };
    for sprite in draw.sprites.iter_mut().chain(draw.sprites2.iter_mut()) {
        scale(&mut sprite.rect);
    }
    for glyph in draw.glyphs.iter_mut().chain(draw.glyphs2.iter_mut()) {
        scale(&mut glyph.rect);
    }
    for effect in &mut draw.effects {
        effect.x = (inset + effect.x as f32 * sx).round() as i32;
        effect.y = (inset + effect.y as f32 * sy).round() as i32;
    }
    if let Some(mask) = mask {
        scale(&mut mask.rect);
    }
}
fn translate_frame_draw(
    draw: &mut FrameDraw,
    mask: Option<&mut MaskTransitionDraw>,
    dx: f32,
    dy: f32,
) {
    for sprite in draw.sprites.iter_mut().chain(draw.sprites2.iter_mut()) {
        sprite.rect[0] += dx;
        sprite.rect[1] += dy;
    }
    for glyph in draw.glyphs.iter_mut().chain(draw.glyphs2.iter_mut()) {
        glyph.rect[0] += dx;
        glyph.rect[1] += dy;
    }
    for effect in &mut draw.effects {
        effect.x += dx.round() as i32;
        effect.y += dy.round() as i32;
    }
    if let Some(mask) = mask {
        mask.rect[0] += dx;
        mask.rect[1] += dy;
    }
}
fn panel_asset(mode: i64) -> &'static str {
    match mode {
        1 => "msgPanel.png",
        2 => "fullPanel.png",
        3 | 6 => "BLACK1024x75.png",
        4 => "fullPanel2.png",
        5 => "TRANS1024x75.png",
        _ => "",
    }
}
/// 800x600 的黑条与半透明条是另一套尺寸的图。
fn panel_asset_for(family: UiFamily, mode: i64) -> &'static str {
    match (family, mode) {
        (UiFamily::Classic, 3 | 6) => "BLACK800x75.png",
        (UiFamily::Classic, 5) => "TRANS800x75.png",
        _ => panel_asset(mode),
    }
}
fn panel_rect_for_mode(mode: i64) -> [f32; 4] {
    match mode {
        1 => [0.0, 457.0, 1024.0, 183.0],
        2 | 4 => [0.0, 0.0, 1024.0, 640.0],
        3 | 5 | 6 => [0.0, 565.0, 1024.0, 75.0],
        _ => [0.0; 4],
    }
}
fn panel_text_visible(mode: i64) -> bool {
    mode != 0
}
#[allow(clippy::too_many_arguments)]
fn push_panel_layer_ex(
    atlas: &mut GlyphAtlas,
    resources: &dyn ResourceStore,
    frame_no: u64,
    vp: &Viewport,
    sprites: &mut Vec<SpriteDraw>,
    glyphs: &mut Vec<GlyphQuad>,
    display: &DisplayText,
    message: Option<&crate::scene::MessageState>,
    mode: i64,
    panel1_name: &str,
    panel1_rect: [f32; 4],
    family: UiFamily,
    font_size: f32,
    ruby_size: f32,
    alpha: f32,
    awaiting: bool,
) {
    if !panel_text_visible(mode) || alpha <= 0.0 {
        return;
    }
    let hd = family == UiFamily::Hd;
    let (lw, lh) = (vp.logical_w, vp.logical_h);
    let (
        panel_img,
        panel_rect,
        msg_box,
        name_box,
    ): (&str, [f32; 4], &TextBox, Option<&TextBox>) = match mode {
        1 => {
            if hd {
                (panel1_name, panel1_rect, &MSG_BOX_HD, Some(&NAME_BOX_HD))
            } else {
                (panel1_name, panel1_rect, &MSG_BOX_PANEL1, Some(&NAME_BOX_PANEL1))
            }
        }
        2 => {
            if family != UiFamily::Standard {
                (panel_asset(2), [0.0, 0.0, lw, lh], &MSG_BOX_HD_FULL, Some(&NAME_BOX_HD_FULL))
            } else {
                (panel_asset(2), panel_rect_for_mode(2), &MSG_BOX_FULL, Some(&NAME_BOX_FULL))
            }
        }
        3 => (panel_asset_for(family, 3), [0.0, lh - 75.0, lw, 75.0], &MSG_BOX_BAR, Some(&NAME_BOX_BAR)),
        5 => (panel_asset_for(family, 5), [0.0, lh - 75.0, lw, 75.0], &MSG_BOX_BAR, Some(&NAME_BOX_BAR)),
        4 => (panel_asset(4), [0.0, 0.0, lw, lh], if hd { &MSG_BOX_HD_FULL } else { &MSG_BOX_FULL2 }, None),
        6 => (panel_asset_for(family, 6), [0.0, lh - 75.0, lw, 75.0], &MSG_BOX_BAR, Some(&NAME_BOX_BAR)),
        _ => return,
    };
    let classic = (family == UiFamily::Classic).then(|| classic_message_boxes(mode, panel1_rect[3]));
    let (msg_box, name_box) = match &classic {
        Some((body, name)) => (body, name.as_ref()),
        None => (msg_box, name_box),
    };
    sprites
        .push(SpriteDraw {
            image: panel_img.into(),
            rect: panel_rect,
            uv: [0.0, 0.0, 1.0, 1.0],
            color: [alpha; 4],
        });
    let Some(msg) = message else { return };
    let name = display.name(msg, mode);
    if let (Some(box_), Some(shown)) = (name_box, name.as_deref()) {
        let mut out = layout_inner(atlas, vp, shown, box_, font_size, ruby_size, [1.0; 4], hd,
            0, None, false, display.speaker.is_some());
        for q in &mut out.quads {
            q.color[3] *= alpha;
        }
        glyphs.extend(out.quads);
    }
    let first_line = usize::from(!hd && name.is_some() && mode == 1);
    let mut body = layout_inner(
        atlas,
        vp,
        display.body.as_deref().unwrap_or(&msg.body),
        msg_box,
        font_size,
        ruby_size,
        [1.0; 4],
        true,
        first_line,
        display.body.is_none().then_some(msg.revealed),
        true,
        display.body.is_some(),
    );
    for q in &mut body.quads {
        q.color[3] *= alpha;
    }
    glyphs.extend(body.quads);
    if msg.done() && awaiting {
        if let Some((pen_x, line_top)) = body.cursor {
            const CURSOR_FRAME: f32 = 22.0;
            let strip = if (mode == 2 || mode == 4) && !msg.is_read {
                "pauseAnimeNextPage.png"
            } else {
                "pauseAnime.png"
            };
            let strip_w = resources
                .request_image(strip)
                .ready()
                .map(|image| image.logical_w)
                .unwrap_or(264.0);
            let frames = (strip_w / CURSOR_FRAME).max(1.0) as u64;
            let x = ((pen_x + 5.0) as i32 & !1) as f32;
            let y = line_top + 31.0 - CURSOR_FRAME + 2.0;
            let f = ((frame_no / 10) % frames) as f32;
            sprites
                .push(SpriteDraw {
                    image: strip.into(),
                    rect: [x, y, CURSOR_FRAME, CURSOR_FRAME],
                    uv: [f * CURSOR_FRAME / strip_w, 0.0, CURSOR_FRAME / strip_w, 1.0],
                    color: [alpha; 4],
                });
        }
    }
}
fn config_slider_set(settings: &Rc<RefCell<Settings>>, cmd: u8, v: i64) {
    let mut s = settings.borrow_mut();
    match cmd {
        1 => s.message_speed_tbr = v,
        2 => s.message_speed_read = v,
        3 => s.message_speed_autoplay = v,
        17 => s.volume_bgm = v,
        18 => s.volume_voice = v,
        19 => s.volume_se = v,
        crate::config::HSE_VOLUME => s.volume_hse = v,
        _ => {}
    }
}
fn background_progress_allowed(focused: bool, settings: &Rc<RefCell<Settings>>) -> bool {
    focused || settings.borrow().progress_in_background != 0
}
fn auto_ready(ticks: u32, need: i64, playing: bool) -> bool {
    i64::from(ticks) > need && !playing
}

#[test]
fn auto_waits_for_both_text_delay_and_channel() {
    for end in [0, 3, 50] {
        let advance = (1..100).find(|&t| auto_ready(t, 10, t < end));
        assert_eq!(advance, Some(end.max(11)));
    }
}

fn stop_voice_on_advance(
    settings: &Rc<RefCell<Settings>>,
    audio: &Rc<RefCell<dyn AudioBackend>>,
) {
    if settings.borrow().stop_voice_at_next != 0 {
        audio.borrow_mut().stop_voice();
    }
}
fn config_widget(
    settings: &Rc<RefCell<Settings>>,
    audio: &Rc<RefCell<dyn AudioBackend>>,
    cmd: u8,
    subdir_config: bool,
    voice_keys: &[String],
) {
    let mut s = settings.borrow_mut();
    match cmd {
        6 => s.play_mode = 1,
        7 => s.play_mode = 0,
        10 => s.skip_showing = (s.skip_showing == 0) as i64,
        11 => s.screen_effect = (s.screen_effect == 0) as i64,
        12 => s.shadow = (s.shadow == 0) as i64,
        13 => s.animation = (s.animation == 0) as i64,
        14 => s.backlog_voice_playback = (s.backlog_voice_playback == 0) as i64,
        15 => s.stop_voice_at_next = (s.stop_voice_at_next == 0) as i64,
        16 => s.progress_in_background = (s.progress_in_background == 0) as i64,
        20 => s.mute_bgm = !s.mute_bgm,
        21 => s.mute_voice = !s.mute_voice,
        22 => s.mute_se = !s.mute_se,
        crate::config::HSE_MUTE => s.mute_hse = !s.mute_hse,
        crate::config::HSE_TEST => {
            let vol = s.volume_hse;
            drop(s);
            audio.borrow_mut().play_aux("config/testHSE.wav", vol, AuxChannel::TestSe);
            return;
        }
        23..=25 => {
            let (name, vol, channel) = match (cmd, subdir_config) {
                (23, true) => ("config/testBGM.wav", s.volume_bgm, AuxChannel::TestBgm),
                (24, true) => ("config/testVOICE.wav", s.volume_voice, AuxChannel::TestVoice),
                (_, true) => ("config/testSE.wav", s.volume_se, AuxChannel::TestSe),
                (23, false) => ("BGMtest.wav", s.volume_bgm, AuxChannel::TestBgm),
                (24, false) => ("VOICEtest.wav", s.volume_voice, AuxChannel::TestVoice),
                (_, false) => ("SEtest.wav", s.volume_se, AuxChannel::TestSe),
            };
            drop(s);
            audio.borrow_mut().play_aux(name, vol, channel);
            return;
        }
        cmd if crate::config::voice_cmd_index(cmd).is_some() => {
            let i = crate::config::voice_cmd_index(cmd).unwrap();
            let key = crate::settings::voice_key_at(voice_keys, i);
            let next = s.toggle_voice_flag(&key);
            log::info!("角色配音开关切换：index={i} key={key} enabled={next}");
        }
        _ => {}
    }
}
fn in_rect(x: f32, y: f32, r: [f32; 4]) -> bool {
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}
fn viewer_skip_missing(resources: &dyn ResourceStore, g: &mut CgGallery) {
    for _ in 0..1000 {
        let Some(v) = &mut g.viewer else { return };
        if v.closing {
            return;
        }
        let missing = v
            .current()
            .map(|name| {
                matches!(
                    resources.request_image(name), crate
                    ::resource::ResourceState::Missing | crate
                    ::resource::ResourceState::Failed(_)
                )
            })
            .unwrap_or(true);
        if !missing {
            return;
        }
        v.advance();
    }
}
fn gallery_scroll_for(
    resources: &dyn ResourceStore,
    g: &mut CgGallery,
    dx: i32,
    dy: i32,
    logical_w: i32,
    logical_h: i32,
) {
    let Some(v) = &mut g.viewer else { return };
    let Some(name) = v.current().map(|s| s.to_string()) else {
        return;
    };
    let (tw, th) = resources
        .request_image(&name)
        .ready()
        .map(|i| (i.logical_w.round() as i32, i.logical_h.round() as i32))
        .unwrap_or((logical_w, logical_h));
    v.scroll(dx, dy);
    v.win_x = v.win_x.clamp(0, (tw - logical_w).max(0));
    v.win_y = v.win_y.clamp(0, (th - logical_h).max(0));
}
fn draw_digits(
    sprites: &mut Vec<SpriteDraw>,
    font: &str,
    gw: f32,
    gh: f32,
    value: u32,
    at: [f32; 2],
    color: [f32; 4],
) {
    let strip_w = gw * 11.0;
    for (i, d) in [value / 10 % 10, value % 10].iter().enumerate() {
        sprites
            .push(SpriteDraw {
                image: font.into(),
                rect: [at[0] + gw * i as f32, at[1], gw, gh],
                uv: [gw * *d as f32 / strip_w, 0.0, gw / strip_w, 1.0],
                color,
            });
    }
}
fn global_flag(
    progress: &std::collections::BTreeMap<String, String>,
    name: &str,
) -> bool {
    progress
        .get(name)
        .and_then(|v| v.trim().parse::<i64>().ok())
        .map(|v| v != 0)
        .unwrap_or(false)
}
fn visible_title_items() -> usize {
    TITLE_MENU.iter().rposition(|(_, vis)| *vis).map(|i| i + 1).unwrap_or(1)
}
#[cfg(not(target_arch = "wasm32"))]
#[cfg(feature = "player")]
fn load_progress_from(
    storage: &dyn StorageBackend,
) -> std::collections::BTreeMap<String, String> {
    let Ok(Some(bytes)) = storage.read("system.dat") else {
        return std::collections::BTreeMap::new();
    };
    eden_formats::system_dat::decode(&bytes)
        .map_err(|e| log::warn!("system.dat 读取失败: {e:?}"))
        .unwrap_or_default()
}
fn persist_settings_to(storage: &dyn StorageBackend, settings: &Settings) {
    if let Err(error) = storage.write("settings.tsv", &settings.to_bytes()) {
        log::warn!("设置持久化失败: {error}");
    }
}
fn queue_config_screen_mode(
    current: ScreenMode,
    pending: &mut Option<ScreenMode>,
    requests: &mut VecDeque<PlatformRequest>,
    want_fullscreen: bool,
) {
    let target = if want_fullscreen {
        ScreenMode::Borderless
    } else {
        ScreenMode::Windowed
    };
    if current == target {
        return;
    }
    *pending = Some(target);
    requests
        .push_back(PlatformRequest::SetScreenMode {
            mode: target,
        });
}
fn queue_exit(
    quit: &mut bool,
    pending_exit: &mut bool,
    requests: &mut VecDeque<PlatformRequest>,
) {
    if *pending_exit || *quit {
        return;
    }
    *pending_exit = true;
    requests.push_back(PlatformRequest::QueryWindowGeometry);
}
fn select_choice_rect(logical_w: f32, logical_h: f32, count: usize, index: usize) -> [f32; 4] {
    let bw = 800.0_f32.min(logical_w - 80.0);
    let bh = 52.0;
    let gap = 18.0;
    let total_h = count as f32 * bh + count.saturating_sub(1) as f32 * gap;
    let start_y = ((logical_h * 0.42) - total_h * 0.5).max(40.0);
    let x0 = (logical_w - bw) * 0.5;
    let y0 = start_y + index as f32 * (bh + gap);
    [x0, y0, x0 + bw, y0 + bh]
}
fn select_hit_test(logical_w: f32, logical_h: f32, count: usize, x: f32, y: f32) -> Option<usize> {
    (0..count).find(|&i| in_rect(x, y, select_choice_rect(logical_w, logical_h, count, i)))
}
fn title_hit_test(hits: &[[f32; 4]; 6], x: f32, y: f32) -> Option<usize> {
    hits
        .iter()
        .position(|r| r[2] > r[0] && x >= r[0] && x < r[2] && y >= r[1] && y < r[3])
}
fn memories_hit_test_layout(hd: bool, subdir: bool, x: f32, y: f32) -> Option<usize> {
    let table = if subdir {
        &MEMORIES_HIT_SUBDIR
    } else if hd {
        &MEMORIES_HIT_HD
    } else {
        &MEMORIES_HIT
    };
    table
        .iter()
        .position(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3])
        .filter(|&i| MEMORIES_MENU[i].1)
}
fn menu_release_commit(
    pressed: Option<usize>,
    released: Option<usize>,
) -> Option<usize> {
    match (pressed, released) {
        (Some(pressed), Some(released)) if pressed == released => Some(released),
        _ => None,
    }
}
fn gallery_wheel_steps(dx: f32, dy: f32) -> (i32, i32) {
    ((-dx * 50.0) as i32, (-dy * 50.0) as i32)
}
#[cfg(feature = "player")]
fn encode_gray_png(data: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(data).unwrap();
    }
    out
}

