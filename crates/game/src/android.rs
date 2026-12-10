use eden_engine::{
    ButtonState, ContextMenuCommand, Engine, InputEvent, InputKey, PlatformRequest,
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
    fn edit_comment(&self, initial: &str, max: u16) {
        let _ = self.with(|env, obj| {
            let text = env.new_string(initial)?;
            env.call_method(
                obj,
                "showSaveComment",
                "(Ljava/lang/String;I)V",
                &[JValue::Object(&text), JValue::Int(max as i32)],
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
            self.java.error(&format!("引擎初始化失败：{e:#}"));
        }
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.active = false;
        self.touch = None;
        if let Some(e) = &mut self.engine {
            key(e, InputKey::Control, ButtonState::Released);
            e.notify_focus_lost();
            e.renderer.suspend_surface();
        }
        self.window = None;
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(e) = &mut self.engine else {
            return;
        };
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                use winit::keyboard::{Key, NamedKey};
                if matches!(
                    event.logical_key,
                    Key::Named(NamedKey::BrowserBack | NamedKey::Escape)
                ) {
                    if event.state.is_pressed() {
                        back(e);
                    }
                    return;
                }
                let mapped = match event.logical_key {
                    Key::Named(NamedKey::BrowserBack | NamedKey::Escape) => Some(InputKey::Escape),
                    Key::Named(NamedKey::Enter) => Some(InputKey::Enter),
                    Key::Named(NamedKey::Space) => Some(InputKey::Space),
                    Key::Named(NamedKey::Control) => Some(InputKey::Control),
                    Key::Named(NamedKey::F5) => Some(InputKey::F5),
                    Key::Named(NamedKey::F9) => Some(InputKey::F9),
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
                        if event.state.is_pressed() {
                            ButtonState::Pressed
                        } else {
                            ButtonState::Released
                        },
                    );
                }
            }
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
                if self.java.int("consumeBack") == 1 {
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
                e.render();
                if let Some(error) = e.take_runtime_error() {
                    self.active = false;
                    self.java.error(&error);
                }
                for req in e.drain_platform_requests() {
                    match req {
                        PlatformRequest::ShowContextMenu { request_id, .. } => {
                            self.menu = Some(request_id);
                            self.java.call("showMenu");
                        }
                        PlatformRequest::EditSaveComment {
                            request_id,
                            initial,
                            max_chars,
                        } => {
                            self.comment = Some(request_id);
                            self.java.edit_comment(&initial, max_chars);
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
        std::env::set_var("MINORI_SAVE_DIR", java.field("saveDir")?);
        std::env::set_var("MINORI_LANGUAGE", java.field("language")?);
        std::env::set_var("MINORI_PROFILE", java.field("gameProfile")?);
        std::env::set_var("MINORI_FONT_FILE", java.field("fontPath")?);
        std::env::set_var("HOME", java.field("saveDir")?);
        std::env::set_var("VLC_DATA_PATH", "/system/usr/share");
        let mut builder = EventLoop::builder();
        builder.with_android_app(android);
        let el = builder.build()?;
        el.set_control_flow(ControlFlow::Wait);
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
        };
        el.run_app(&mut app)?;
        Ok(())
    })();
    if let Err(e) = result {
        java.error(&format!("启动失败：{e:#}"));
    }
}
