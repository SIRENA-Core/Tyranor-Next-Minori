use crate::audio::{parse_vol_pan, AudioBackend, FadeTicks};
use crate::cgmode::CgSeen;
use crate::read_history::ReadHistory;
use crate::resource::ResourceStore;
use crate::scene::{MessageState, Scene};
use crate::settings::Settings;
use crate::storage::StorageBackend;
use eden_formats::script::{
    Arg, CharCmd, Cutin, Effect, Message, Movie, Panel, PlayBgm, PlaySe, Raw, Rotate, ScrollXf,
    Stage, Transition,
};
use eden_vm::{Host, StageFilters};
use std::cell::RefCell;
use std::rc::Rc;
pub fn strict_mode_from_env() -> bool {
    std::env::var("MINORI_STRICT")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
}
pub struct EngineHost {
    pub resources: Rc<dyn ResourceStore>,
    pub scene: Rc<RefCell<Scene>>,
    pub audio: Rc<RefCell<dyn AudioBackend>>,
    pub cg_seen: Rc<RefCell<CgSeen>>,
    pub settings: Rc<RefCell<Settings>>,
    pub read_history: Rc<RefCell<ReadHistory>>,
    pub storage: Rc<dyn StorageBackend>,
    pub strict_mode: bool,
}
impl EngineHost {
    pub fn new<R: ResourceStore + 'static>(
        resources: Rc<R>,
        scene: Rc<RefCell<Scene>>,
        audio: Rc<RefCell<dyn AudioBackend>>,
        cg_seen: Rc<RefCell<CgSeen>>,
        settings: Rc<RefCell<Settings>>,
    ) -> Self {
        let resources: Rc<dyn ResourceStore> = resources;
        Self::with_read_history(
            resources,
            scene,
            audio,
            cg_seen,
            settings,
            Rc::new(RefCell::new(ReadHistory::default())),
            Rc::new(crate::storage::MemoryStorage::default()),
        )
    }
    pub fn with_read_history(
        resources: Rc<dyn ResourceStore>,
        scene: Rc<RefCell<Scene>>,
        audio: Rc<RefCell<dyn AudioBackend>>,
        cg_seen: Rc<RefCell<CgSeen>>,
        settings: Rc<RefCell<Settings>>,
        read_history: Rc<RefCell<ReadHistory>>,
        storage: Rc<dyn StorageBackend>,
    ) -> Self {
        EngineHost {
            resources,
            scene,
            audio,
            cg_seen,
            settings,
            read_history,
            storage,
            strict_mode: strict_mode_from_env(),
        }
    }
    fn persist_read_history(&self) {
        if let Err(error) = self
            .storage
            .write("readflags.bin", &self.read_history.borrow().to_bytes())
        {
            log::warn!("已读表持久化失败: {error}");
        }
    }
    fn persist_cg_seen(&self) {
        if let Err(error) = self.storage.write("cgseen.tsv", &self.cg_seen.borrow().to_bytes()) {
            log::warn!("CG 解锁集持久化失败: {error}");
        }
    }
    /// 图片能否载入（读取中也算能，失败或缺失算不能）。
    fn image_loadable(&self, name: &str) -> bool {
        use crate::resource::ResourceState;
        !name.is_empty()
            && matches!(self.resources.request_image(name), ResourceState::Ready(_) | ResourceState::Pending)
    }
    fn image_size(&self, name: &str) -> Option<(i32, i32)> {
        use crate::resource::ResourceState;
        match self.resources.request_image(name) {
            ResourceState::Ready(img) => Some((img.logical_w.round() as i32, img.logical_h.round() as i32)),
            _ => None,
        }
    }
    fn effect_cutin(&mut self, e: &Effect) {
        let Some(image) = e.name2.as_ref().map(|n| n.to_string()).filter(|n| !n.is_empty() && n != "*") else {
            log::warn!("effect(Cutin) 缺少图片名，忽略");
            return;
        };
        // 缺省的整数参数按 0 处理（0x50ea30 用 atoi）。
        let hold = e.ints.first().map(arg_i).unwrap_or(0);
        let speed = e.ints.get(1).map(arg_i).unwrap_or(0);
        // 原程序在创建前就登记 CG 已看（0x535c70）；快进时只登记、不创建特效。
        self.cg_seen.borrow_mut().insert(&image);
        self.persist_cg_seen();
        if self.scene.borrow().skip_effects() {
            return;
        }
        let (w, h) = self.image_size(&image).unwrap_or_else(crate::stage_fx::canvas);
        self.scene
            .borrow_mut()
            .start_effect_cutin(crate::stage_fx::EffectCutin::new(&image, w, h, hold, speed));
    }
    fn play_voice_resolved(&mut self, name: &str) {
        self.audio.borrow_mut().stop_voice();
        let tail = name.rsplit('\\').next().unwrap_or(name);
        let s = self.settings.borrow();
        let b = tail.as_bytes();
        let key_len = if b.len() >= 4 && b[3] == b'-' { 3 } else { 2 };
        if b.len() >= key_len && !s.voice_flag(&tail[..key_len].to_ascii_lowercase()) {
            return;
        }
        let (resolved, vol, pan) = parse_vol_pan(tail, s.volume_voice);
        let mute = s.mute_voice;
        drop(s);
        if !mute {
            self.audio.borrow_mut().play_voice(&resolved, vol, pan);
        }
    }
}
impl Host for EngineHost {
    fn message(&mut self, msg: &Message, is_read: bool) {
        let previous = self
            .scene
            .borrow()
            .message
            .as_ref()
            .map(|message| message.message_no);
        if let Some(previous) = previous.filter(|&no| no != msg.no) {
            self.read_history.borrow_mut().mark(previous);
            self.persist_read_history();
        }
        let body = msg.body_text();
        let visible = crate::render::text::visible_chars(&body);
        let speaker = msg.speaker.as_ref().map(|s| s.token());
        let voice = msg.voice.as_ref().map(|v| v.name.clone());
        let mut scene = self.scene.borrow_mut();
        let append = scene
            .message
            .as_ref()
            .is_some_and(|current| current.message_no == msg.no);
        if append {
            if let Some(current) = &mut scene.message {
                current.append_text(&body, visible, speaker, voice);
            }
        } else {
            scene.message = Some(MessageState {
                message_no: msg.no,
                speaker,
                revealed: 0,
                char_timer: 0,
                visible_total: visible,
                is_read,
                char_interval: if is_read {
                    self.settings.borrow().message_speed_read
                } else {
                    self.settings.borrow().message_speed_tbr
                }
                    .clamp(0, 100) as u32 / crate::scene::MESSAGE_SPEED_DIV,
                voice,
                pauses: crate::render::text::pause_points(&body),
                pause_cursor: 0,
                body,
            });
        }
        drop(scene);
        if let Some(v) = &msg.voice {
            self.play_voice_resolved(&v.name);
        }
    }
    fn message_complete(&self) -> bool {
        self.scene.borrow().message.as_ref().is_none_or(MessageState::done)
    }
    fn message_is_read(&self, message_no: u32) -> bool {
        self.read_history.borrow().contains(message_no)
    }
    fn voice_playing(&self) -> bool {
        self.audio.borrow().voice_playing()
    }
    fn stage(&mut self, s: &Stage) {
        let mut seen_changed = false;
        {
            let mut seen = self.cg_seen.borrow_mut();
            let bg_name = s.file.to_string();
            if !bg_name.is_empty() && bg_name != "*" {
                seen.insert(&bg_name);
                seen_changed = true;
            }
            if let Some(native) = &s.native {
                for layer in [
                    &native.foreground.main,
                    &native.foreground.second,
                    &native.foreground.third,
                    &native.foreground.plus,
                ]
                .into_iter()
                .flatten()
                {
                    seen.insert(layer);
                    seen_changed = true;
                }
            }
            if seen_changed {
                if let Err(error) = self.storage.write("cgseen.tsv", &seen.to_bytes()) {
                    log::warn!("CG 解锁集持久化失败: {error}");
                }
            }
        }
        if let Some(native) = &s.native {
            self.scene.borrow_mut().stage_native(native);
        } else {
            let name = s.file.to_string();
            self.scene.borrow_mut().stage(&name, arg_i(&s.x), arg_i(&s.y));
        }
    }
    fn char_cmd(&mut self, c: &CharCmd) {
        let mut scene = self.scene.borrow_mut();
        match c {
            CharCmd::Named { command, .. } => scene.named_layer(command),
            CharCmd::Load { id, file, position } => scene.char_load_ex(*id, file, *position),
            CharCmd::Pos { id, x, y } => scene.char_pos(*id, *x, *y),
            CharCmd::Keep { id } => scene.char_keep(*id),
            CharCmd::Order2 { id, z } => scene.char_order2(*id, *z),
            CharCmd::Available { id } => scene.char_available(*id),
            CharCmd::BlendRate { target, rate } => scene.char_blendrate(target, *rate),
            CharCmd::Visible { target, visible } => scene.char_visible(target, *visible),
            CharCmd::MoveOfs { id, dx, dy, duration, target_alpha } => {
                scene.char_moveofs(*id, *dx, *dy, *duration, *target_alpha)
            }
            CharCmd::Movie { target, file } => {
                scene.char_movie(target, file);
            }
            CharCmd::Seq { id, play, count, fps, .. } => scene.char_seq(*id, *play, *count, *fps),
            CharCmd::Other { subcmd, .. } => {
                log::warn!("跳过未实现的 .char 子命令: {subcmd}");
            }
        }
    }
    fn transition(&mut self, t: &Transition) {
        let mask = match &t.mask {
            Arg::Star | Arg::Int(_) => None,
            Arg::Word(w) => Some(w.clone()),
        };
        self.scene
            .borrow_mut()
            .set_transition(arg_i(&t.kind), mask, arg_i(&t.frames).max(0) as u32);
    }
    fn scroll_vh(&mut self, vertical: bool, a: i64, b: i64) {
        self.scene.borrow_mut().scroll_vh(vertical, a, b);
    }
    fn scroll(&mut self, x: i64, y: i64, n: i64) {
        self.scene.borrow_mut().scroll_xy(x, y, n);
    }
    fn scroll_xf(&mut self, s: &ScrollXf) {
        self.scene.borrow_mut().scroll_xf(s);
    }
    fn end_scroll(&mut self, flag: bool) -> bool {
        self.scene.borrow_mut().end_scroll(flag)
    }
    fn shake_screen(&mut self, mode: &str, a: i64, b: i64) {
        self.scene.borrow_mut().shake_screen(mode, a, b);
    }
    fn effect(&mut self, e: &Effect) {
        match e.name.to_string().as_str() {
            "CrossFade" | "CrossFade2" => {
                let mut scene = self.scene.borrow_mut();
                scene.end_effect();
                if let Some((list, [step, interval])) = e.name2.as_ref().zip(e.ints.get(..2)) {
                    scene.cross_fade = crate::scene::BackgroundCrossFade::parse(
                        &list.to_string(), arg_i(step), arg_i(interval),
                    );
                }
            }
            "Firefly" => {
                let prefix = e
                    .name2
                    .as_ref()
                    .map(|name| name.to_string())
                    .filter(|s| !s.is_empty() && s != "*")
                    .unwrap_or_else(|| "Firefly".into());
                let count = e.ints.first().map(arg_i).unwrap_or(45);
                let life = e.ints.get(1).map(arg_i).unwrap_or(6000);
                self.scene.borrow_mut().start_firefly_prefix(&prefix, count, life);
            }
            // ef first 0x50be70 / latter 0x46002d：固定 50 个粒子，参数不读。
            "Snow" | "SnowH" => self.scene.borrow_mut().start_effect_snow(),
            name @ ("Snow2" | "Snow2H" | "Snow2HR") => {
                let prefix = e.name2.as_ref().map(|n| n.to_string()).unwrap_or_default();
                let count = e.ints.first().map(arg_i).unwrap_or(0);
                let speed = e.ints.get(1).map(arg_i).unwrap_or(0);
                match crate::stage_fx::Snow2Effect::new(name, &prefix, count, speed) {
                    Some(effect) => self.scene.borrow_mut().start_snow2(effect),
                    None => log::warn!("effect({name}) 参数无效：{prefix} {count} {speed}"),
                }
            }
            "Cutin" => self.effect_cutin(e),
            "WScroll2" => {
                let mut scene = self.scene.borrow_mut();
                scene.end_effect();
                if let [period, speed, ..] = e.ints.as_slice() {
                    scene.walk = Some(crate::stage_fx::WalkScroll::new(arg_i(period), arg_i(speed)));
                }
            }
            "WScrollST" => {
                let spec = e.name2.as_ref().map(ToString::to_string).unwrap_or_default();
                let mut parts = spec.split(',');
                let prefix = parts.next().unwrap_or("").trim();
                let char_prefix = parts.next().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
                let table_name = parts.next().map(str::trim).filter(|s| !s.is_empty() && *s != "*");
                let overlay = (!prefix.is_empty() && prefix != "*").then(|| {
                    ["_sc.png", "_ov.png", "_ml.png", "_ad.png"]
                        .into_iter()
                        .map(|suf| format!("{prefix}{suf}"))
                        .find(|cand| self.image_loadable(cand))
                }).flatten();
                let sway_table = table_name
                    .and_then(|name| {
                        use crate::resource::{ResourceGroup, ResourceState};
                        for group in [ResourceGroup::St, ResourceGroup::Sys, ResourceGroup::Bg] {
                            if let ResourceState::Ready(bytes) = self.resources.request_bytes(group, name) {
                                return Some(crate::stage_fx::WalkScroll::parse_sway_table(&bytes));
                            }
                        }
                        None
                    })
                    .unwrap_or_default();
                let period = e.ints.first().map(arg_i).unwrap_or(150);
                let speed = e.ints.get(1).map(arg_i).unwrap_or(0);
                let mut scene = self.scene.borrow_mut();
                scene.end_effect();
                let ratio = scene.wscroll2_ratio;
                scene.walk = Some(crate::stage_fx::WalkScroll::new_st(
                    prefix,
                    char_prefix,
                    overlay,
                    sway_table,
                    period,
                    speed,
                    ratio,
                ));
            }
            "fadeout" => self.scene.borrow_mut().fadeout_effect(),
            "end" | "*" => self.scene.borrow_mut().end_effect(),
            other => {
                log::debug!("effect({other}) 暂无粒子覆盖，继续执行");
            }
        }
    }
    fn effect2(&mut self, e: &Effect) {
        match e.name.to_string().as_str() {
            "SnowH" | "Snow" => self.scene.borrow_mut().start_snow(),
            "fadeout" => self.scene.borrow_mut().fadeout_snow(),
            "end" | "*" => self.scene.borrow_mut().end_effect2(),
            other => {
                log::debug!("effect2({other}) 暂无特效实现，继续执行");
            }
        }
    }
    fn play_bgm(&mut self, p: &PlayBgm) {
        let fade_in = positive_ticks(p.fade_in());
        let fade_out = positive_ticks(p.fade_out());
        if p.file == Arg::Star {
            let mut audio = self.audio.borrow_mut();
            if p.secondary { audio.stop_bgm2(fade_out); } else { audio.stop_bgm(fade_out); }
        } else {
            let s = self.settings.borrow();
            let (name, _, pan) = parse_vol_pan(&p.file.to_string(), 100);
            let vol = p.volume() * s.volume_bgm / 100;
            let mute = s.mute_bgm;
            drop(s);
            let mut audio = self.audio.borrow_mut();
            if p.secondary {
                audio.play_bgm2(&name, vol, pan, fade_in, fade_out, mute);
            } else {
                audio.play_bgm(&name, vol, pan, true, fade_in, fade_out, mute);
            }
        }
    }
    fn play_se(&mut self, p: &PlaySe) {
        let looping = p.looping();
        let fade_in = positive_ticks(p.fade_in());
        let fade_out = positive_ticks(p.fade_out());
        if p.file == Arg::Star {
            self.audio.borrow_mut().stop_se(p.channel_index(), fade_out);
            return;
        }
        let s = self.settings.borrow();
        let file = p.file.to_string();
        let (base, mute) = s.se_mix(&file);
        let (name, vol, pan) = parse_vol_pan(&file, base);
        drop(s);
        self.audio
            .borrow_mut()
            .play_se(&name, vol, pan, p.channel_index(), looping, fade_in, fade_out, mute);
    }
    fn play_voice(&mut self, name: &str, _rest: &[Arg]) {
        if name != "*" {
            self.play_voice_resolved(name);
        } else {
            self.audio.borrow_mut().stop_voice();
        }
    }
    fn movie(&mut self, m: &Movie) {
        let request = crate::scene::MovieRequest {
            file: m.file.to_string(),
            width: m.w.as_ref().map_or(1024, |arg| arg.script_int(1024)) as i32,
            height: m.h.as_ref().map_or(640, |arg| arg.script_int(640)) as i32,
            skip_allowed: m.skip.as_ref().and_then(Arg::as_flag).unwrap_or(true),
            x: m.x.as_ref().map_or(0, |arg| arg.script_int(0)) as i32,
            y: m.y.as_ref().map_or(0, |arg| arg.script_int(0)) as i32,
            audio: m.audio.as_ref().map(|audio| audio.file.to_string()).filter(|name| name != "*"),
        };
        log::info!(
            "movie: {} rect=({},{},{},{}) skip={} audio={:?}", request.file, request.x, request.y,
            request.width, request.height, request.skip_allowed, request.audio
        );
        self.scene.borrow_mut().movie = Some(crate::scene::MovieState::Pending(request));
    }
    fn panel(&mut self, p: &Panel) -> bool {
        let Some(mode) = p.args.first() else {
            return self.scene.borrow_mut().set_panel_with_override(0, -1, None);
        };
        let speed = p.args.get(1).map_or(-1, |a| a.script_int(-1));
        let override_img = p
            .args
            .get(2)
            .map(|a| a.to_string())
            .filter(|s| !s.is_empty() && s != "*");
        self.scene
            .borrow_mut()
            .set_panel_with_override(arg_i(mode), speed, override_img)
    }
    fn pragma(&mut self, name: &str) {
        log::debug!("pragma: {name}");
    }
    fn end(&mut self) {
        if let Some(no) = self
            .scene
            .borrow()
            .message
            .as_ref()
            .map(|message| message.message_no)
        {
            self.read_history.borrow_mut().mark(no);
            self.persist_read_history();
        }
        log::info!("脚本结束（.end）");
    }
    fn load_script(&mut self, name: &str) -> Option<eden_formats::ScriptIr> {
        let key = name.to_ascii_lowercase();
        let script = self.resources.script(&key).map(|ir| eden_formats::ScriptIr {
            nodes: ir.nodes.clone(),
        });
        if script.is_none() {
            let error = format!("Minori 无法加载脚本 {name}：缺少资源、解码失败或 include 不完整。");
            log::error!("{error}");
            self.scene.borrow_mut().runtime_error.get_or_insert(error);
        }
        script
    }
    fn script_edition(&self) -> char {
        if self.settings.borrow().mode_nnl != 0 { 'e' } else { 'j' }
    }
    fn stage_filters(&mut self, filters: &StageFilters) {
        self.scene.borrow_mut().filters = filters.clone();
    }
    fn frame(&mut self, file: &str) {
        let mut scene = self.scene.borrow_mut();
        scene.frame = (!file.is_empty() && file != "*").then(|| file.to_owned());
    }
    fn cutin(&mut self, c: &Cutin) {
        let exists = |name: &str| self.image_loadable(name);
        let mut scene = self.scene.borrow_mut();
        match c {
            Cutin::Load(name) => {
                if !scene.cutin.load(name, exists) {
                    log::debug!("cutin load {name}：图片载入失败，按原程序不缓存");
                }
            }
            Cutin::Present(name) => scene.cutin.present(name, exists),
            Cutin::Release(name) => scene.cutin.release(name),
            Cutin::ReleaseAll => scene.cutin.release_all(),
        }
    }
    fn rotate_fg(&mut self, r: &Rotate) {
        crate::stage_fx::FgRotation::command(&mut self.scene.borrow_mut().rotation, r);
    }
    fn local_var_set(&mut self, name: &str, value: &str) {
        if name == "finderCounter" {
            let seconds = value.trim().parse::<i64>().unwrap_or(0);
            let mut scene = self.scene.borrow_mut();
            scene.finder.set_seconds(seconds);
            scene.finder_written = scene.finder.seconds();
        } else if name == "wscroll2Ratio" {
            if let Ok(ratio) = value.trim().parse::<i64>() {
                self.scene.borrow_mut().wscroll2_ratio = if ratio >= 1 { ratio } else { 5 };
            }
        }
    }
    fn unknown(&mut self, raw: &Raw) {
        if self.strict_mode {
            let message = format!("Minori 未实现脚本指令：{}。严格模式已暂停推进，请提供日志以补充该指令支持。", raw.tag);
            log::error!("{message}");
            self.scene.borrow_mut().runtime_error.get_or_insert(message);
        } else {
            log::warn!("Minori 跳过未实现脚本指令（优雅降级）：{}", raw.tag);
        }
    }
}
fn arg_i(a: &Arg) -> i64 {
    a.to_string().parse().unwrap_or(0)
}
fn positive_ticks(n: i64) -> FadeTicks {
    (n >= 1).then_some(n)
}
#[cfg(test)]
mod unsupported_script_tests {
    use super::*;
    use crate::resource::{ResourceGroup, ResourceState};
    struct EmptyResources;
    impl ResourceStore for EmptyResources {
        fn request_bytes(&self, _: ResourceGroup, _: &str) -> ResourceState<Rc<[u8]>> { ResourceState::Missing }
        fn request_image(&self, _: &str) -> ResourceState<Rc<crate::vfs::Image>> { ResourceState::Missing }
        fn script(&self, _: &str) -> Option<Rc<eden_formats::ScriptIr>> { None }
        fn pump(&self) {}
    }
    fn host(scene: Rc<RefCell<Scene>>) -> EngineHost {
        EngineHost::new(Rc::new(EmptyResources), scene,
            Rc::new(RefCell::new(crate::audio::NullAudio::default())),
            Rc::new(RefCell::new(CgSeen::default())),
            Rc::new(RefCell::new(Settings::default())))
    }
    #[test]
    fn an_unknown_game_instruction_degrades_gracefully_by_default_and_halts_in_strict_mode() {
        let scene = Rc::new(RefCell::new(Scene::default()));
        let mut h = host(scene.clone());
        h.strict_mode = false;
        let mut vm = eden_vm::Vm::new(h, "synthetic.sc",
            eden_formats::ScriptIr::parse(".future_command 1\n.set ok = 1\n.end"));
        vm.step();
        assert!(scene.borrow().runtime_error.is_none());
        vm.step();
        assert_eq!(vm.locals().get("ok").map(String::as_str), Some("1"));

        let strict_scene = Rc::new(RefCell::new(Scene::default()));
        let mut sh = host(strict_scene.clone());
        sh.strict_mode = true;
        let mut svm = eden_vm::Vm::new(sh, "synthetic.sc",
            eden_formats::ScriptIr::parse(".future_command 1\n.end"));
        svm.step();
        assert!(strict_scene.borrow().runtime_error.as_deref().unwrap().contains("future_command"));
    }
    #[test]
    fn missing_chain_target_is_a_visible_fault() {
        let scene = Rc::new(RefCell::new(Scene::default()));
        let mut vm = eden_vm::Vm::new(host(scene.clone()), "synthetic.sc",
            eden_formats::ScriptIr::parse(".chain absent.sc"));
        vm.step();
        assert!(scene.borrow().runtime_error.as_deref().unwrap().contains("absent.sc"));
    }
}
