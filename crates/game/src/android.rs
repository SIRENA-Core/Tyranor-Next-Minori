use crate::quickbar::{Action, Notice, QuickBar, Screen, Touch};
use eden_engine::{
    ButtonState, ContextMenuCommand, Engine, GlyphAtlas, InputEvent, InputKey, PlatformRequest,
    PlatformResponse, PointerButton, Viewport,
};
use jni::{
    objects::{JObject, JString, JValue},
    JavaVM,
};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    platform::android::{activity::AndroidApp, EventLoopBuilderExtAndroid},
    window::{Window, WindowId},
};

struct Java(AndroidApp);
impl Java {
    fn with<T>(
        &self,
        f: impl FnOnce(&mut jni::JNIEnv, JObject) -> jni::errors::Result<T>,
    ) -> jni::errors::Result<T> {
        let vm = unsafe { JavaVM::from_raw(self.0.vm_as_ptr().cast())? };
        let mut env = vm.attach_current_thread()?;
        let obj = unsafe { JObject::from_raw(self.0.activity_as_ptr().cast()) };
        f(&mut env, obj)
    }
    fn field(&self, name: &str) -> anyhow::Result<String> {
        Ok(self.with(|env, obj| {
            let value = env.get_field(obj, name, "Ljava/lang/String;")?.l()?;
            let value = env.get_string(&JString::from(value))?.into();
            Ok(value)
        })?)
    }
    fn error(&self, message: &str) {
        log::error!("{message}");
        let _ = self.with(|env, obj| {
            let text = env.new_string(message)?;
            env.call_method(
                obj,
                "showError",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&text)],
            )?;
            Ok(())
        });
    }
    fn int(&self, name: &str) -> i32 {
        self.with(|env, obj| env.call_method(obj, name, "()I", &[])?.i())
            .unwrap_or(-2)
    }
    fn call(&self, name: &str) {
        let _ = self.with(|env, obj| {
            env.call_method(obj, name, "()V", &[])?;
            Ok(())
        });
    }
    fn show_menu(&self, chinese: bool, quickbar: bool) {
        let _ = self.with(|env, obj| {
            env.call_method(
                obj,
                "showMenu",
                "(ZZ)V",
                &[JValue::Bool(chinese.into()), JValue::Bool(quickbar.into())],
            )?;
            Ok(())
        });
    }
    fn edit_comment(&self, initial: &str, max: u16, chinese: bool) {
        let _ = self.with(|env, obj| {
            let text = env.new_string(initial)?;
            env.call_method(
                obj,
                "showSaveComment",
                "(Ljava/lang/String;IZ)V",
                &[
                    JValue::Object(&text),
                    JValue::Int(max as i32),
                    JValue::Bool(chinese.into()),
                ],
            )?;
            Ok(())
        });
    }
}
struct App {
    java: Java,
    root: PathBuf,
    window: Option<Arc<Window>>,
    engine: Option<Engine>,
    active: bool,
    last: Instant,
    touch: Option<(u64, Instant, f32, f32, bool)>,
    menu: Option<u64>,
    comment: Option<u64>,
    bar: QuickBar,
}
fn key(engine: &mut Engine, key: InputKey, state: ButtonState) {
    engine.input(InputEvent::Key {
        key,
        state,
        repeat: false,
    });
}
fn back(engine: &mut Engine) {
    if matches!(engine.phase, eden_engine::Phase::Game) {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            engine.input(InputEvent::PointerButton {
                button: PointerButton::Right,
                state,
                click_count: 1,
            });
        }
    } else {
        key(engine, InputKey::Escape, ButtonState::Pressed);
        key(engine, InputKey::Escape, ButtonState::Released);
    }
}
fn run(engine: &mut Engine, bar: &mut QuickBar, action: Option<Action>) {
    let Some(action) = action else {
        return;
    };
    match action {
        Action::ToggleSkip => engine.quick_toggle_skip(),
        Action::ToggleAuto => engine.quick_toggle_auto(),
        Action::TogglePanel => engine.quick_toggle_panel(),
        Action::Backlog => engine.quick_toggle_backlog(),
        Action::Save => engine.quick_open_save(),
        Action::Load => engine.quick_open_load(),
        Action::Config => engine.quick_open_config(),
        Action::Title => engine.quick_return_to_title(),
        Action::StopAdvance => engine.quick_stop_advance(),
        Action::HoldSkip(on) => key(
            engine,
            InputKey::Control,
            if on {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
        ),
        Action::QuickSave => {
            let notice = match engine.quick_slot_save() {
                Ok(()) => Notice::Saved,
                Err(error) => {
                    log::error!("快速存档失败: {error:?}");
                    Notice::SaveFailed
                }
            };
            bar.notify(notice, Instant::now());
        }
        Action::QuickLoad => {
            let notice = match engine.quick_slot_load() {
                Ok(()) => Notice::Loaded,
                Err(error) => {
                    log::error!("快速读档失败: {error:?}");
                    Notice::LoadFailed
                }
            };
            bar.notify(notice, Instant::now());
        }
    }
}
impl App {
    fn back(&mut self) {
        if !self.bar.back(Instant::now()) {
            if let Some(engine) = &mut self.engine {
                back(engine);
            }
        }
    }
    /// 外接键盘。返回键与 Esc 走同一条返回路径。
    fn keyboard(&mut self, logical: &winit::keyboard::Key, pressed: bool, repeat: bool) {
        use winit::keyboard::{Key, NamedKey};
        if matches!(logical, Key::Named(NamedKey::BrowserBack | NamedKey::Escape)) {
            if pressed && !repeat {
                self.back();
            }
            return;
        }
        let Some(e) = &mut self.engine else {
            return;
        };
        let character = match logical {
            Key::Character(value) => value.chars().next().map(|c| c.to_ascii_lowercase()),
            _ => None,
        };
        let space = matches!(logical, Key::Named(NamedKey::Space)) || character == Some(' ');
        // Android 的回车会带上换行字符，winit 因此按字符上报。
        let enter = matches!(logical, Key::Named(NamedKey::Enter))
            || matches!(character, Some('\n' | '\r'));
        if self.bar.dialog_open() {
            if pressed && !repeat && (space || enter) {
                let action = self.bar.confirm();
                run(e, &mut self.bar, action);
            }
            return;
        }
        let status = e.quick_status();
        let story = status.available && !status.backlog;
        if pressed && story && status.panel_hidden && (space || enter) {
            e.quick_toggle_panel();
            return;
        }
        let once = pressed && !repeat;
        match logical {
            Key::Named(NamedKey::F5) => {
                if once && story {
                    run(e, &mut self.bar, Some(Action::QuickSave));
                }
                return;
            }
            Key::Named(NamedKey::F9) => {
                if once && story {
                    run(e, &mut self.bar, Some(Action::QuickLoad));
                }
                return;
            }
            _ => {}
        }
        match character {
            Some('a') => {
                if once && story {
                    e.quick_toggle_auto();
                }
                return;
            }
            Some('h') => {
                if once && story {
                    e.quick_toggle_panel();
                }
                return;
            }
            _ => {}
        }
        let mapped = match logical {
            // 剧情画面里空格与回车一样推进；隐藏文本框用 H。
            _ if space && story => Some(InputKey::Enter),
            _ if space => Some(InputKey::Space),
            _ if enter => Some(InputKey::Enter),
            Key::Named(NamedKey::Control) => Some(InputKey::Control),
            Key::Named(NamedKey::ArrowUp) => Some(InputKey::ArrowUp),
            Key::Named(NamedKey::ArrowDown) => Some(InputKey::ArrowDown),
            Key::Named(NamedKey::PageUp) => Some(InputKey::PageUp),
            Key::Named(NamedKey::PageDown) => Some(InputKey::PageDown),
            _ => None,
        };
        if let Some(mapped) = mapped {
            key(
                e,
                mapped,
                if pressed {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                },
            );
        }
    }
    /// 按当前窗口刷新快捷栏的尺寸，处理长按和超时收起，并交出本帧图层。
    fn draw_quickbar(&mut self, now: Instant) {
        let (Some(w), Some(e)) = (&self.window, &mut self.engine) else {
            return;
        };
        let size = w.inner_size();
        let (lw, lh) = e.logical_size();
        let vp = Viewport::with_logical(size.width, size.height, lw, lh);
        self.bar.set_screen(Screen {
            width: size.width as f32,
            height: size.height as f32,
            density: (w.scale_factor() as f32).max(0.5),
            bar: vp.origin_x.max(0.0),
        });
        if e.take_skip_stopped_unread() {
            self.bar.notify(Notice::UnreadStop, now);
        }
        let action = self.bar.tick(&e.quick_status(), now);
        run(e, &mut self.bar, action);
        let layers = self.bar.layers(&e.quick_status(), now);
        e.renderer.set_overlay(layers);
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let result = (|| -> anyhow::Result<()> {
            let window = Arc::new(
                el.create_window(Window::default_attributes().with_title("Tyranor Next Minori"))?,
            );
            let size = window.inner_size();
            if let Some(engine) = &mut self.engine {
                engine.renderer.resume_surface(window.clone())?;
                engine.resize(size.width, size.height);
                engine.notify_focus_gained();
            } else {
                self.engine = Some(Engine::new(
                    window.clone(),
                    &self.root,
                    size.width.max(1),
                    size.height.max(1),
                )?);

            }
            self.window = Some(window);
            self.active = true;
            self.last = Instant::now();
            Ok(())
        })();
        if let Err(e) = result {
            self.java.error(&format!("{e:#}"));
        }
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.active = false;
        self.touch = None;
        let held = self.bar.cancel();
        if let Some(e) = &mut self.engine {
            run(e, &mut self.bar, held);
            key(e, InputKey::Control, ButtonState::Released);
            e.notify_focus_lost();
            e.flush_progress();
            e.renderer.suspend_surface();
        }
        self.window = None;
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let WindowEvent::KeyboardInput { event, .. } = &event {
            self.keyboard(&event.logical_key, event.state.is_pressed(), event.repeat);
            return;
        }
        let Some(e) = &mut self.engine else {
            return;
        };
        match event {
            WindowEvent::Resized(s) => e.resize(s.width, s.height),
            WindowEvent::Focused(true) => e.notify_focus_gained(),
            WindowEvent::Focused(false) => e.notify_focus_lost(),
            WindowEvent::CloseRequested => e.request_exit(),
            WindowEvent::Touch(t) => {
                let Some(w) = &self.window else {
                    return;
                };
                let size = w.inner_size();
                let (lw, lh) = e.logical_size();
                let vp = Viewport::with_logical(size.width, size.height, lw, lh);
                let phase = match t.phase {
                    TouchPhase::Started => Touch::Down,
                    TouchPhase::Moved => Touch::Move,
                    TouchPhase::Ended => Touch::Up,
                    TouchPhase::Cancelled => Touch::Cancel,
                };
                // 快捷栏用物理像素（可落在黑边里），接管的触摸不再传给游戏画面。
                let reply = self.bar.touch(
                    phase,
                    t.id,
                    t.location.x as f32,
                    t.location.y as f32,
                    &e.quick_status(),
                    Instant::now(),
                );
                if reply.consumed {
                    run(e, &mut self.bar, reply.action);
                    return;
                }
                let x = (t.location.x as f32 - vp.origin_x) / vp.scale;
                let y = (t.location.y as f32 - vp.origin_y) / vp.scale;
                e.input(InputEvent::PointerMoved { x, y });
                match t.phase {
                    TouchPhase::Started if self.touch.is_none() => {
                        self.touch = Some((t.id, Instant::now(), x, y, false))
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        if let Some((id, _, sx, sy, held)) = self.touch.take() {
                            if held {
                                key(e, InputKey::Control, ButtonState::Released);
                            } else if id == t.id
                                && t.phase == TouchPhase::Ended
                                && (x - sx).abs() < 30.0
                                && (y - sy).abs() < 30.0
                            {
                                // 文本框隐藏或快进中，点一下先复原，不推进剧情。
                                let status = e.quick_status();
                                if status.available
                                    && !status.backlog
                                    && !status.choosing
                                    && (status.panel_hidden || status.skip)
                                {
                                    if status.panel_hidden {
                                        e.quick_toggle_panel();
                                    }
                                    e.quick_stop_advance();
                                    return;
                                }
                                let click_count =
                                    if matches!(
                                        e.phase,
                                        eden_engine::Phase::SaveLoad(_)
                                            | eden_engine::Phase::MusicMenu(_)
                                    ) {
                                        2
                                    } else {
                                        1
                                    };
                                for state in [ButtonState::Pressed, ButtonState::Released] {
                                    e.input(InputEvent::PointerButton {
                                        button: PointerButton::Left,
                                        state,
                                        click_count,
                                    });
                                }
                            } else if id == t.id
                                && t.phase == TouchPhase::Ended
                                && e.is_backlog_open()
                                && (y - sy).abs() >= 30.0
                            {
                                let step = if y > sy { 1.0 } else { -1.0 };
                                e.input(InputEvent::WheelSteps { x: 0.0, y: step });
                            }
                        }
                    }
                    TouchPhase::Moved => {
                        if let Some((_, _, sx, sy, held)) = self.touch {
                            if !held
                                && !e.is_backlog_open()
                                && ((x - sx).abs() > 30.0 || (y - sy).abs() > 30.0)
                            {
                                self.touch = None;
                            }
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested if self.active => {
                if let Some(request_id) = self.comment {
                    let result = self.java.int("consumeCommentState");
                    if result != -2 {
                        let comment = if result == 1 {
                            self.java.field("saveComment").ok()
                        } else {
                            None
                        };
                        e.platform_response(PlatformResponse::SaveCommentClosed {
                            request_id,
                            comment,
                        });
                        self.comment = None;
                    }
                }
                if self.java.int("consumeBack") == 1 && !self.bar.back(Instant::now()) {
                    back(e);
                }
                if let Some(id) = self.menu {
                    let result = self.java.int("consumeMenu");
                    if result != -2 {
                        let cmds = [
                            ContextMenuCommand::Save,
                            ContextMenuCommand::Load,
                            ContextMenuCommand::Config,
                            ContextMenuCommand::ToggleAuto,
                            ContextMenuCommand::ToggleSkip,
                            ContextMenuCommand::ReturnToTitle,
                            ContextMenuCommand::Exit,
                        ];
                        e.platform_response(PlatformResponse::ContextMenuClosed {
                            request_id: id,
                            command: usize::try_from(result)
                                .ok()
                                .and_then(|i| cmds.get(i).copied()),
                        });
                        // Item 7 is "回看记录": it is not a context menu command but a
                        // request to open the backlog, so replay it as an Up key press.
                        if result == 7 {
                            for state in [ButtonState::Pressed, ButtonState::Released] {
                                key(e, InputKey::ArrowUp, state);
                            }
                        }
                        // Item 8 toggles the on-screen quick bar (a host setting).
                        if result == 8 {
                            let enabled = !self.bar.enabled();
                            self.bar.set_enabled(enabled, Instant::now());
                        }
                        self.menu = None;
                    }
                }
                if let Some((_, at, _, _, held)) = &mut self.touch {
                    if !*held && at.elapsed() >= Duration::from_millis(500) {
                        key(e, InputKey::Control, ButtonState::Pressed);
                        *held = true;
                    }
                }
                let now = Instant::now();
                e.advance_time(
                    now.duration_since(self.last)
                        .min(Duration::from_millis(100)),
                );
                self.last = now;
                self.draw_quickbar(now);
                let Some(e) = &mut self.engine else {
                    return;
                };
                e.render();
                if let Some(error) = e.take_runtime_error() {
                    self.active = false;
                    self.java.error(&error);
                }
                for req in e.drain_platform_requests() {
                    match req {
                        PlatformRequest::ShowContextMenu { request_id, .. } => {
                            self.menu = Some(request_id);
                            self.java
                                .show_menu(e.quick_status().chinese, self.bar.enabled());
                        }
                        PlatformRequest::EditSaveComment {
                            request_id,
                            initial,
                            max_chars,
                        } => {
                            self.comment = Some(request_id);
                            let chinese = e.quick_status().chinese;
                            self.java.edit_comment(&initial, max_chars, chinese);
                        }
                        PlatformRequest::QueryWindowGeometry => {
                            let size = self
                                .window
                                .as_ref()
                                .map(|w| w.inner_size())
                                .unwrap_or(winit::dpi::PhysicalSize::new(1024, 640));
                            e.platform_response(PlatformResponse::WindowGeometry(
                                eden_engine::WindowGeometry {
                                    x: 0,
                                    y: 0,
                                    width: size.width,
                                    height: size.height,
                                    maximized: false,
                                },
                            ));
                        }
                        PlatformRequest::SetScreenMode { mode } => {
                            e.platform_response(PlatformResponse::ScreenModeApplied {
                                mode,
                                ok: true,
                            })
                        }
                        _ => {}
                    }
                }
                if e.quit {
                    e.finish_saves();
                    self.java.call("finish");
                    el.exit();
                }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if self.active {
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
    }
}
#[no_mangle]
pub fn android_main(android: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("TYN-Minori"),
    );
    let java = Java(android.clone());
    let result = (|| -> anyhow::Result<()> {
        let root = java.field("gameDir")?;
        let save_dir = PathBuf::from(java.field("saveDir")?);
        let language = crate::launch_settings::apply(
            &save_dir,
            &java.field("settingsJson")?,
            &java.field("language")?,
        );
        std::env::set_var("MINORI_SAVE_DIR", &save_dir);
        std::env::set_var("MINORI_LANGUAGE", language);
        std::env::set_var("MINORI_PROFILE", java.field("gameProfile")?);
        std::env::set_var("MINORI_FONT_FILE", java.field("fontPath")?);
        // 影片缓存等写在 HOME 下，留在宿主私有目录，不混进游戏目录的存档。
        std::env::set_var("HOME", java.field("homeDir")?);
        std::env::set_var("VLC_DATA_PATH", "/system/usr/share");
        let mut builder = EventLoop::builder();
        builder.with_android_app(android);
        let el = builder.build()?;
        el.set_control_flow(ControlFlow::Wait);
        // 控件文字固定用内置字体，汉化补丁自带字体可能缺假名或汉字。
        let bar = QuickBar::new(
            GlyphAtlas::from_system()?,
            Some(save_dir.join("quickbar.tsv")),
            Instant::now(),
        );
        let mut app = App {
            java: Java(java.0.clone()),
            root: root.into(),
            window: None,
            engine: None,
            active: false,
            last: Instant::now(),
            touch: None,
            menu: None,
            comment: None,
            bar,
        };
        el.run_app(&mut app)?;
        Ok(())
    })();
    if let Err(e) = result {
        java.error(&format!("{e:#}"));
    }
}
