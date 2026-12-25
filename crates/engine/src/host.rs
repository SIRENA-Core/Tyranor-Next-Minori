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
    pub(crate) inline: crate::inline_ops::Timeline,
    register_cg: bool,
    pending_read: Option<(String, u32)>,
    pub strict_mode: bool,
    pub voice_keys: Rc<Vec<String>>,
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
            inline: Default::default(),
            register_cg: true,
            pending_read: None,
            strict_mode: strict_mode_from_env(),
            voice_keys: Rc::new(Vec::new()),
        }
    }
    pub fn with_voice_keys(mut self, voice_keys: Rc<Vec<String>>) -> Self {
        self.voice_keys = voice_keys;
        self
    }
    fn finish_read(&mut self) {
        if let Some((script, no)) = self.pending_read.take() {
            self.read_history.borrow_mut().mark(&*self.storage, &script, no);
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
    fn play_voice_resolved(&mut self, name: &str, coords: &[i32]) {
        play_line(&mut *self.audio.borrow_mut(), &self.settings.borrow(), &self.voice_keys, name, coords);
    }
}

pub(crate) fn play_line(audio: &mut dyn AudioBackend, settings: &Settings, keys: &[String],
                        name: &str, coords: &[i32]) {
    audio.stop_voice();
    let tail = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let (file, volume, pan) = if let Some(v) = coords.first() {
        (tail.to_owned(), settings.volume_voice * i64::from((*v).clamp(0, 100)) / 100,
         coords.get(1).copied().unwrap_or(0).clamp(-100, 100))
    } else {
        // 原版回看 L1 和 playVoice 都是带方括号的资源名。
        parse_vol_pan(tail, settings.volume_voice)
    };
    let (allowed, key) = settings.voice_allowed(&file, keys);
    if !allowed {
        log::info!("角色配音已静音（key={}，voice={}），跳过播放", key.as_deref().unwrap_or(""), file);
    } else if !settings.mute_voice {
        audio.play_voice(&file, volume, pan);
    }
}
impl Drop for EngineHost {
    fn drop(&mut self) {
        self.finish_script();
    }
}
impl Host for EngineHost {
    fn message(&mut self, msg: &Message, is_read: bool) {
        let body = self.inline.start(&msg.body_text(), &mut self.scene.borrow_mut());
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
            self.play_voice_resolved(&v.name, &v.coords);
        }
    }
    fn message_complete(&self) -> bool {
        self.scene.borrow().message.as_ref().is_none_or(MessageState::done)
    }
    fn capture_view(&self, view: &mut eden_vm::MessageView) {
        let live = self.scene.borrow();
        let settled = self.inline.settled(&live);
        let s = settled.as_ref().unwrap_or(&live);
        view.panel_resource = s.panel_override.clone().unwrap_or_default();
        view.tr_resource = s.tr.mask.clone().unwrap_or_default();
        view.tr_method = s.tr.kind.to_string();
        view.fg = s.fg_prefix.iter().chain(&s.fg_layers)
            .map(|name| crate::image_fx::base_name(name).to_owned()).collect();
        view.fg_x = s.fg_x.to_string();
        view.fg_y = s.fg_y.to_string();
        view.stands = s.visible_stands().into_iter().filter(|st| st.visible)
            .map(|st| eden_vm::ViewStand {
                resource: crate::image_fx::base_name(&st.resource).to_owned(),
                x: st.x, y_off: st.y_off, z: st.z, alpha: st.alpha,
            }).collect();
        view.panel_fade = view.stands.len().to_string();
        if let Some(f) = &s.firefly {
            if f.fading_out {
                view.eff_name = "end".into();
            } else {
                view.eff_name = "Firefly".into();
                view.eff_resource = f.prefix.clone();
                view.eff_count = f.max_count.to_string();
                view.eff_speed = f.base_life.to_string();
            }
        }
    }
    fn finish_message(&mut self) {
        self.inline.advance(&mut self.scene.borrow_mut(), true);
    }
    fn finish_script(&mut self) {
        self.finish_read();
        self.read_history.borrow_mut().flush(&*self.storage);
    }
    fn message_is_read(&mut self, script: &str, no: u32) -> bool {
        if self.pending_read.as_ref().is_none_or(|(s, n)| s != script || *n != no) {
            self.finish_read();
            self.pending_read = Some((script.to_owned(), no));
            // 跨脚本同号不能当成续行。
            if self.scene.borrow().message.as_ref().is_some_and(|m| m.message_no == no) {
                self.scene.borrow_mut().message = None;
            }
        }
        self.read_history.borrow_mut().contains(&*self.storage, script, no)
    }
    fn voice_playing(&self) -> bool {
        !self.settings.borrow().mute_voice && self.audio.borrow().voice_playing()
    }
    fn set_cg_registration(&mut self, enabled: bool) {
        self.register_cg = enabled;
    }
    fn stage(&mut self, s: &Stage) {
        if self.register_cg {
            let mut seen_changed = false;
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
            CharCmd::Order { id, z } => scene.char_order(*id, *z),
            CharCmd::Clear { from, to } => scene.char_clear(*from, *to),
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
        let kind = arg_i(&t.kind);
        let mask = mask.filter(|name| !matches!(kind, 1 | 18) || self.image_loadable(name));
        self.scene.borrow_mut().set_transition(kind, mask, arg_i(&t.frames).max(0) as u32);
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
                self.scene.borrow_mut().end_effect();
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
            "Rain" => self.scene.borrow_mut().start_rain(),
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
                use crate::resource::{ResourceGroup, ResourceState};
                use crate::stage_fx::WalkScroll;
                let spec = e.name2.as_ref().map(ToString::to_string).unwrap_or_default();
                let table = spec.strip_prefix("sync:").and_then(|file| {
                    [ResourceGroup::St, ResourceGroup::Sys, ResourceGroup::Bg].into_iter()
                        .find_map(|g| match self.resources.request_bytes(g, file.trim()) {
                            ResourceState::Ready(bytes) => Some(WalkScroll::parse_sway_table(&bytes)),
                            _ => None,
                        })
                }).unwrap_or_default();
                let mut scene = self.scene.borrow_mut();
                if let [period, speed, ..] = e.ints.as_slice() {
                    let mut walk = WalkScroll::new(arg_i(period), arg_i(speed));
                    walk.set_sync(scene.wscroll2_ratio, table);
                    scene.start_walk(walk);
                } else {
                    scene.end_effect();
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
            self.play_voice_resolved(name, &[]);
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
        self.finish_script();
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
        fn script(&self, name: &str) -> Option<Rc<eden_formats::ScriptIr>> {
            (name == "second.sc").then(|| Rc::new(eden_formats::ScriptIr::parse(".message 7 v @ test")))
        }
        fn pump(&self) {}
    }
    fn host(scene: Rc<RefCell<Scene>>) -> EngineHost {
        EngineHost::new(Rc::new(EmptyResources), scene,
            Rc::new(RefCell::new(crate::audio::NullAudio::default())),
            Rc::new(RefCell::new(CgSeen::default())),
            Rc::new(RefCell::new(Settings::default())))
    }

    #[test]
    fn delayed_expression_survives_serialization_and_single_page_backlog() {
        use eden_formats::save::{SaveFile, read_save_file, write_port_sav};
        let scene = Rc::new(RefCell::new(Scene::default()));
        let script = eden_formats::ScriptIr::parse(concat!(
                ".char load 105 old.png\n.stage front.png bg.png 0 0\n",
                ".char load 106 new.png\n.char blendrate 106 0\n",
                r".message 1 v @ \x{trans,220,106,50,255}\x{trans,240,105,30,0}OK"));
        let mut vm = eden_vm::Vm::new(host(scene.clone()), "a.sc", script.clone());
        for _ in 0..5 { vm.step(); }
        let before = scene.borrow().clone();
        assert!(before.pending_chars.contains_key(&106));
        let copy = vm.host().inline.settled(&before).unwrap();
        assert_eq!(*scene.borrow(), before);
        assert_eq!(copy.active_chars[&106].alpha, 255);
        assert_eq!(copy.active_chars[&105].alpha, 0);
        let mut body = vm.save_data();
        body.variables.push((Scene::ACTIVE_CHARS_SAVE_KEY.into(),ron::to_string(&copy.active_chars).unwrap()));
        let raw = write_port_sav(&SaveFile {header: Default::default(),body});
        let saved = read_save_file(&raw).unwrap();
        let mut loaded = eden_vm::Vm::new(host(Rc::new(RefCell::new(Scene::default()))),
            "a.sc", script);
        loaded.restore_save(&saved.body);
        let restored = Scene::rebuild_from_system(&loaded.system_snapshot());
        assert_eq!(restored.active_chars, copy.active_chars);
        let pages = crate::backlog::BacklogView::new(loaded.backlog().to_vec()).unwrap();
        assert_eq!(pages.scene().fg_layers, ["front.png"]);
        assert!(pages.scene().stands.iter().any(|s| s.resource == "new.png" && s.alpha == 255));
        assert_eq!(pages.current().body, "OK");
        vm.advance_input();
        assert_eq!(scene.borrow().active_chars, copy.active_chars);
    }

    #[test]
    fn actual_stage_is_captured_in_message_and_save() {
        let scene = Rc::new(RefCell::new(Scene::default()));
        let mut vm = eden_vm::Vm::new(host(scene),"a", eden_formats::ScriptIr::parse(
            ".stage front.png bg.png 0 0 left.png 20 right.png 70\n.message 1 v @ test"));
        vm.step();
        vm.step();
        let view = &vm.backlog()[0].view;
        assert_eq!(view.fg, ["front.png"]);
        assert_eq!(view.stands.len(),2);
        let save = vm.save_data();
        assert_eq!(save.backlog[0].get("CT5"), Some("2"));
        assert_eq!(save.backlog[0].get("CT6_1"), Some("right.png"));
    }

    #[test]
    fn noaddcgv_controls_registration_not_rendering() {
        for (prefix,seen) in [("",true),(".set NOADDCGV = 0\n",true),(".set NOADDCGV = 1\n",false)] {
            let scene = Rc::new(RefCell::new(Scene::default()));
            let mut vm = eden_vm::Vm::new(host(scene.clone()),"a",
                eden_formats::ScriptIr::parse(&format!("{prefix}.stage * bg.png 0 0\n.end")));
            while matches!(vm.state(),eden_vm::RunState::Running) { vm.step(); }
            assert!(scene.borrow().bg.is_some());
            assert_eq!(vm.host().cg_seen.borrow().contains("bg.png"),seen);
        }
    }

    #[test]
    fn background_flush_keeps_current_message_unread() {
        let mut h = host(Default::default());
        h.message_is_read("route/a", 1);
        h.message_is_read("route/a", 2);
        h.read_history.borrow_mut().flush(&*h.storage);
        let mut restarted = ReadHistory::default();
        assert!(restarted.contains(&*h.storage, "route/a", 1));
        assert!(!restarted.contains(&*h.storage, "route/a", 2));
    }

    #[test]
    fn read_flags_follow_chain_and_ignore_legacy() {
        let scene = Rc::new(RefCell::new(Scene::default()));
        let h = host(scene.clone());
        let store = h.storage.clone();
        store.write("readflags.bin", &[255; 8192]).unwrap();
        let mut vm = eden_vm::Vm::new(h, "ja/FIRST.sc",
            eden_formats::ScriptIr::parse(".message 7 v @ test\n.chain second.sc"));
        vm.step();
        assert!(!scene.borrow().message.as_ref().unwrap().is_read);
        vm.advance_input();
        assert!(matches!(vm.step(), eden_vm::Step::Chain { .. }));
        vm.step();
        assert!(!scene.borrow().message.as_ref().unwrap().is_read);
        let mut history = ReadHistory::default();
        assert!(history.contains(&*store, "zh/first.sc", 7));
        assert!(!history.contains(&*store, "second.sc", 7));
        drop(vm);
        assert!(ReadHistory::default().contains(&*store, "second.sc", 7));
        assert_eq!(store.read("readflags.bin").unwrap().unwrap(), vec![255;8192]);
    }

    #[test]
    fn voice_mix_reaches_backend_for_script_and_replay() {
        let played = Rc::new(RefCell::new(Vec::new()));
        let mut h = voice_gated_host(played.clone());
        h.settings.borrow_mut().volume_voice = 80;
        for (coords, raw, expected) in [
            (vec![50, -30], "[50,-30]", "40:-30"),
            (vec![25], "[25]", "20:0"),
            (vec![150, 200], "[150,200]", "80:100"),
            (vec![], "", "80:0"),
        ] {
            h.message(&Message { no: 1, body: vec![], speaker: None,
                voice: Some(eden_formats::script::VoiceRef { name: "hot-mix".into(), coords }) }, false);
            h.play_voice_resolved(&format!("hot-mix{raw}"), &[]);
            assert_eq!(*played.borrow(), [expected, expected]);
            played.borrow_mut().clear();
        }
        h.settings.borrow_mut().mute_voice = true;
        h.play_voice_resolved("hot-mix", &[]);
        assert!(played.borrow().is_empty() && !h.voice_playing());
        h.settings.borrow_mut().mute_voice = false;
        h.play_voice_resolved("missing", &[]);
        assert!(!h.voice_playing());
    }

    #[test]
    fn effects_roundtrip_and_stop_independently() {
        use eden_formats::save::{SaveFile, read_save_file, write_port_sav};
        use eden_vm::Vm;
        let load = |vm: &Vm<EngineHost>| {
            let bytes = write_port_sav(&SaveFile { header: Default::default(), body: vm.save_data() });
            let save = read_save_file(&bytes).unwrap();
            Scene::rebuild_from_system(&save.body.variables.into_iter().collect())
        };
        for command in ["CrossFade a:b 5 20", "CrossFade2 a:b 5 20", "Firefly glow 30 6000",
                        "Snow", "SnowH", "Rain", "Snow2 leaf 12 500", "Snow2H leaf 12 500",
                        "Snow2HR leaf 12 -300", "Cutin test.png 20 200"] {
            let scene = Rc::new(RefCell::new(Scene::default()));
            let script = format!(".effect {command}\n.effect2 SnowH\n.effect fadeout\n.effect2 end");
            let mut vm = Vm::new(host(scene.clone()),"test",eden_formats::ScriptIr::parse(&script));
            vm.step();
            vm.step();
            let restored = load(&vm);
            assert_eq!(restored.snow.as_ref().unwrap().particles.len(),50);
            match command.split_whitespace().next().unwrap() {
                "CrossFade" | "CrossFade2" => assert_eq!(restored.cross_fade, scene.borrow().cross_fade),
                "Firefly" => assert_eq!(restored.firefly.unwrap().particles.len(),30),
                "Snow" | "SnowH" => assert_eq!(restored.effect_snow.unwrap().particles.len(),50),
                "Rain" => assert_eq!(restored.rain.unwrap().drops.len(),200),
                "Cutin" => {
                    assert_eq!(restored.effect_cutin, scene.borrow().effect_cutin);
                    for _ in 0..200 { scene.borrow_mut().tick(); }
                    vm.sync_effect_cutin(scene.borrow().effect_cutin.as_ref().map(|c| (c.w,c.h)));
                    assert!(load(&vm).effect_cutin.is_none());
                }
                _ => assert_eq!(restored.snow2, scene.borrow().snow2),
            }
            vm.step();
            let stopped = load(&vm);
            assert!(stopped.firefly.is_none() && stopped.cross_fade.is_none()
                && stopped.snow2.is_none() && stopped.effect_snow.is_none()
                && stopped.rain.is_none()
                && stopped.effect_cutin.is_none() && stopped.snow.is_some());
            vm.step();
            assert!(load(&vm).snow.is_none());
        }
    }

    /// 只记录 `play_voice` 收到的文件名，其余后端调用全部忽略。
    struct RecordingAudio {
        played: Rc<RefCell<Vec<String>>>,
    }
    impl AudioBackend for RecordingAudio {
        fn play_bgm(
            &mut self,
            _name: &str,
            _volume: i64,
            _pan: i32,
            _looping: bool,
            _fade_in: FadeTicks,
            _fade_out: FadeTicks,
            _muted: bool,
        ) {
        }
        fn stop_bgm(&mut self, _fade: FadeTicks) {}
        fn play_se(
            &mut self,
            _name: &str,
            _volume: i64,
            _pan: i32,
            _channel: usize,
            _looping: bool,
            _fade_in: FadeTicks,
            _fade_out: FadeTicks,
            _muted: bool,
        ) {
        }
        fn stop_se(&mut self, _channel: usize, _fade: FadeTicks) {}
        fn play_voice(&mut self, name: &str, _volume: i64, _pan: i32) {
            self.played.borrow_mut().push(if name == "hot-mix" {
                format!("{_volume}:{_pan}")
            } else { name.to_string() });
        }
        fn stop_voice(&mut self) {}
        fn play_aux(&mut self, _name: &str, _volume: i64, _channel: crate::audio::AuxChannel) {}
        fn stop_all(&mut self) {}
        fn start_movie_audio(&mut self, stream: crate::audio::MovieAudioStream, _volume: i64) -> bool {
            stream.discard();
            false
        }
        fn stop_movie_audio(&mut self) {}
        fn bgm_elapsed_secs(&self) -> Option<f32> {
            None
        }
        fn bgm_playing(&self) -> bool {
            false
        }
        fn voice_playing(&self) -> bool {
            false
        }
        fn voice_level(&self) -> f32 {
            0.0
        }
        fn spectrum(&self, out: &mut [f32]) {
            out.fill(0.0);
        }
    }

    /// 12 项角色配音键：首项 `sak`、中项 `ryk`、末项 `etc`。
    const VOICE_KEYS_12: [&str; 12] = [
        "sak", "hot", "rit", "mio", "sio", "ryk", "rei", "yui", "aka", "nna", "rin", "etc",
    ];

    fn voice_gated_host(played: Rc<RefCell<Vec<String>>>) -> EngineHost {
        let keys: Vec<String> = VOICE_KEYS_12.iter().map(|k| k.to_string()).collect();
        let settings = Rc::new(RefCell::new(Settings::default()));
        {
            let mut s = settings.borrow_mut();
            s.ensure_voice_keys(&keys);
            for k in ["sak", "ryk", "etc"] {
                s.set_voice_flag(k, false);
            }
        }
        let audio = Rc::new(RefCell::new(RecordingAudio { played: played.clone() }));
        EngineHost::new(
            Rc::new(EmptyResources),
            Rc::new(RefCell::new(Scene::default())),
            audio,
            Rc::new(RefCell::new(CgSeen::default())),
            settings,
        )
        .with_voice_keys(Rc::new(keys))
    }

    #[test]
    fn character_voice_switches_block_play_voice_by_prefix() {
        let played = Rc::new(RefCell::new(Vec::<String>::new()));
        let mut h = voice_gated_host(played.clone());
        // 关闭的命名角色（首项 sak、中项 ryk、末项 etc）一律不发声。
        for name in ["sak-A01", "ryk-B01", "etc-C01"] {
            h.play_voice(name, &[]);
        }
        assert!(played.borrow().is_empty(), "{:?}", played.borrow());
        // 开启中的命名角色正常播放。
        for name in ["hot-A01", "rit-E01"] {
            h.play_voice(name, &[]);
        }
        assert_eq!(
            *played.borrow(),
            ["hot-A01".to_string(), "rit-E01".to_string()],
            "只有开启中的角色走到 play_voice"
        );

        // 不在命名列表里的前缀归入 etc：etc 关闭时也静音，开启时放行。
        played.borrow_mut().clear();
        for name in ["kur-D01", "mri-D02", "mot-D03"] {
            h.play_voice(name, &[]);
        }
        assert!(played.borrow().is_empty(), "{:?}", played.borrow());
        h.settings.borrow_mut().set_voice_flag("etc", true);
        for name in ["kur-D01", "mri-D02", "mot-D03"] {
            h.play_voice(name, &[]);
        }
        assert_eq!(*played.borrow(), ["kur-D01", "mri-D02", "mot-D03"].map(String::from).to_vec());
        // 关闭的命名角色不受 etc 影响。
        played.borrow_mut().clear();
        h.play_voice("sak-A02", &[]);
        assert!(played.borrow().is_empty());
    }

    #[test]
    fn scripts_play_only_the_voices_their_character_switch_allows() {
        let played = Rc::new(RefCell::new(Vec::<String>::new()));
        let mut vm = eden_vm::Vm::new(
            voice_gated_host(played.clone()),
            "synthetic.sc",
            eden_formats::ScriptIr::parse(".playVoice sak-A01\n.playVoice hot-A02\n.playVoice kur-A03\n.playVoice rit-A04\n.end"),
        );
        let mut steps = 0;
        while vm.step() != eden_vm::Step::Ended {
            steps += 1;
            assert!(steps < 32, "脚本未在预期步数内结束");
        }
        assert_eq!(*played.borrow(), ["hot-A02".to_string(), "rit-A04".to_string()]);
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
