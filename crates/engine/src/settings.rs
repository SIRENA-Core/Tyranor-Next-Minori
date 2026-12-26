use std::collections::BTreeMap;
use std::path::PathBuf;
#[cfg(not(feature = "player"))]
thread_local! {
    static HSE_LOCAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
#[cfg(feature = "player")]
static HSE_CHANNEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// 由引擎在启动时按游戏 exe 是否带 `volumeHSE` 设置键来开关（genesis 的设置页第 4 行
/// 就是 H 场景音效音量，exe 里还有 `hse_` 前缀串和 `config\testHSE.wav`）。
pub fn set_hse_channel(on: bool) {
    #[cfg(not(feature = "player"))]
    HSE_LOCAL.set(on);
    #[cfg(feature = "player")]
    HSE_CHANNEL.store(on, std::sync::atomic::Ordering::Relaxed);
}
pub fn hse_channel() -> bool {
    #[cfg(not(feature = "player"))]
    return HSE_LOCAL.get();
    #[cfg(feature = "player")]
    HSE_CHANNEL.load(std::sync::atomic::Ordering::Relaxed)
}
/// 去掉目录和 `,音量,声像` 参数后，文件名是否以 `hse_` 开头（不分大小写）。
pub fn is_hse_file(file: &str) -> bool {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    base.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("hse_"))
}
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub message_speed_tbr: i64,
    pub message_speed_read: i64,
    pub message_speed_autoplay: i64,
    pub fontname: String,
    pub play_mode: i64,
    /// 演出脚本版本：0 = 初版（`[j]` 行），非 0 = 优化版（`[e]` 行，原程序默认）。
    pub mode_nnl: i64,
    pub screen_mode: i64,
    pub screen_effect: i64,
    pub animation: i64,
    pub shadow: i64,
    pub skip_showing: i64,
    pub backlog_voice_playback: i64,
    pub stop_voice_at_next: i64,
    pub progress_in_background: i64,
    pub volume_bgm: i64,
    pub volume_voice: i64,
    pub volume_se: i64,
    /// H 场景音效音量（genesis 等作品设置页第 4 行，键名 volumeHSE）。
    pub volume_hse: i64,
    pub full_screen_mode: i64,
    pub set_window_priority: i64,
    pub mute_bgm: bool,
    pub mute_voice: bool,
    pub mute_se: bool,
    pub mute_hse: bool,
    pub quick_save_file_number: i64,
    pub last_save_page_number: i64,
    pub auto_save_cycle: i64,
    pub auto_save_backlog_limit: i64,
    pub bg_cache_count: i64,
    pub st_cache_count: i64,
    pub effect_draw_interval: i64,
    pub transition_draw_interval: i64,
    pub scroll_draw_interval: i64,
    pub shake_draw_interval: i64,
    pub joystick_usage: i64,
    pub blt_once: i64,
    pub cursor_control: i64,
    pub cls: i64,
    pub stretch_acc: i64,
    pub stretch_aa: i64,
    /// 单角色配音开关表（键为原程序角色前缀或 `voiceN`，缺省视为 true）。
    /// 保留任意数量的角色键，兼容 5/7/8/10/12 项及更多作品。
    pub voice_flags: BTreeMap<String, bool>,
    pub window_x: i64,
    pub window_y: i64,
    pub window_width: i64,
    pub window_height: i64,
    pub window_mode: i64,
}
/// 默认角色语音键（用于无 PE 且无 voice.paz 推导时的回退；前 8 项为 eden* 语音前缀）。
pub const VOICE_KEYS: [&str; 10] = [
    "sio",
    "ryo",
    "eri",
    "ina",
    "rav",
    "may",
    "nat",
    "etc",
    "voice9",
    "voice10",
];

/// 提取语音文件名中的角色前缀（去掉目录与 `,音量,声像` 参数后，取首个 `-` / `_` 前的 ASCII 字母串小写；
/// 无分隔符时若开头至少 3 个 ASCII 字母则取前 3 字节）。
pub fn voice_file_prefix(file: &str) -> Option<String> {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let name = base.split(',').next().unwrap_or(base).trim();
    if name.is_empty() {
        return None;
    }
    if let Some(pos) = name.find(['-', '_']) {
        let head = &name[..pos];
        if (2..=12).contains(&head.len()) && head.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Some(head.to_ascii_lowercase());
        }
    }
    let b = name.as_bytes();
    let len = if b.len() >= 3 && b[..3].iter().all(|c| c.is_ascii_alphabetic()) {
        3
    } else if b.len() >= 2 && b[..2].iter().all(|c| c.is_ascii_alphabetic()) {
        2
    } else {
        return None;
    };
    Some(name[..len].to_ascii_lowercase())
}

fn is_voice_setting_key(k: &str) -> bool {
    if !(2..=12).contains(&k.len()) {
        return false;
    }
    if k.bytes().all(|b| b.is_ascii_lowercase()) {
        return true;
    }
    k.strip_prefix("voice")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// 按下标取当前作品的角色语音键名（超出已知列表时回退为 `voice{i+1}`）。
pub fn voice_key_at(active_keys: &[String], index: usize) -> String {
    if let Some(k) = active_keys.get(index) {
        return k.clone();
    }
    if active_keys.is_empty() {
        if let Some(&k) = VOICE_KEYS.get(index) {
            return k.to_string();
        }
    }
    format!("voice{}", index + 1)
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            message_speed_tbr: 50,
            message_speed_read: 50,
            message_speed_autoplay: 50,
            fontname: "ＭＳ Ｐゴシック".into(),
            play_mode: 1,
            mode_nnl: 1,
            screen_mode: 0,
            screen_effect: 1,
            animation: 1,
            shadow: 1,
            skip_showing: 1,
            backlog_voice_playback: 1,
            stop_voice_at_next: 0,
            progress_in_background: 0,
            volume_bgm: 100,
            volume_voice: 100,
            volume_se: 100,
            volume_hse: 100,
            full_screen_mode: -1,
            set_window_priority: 0,
            mute_bgm: false,
            mute_voice: false,
            mute_se: false,
            mute_hse: false,
            quick_save_file_number: 1,
            last_save_page_number: 0,
            auto_save_cycle: 200,
            auto_save_backlog_limit: 100,
            bg_cache_count: 3,
            st_cache_count: 10,
            effect_draw_interval: 10,
            transition_draw_interval: 5,
            scroll_draw_interval: 2,
            shake_draw_interval: 3,
            joystick_usage: 1,
            blt_once: 1,
            cursor_control: 0,
            cls: 0,
            stretch_acc: 1,
            stretch_aa: 1,
            voice_flags: BTreeMap::new(),
            window_x: 0,
            window_y: 0,
            window_width: 0,
            window_height: 0,
            window_mode: 0,
        }
    }
}
pub fn settings_path() -> PathBuf {
    crate::engine::Engine::save_dir().join("settings.tsv")
}
impl Settings {
    pub fn load_or_default() -> Settings {
        Settings::load(&settings_path())
    }
    pub fn persist(&self) {
        self.save(&settings_path());
    }
    pub fn load(path: &std::path::Path) -> Settings {
        std::fs::read(path)
            .ok()
            .map_or_else(Settings::default, |bytes| Settings::from_bytes(&bytes))
    }
    pub fn from_bytes(bytes: &[u8]) -> Settings {
        let mut s = Settings::default();
        let text = String::from_utf8_lossy(bytes);
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            let n = || v.parse::<i64>().unwrap_or(0);
            match k {
                "messageSpeedTBR" => s.message_speed_tbr = n(),
                "messageSpeedRead" => s.message_speed_read = n(),
                "messageSpeedAutoPlay" => s.message_speed_autoplay = n(),
                "fontname" => s.fontname = v.to_string(),
                "playMode" => s.play_mode = n(),
                "modeNNL" => s.mode_nnl = n(),
                "screenMode" => s.screen_mode = n(),
                "screenEffect" => s.screen_effect = n(),
                "animation" => s.animation = n(),
                "shadow" => s.shadow = n(),
                "skipShowing" => s.skip_showing = n(),
                "backlogVoicePlayback" => s.backlog_voice_playback = n(),
                "stopVoiceAtNext" => s.stop_voice_at_next = n(),
                "progressInBackground" => s.progress_in_background = n(),
                "volumeBGM" => s.volume_bgm = n(),
                "volumeVoice" => s.volume_voice = n(),
                "volumeSE" => s.volume_se = n(),
                "volumeHSE" => s.volume_hse = n(),
                "fullScreenMode" => s.full_screen_mode = n(),
                "setWindowPriority" => s.set_window_priority = n(),
                "muteBGM" => s.mute_bgm = n() != 0,
                "muteVoice" => s.mute_voice = n() != 0,
                "muteSE" => s.mute_se = n() != 0,
                "muteHSE" => s.mute_hse = n() != 0,
                "quickSaveFileNumber" => s.quick_save_file_number = n(),
                "lastSavePageNumber" => s.last_save_page_number = n(),
                "autoSaveCycle" => s.auto_save_cycle = n(),
                "autoSaveBacklogLimit" => s.auto_save_backlog_limit = n(),
                "bgCacheCount" => s.bg_cache_count = n(),
                "stCacheCount" => s.st_cache_count = n(),
                "effectDrawInterval" => s.effect_draw_interval = n(),
                "transitionDrawInterval" => s.transition_draw_interval = n(),
                "scrollDrawInterval" => s.scroll_draw_interval = n(),
                "shakeDrawInterval" => s.shake_draw_interval = n(),
                "joystickUsage" => s.joystick_usage = n(),
                "bltOnce" => s.blt_once = n(),
                "cursorControl" => s.cursor_control = n(),
                "cls" => s.cls = n(),
                "stretchAcc" => s.stretch_acc = n(),
                "stretchAA" => s.stretch_aa = n(),
                "windowXpos" => s.window_x = n(),
                "windowYpos" => s.window_y = n(),
                "windowWidth" => s.window_width = n(),
                "windowHeight" => s.window_height = n(),
                "windowMode" => s.window_mode = n(),
                _ => {
                    if is_voice_setting_key(k) {
                        if let Ok(val) = v.parse::<i64>() {
                            s.voice_flags.insert(k.to_string(), val != 0);
                        }
                    }
                }
            }
        }
        s
    }
    pub fn save(&self, path: &std::path::Path) {
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(path));
        let _ = std::fs::write(path, self.to_bytes());
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        fn line(out: &mut String, k: &str, v: i64) {
            out.push_str(k);
            out.push('=');
            out.push_str(&v.to_string());
            out.push('\n');
        }
        let mut out = String::new();
        line(&mut out, "messageSpeedTBR", self.message_speed_tbr);
        line(&mut out, "messageSpeedRead", self.message_speed_read);
        line(&mut out, "messageSpeedAutoPlay", self.message_speed_autoplay);
        if !self.fontname.is_empty() {
            out.push_str("fontname=");
            out.push_str(&self.fontname);
            out.push('\n');
        }
        line(&mut out, "playMode", self.play_mode);
        line(&mut out, "modeNNL", self.mode_nnl);
        line(&mut out, "screenMode", self.screen_mode);
        line(&mut out, "screenEffect", self.screen_effect);
        line(&mut out, "animation", self.animation);
        line(&mut out, "shadow", self.shadow);
        line(&mut out, "skipShowing", self.skip_showing);
        line(&mut out, "backlogVoicePlayback", self.backlog_voice_playback);
        line(&mut out, "stopVoiceAtNext", self.stop_voice_at_next);
        line(&mut out, "progressInBackground", self.progress_in_background);
        line(&mut out, "volumeBGM", self.volume_bgm);
        line(&mut out, "volumeVoice", self.volume_voice);
        line(&mut out, "volumeSE", self.volume_se);
        line(&mut out, "volumeHSE", self.volume_hse);
        line(&mut out, "fullScreenMode", self.full_screen_mode);
        line(&mut out, "setWindowPriority", self.set_window_priority);
        line(&mut out, "muteBGM", self.mute_bgm as i64);
        line(&mut out, "muteVoice", self.mute_voice as i64);
        line(&mut out, "muteSE", self.mute_se as i64);
        line(&mut out, "muteHSE", self.mute_hse as i64);
        line(&mut out, "quickSaveFileNumber", self.quick_save_file_number);
        line(&mut out, "lastSavePageNumber", self.last_save_page_number);
        line(&mut out, "autoSaveCycle", self.auto_save_cycle);
        line(&mut out, "autoSaveBacklogLimit", self.auto_save_backlog_limit);
        line(&mut out, "bgCacheCount", self.bg_cache_count);
        line(&mut out, "stCacheCount", self.st_cache_count);
        line(&mut out, "effectDrawInterval", self.effect_draw_interval);
        line(&mut out, "transitionDrawInterval", self.transition_draw_interval);
        line(&mut out, "scrollDrawInterval", self.scroll_draw_interval);
        line(&mut out, "shakeDrawInterval", self.shake_draw_interval);
        line(&mut out, "joystickUsage", self.joystick_usage);
        line(&mut out, "bltOnce", self.blt_once);
        line(&mut out, "cursorControl", self.cursor_control);
        line(&mut out, "cls", self.cls);
        line(&mut out, "stretchAcc", self.stretch_acc);
        line(&mut out, "stretchAA", self.stretch_aa);
        line(&mut out, "windowXpos", self.window_x);
        line(&mut out, "windowYpos", self.window_y);
        line(&mut out, "windowWidth", self.window_width);
        line(&mut out, "windowHeight", self.window_height);
        line(&mut out, "windowMode", self.window_mode);
        for (k, &on) in &self.voice_flags {
            line(&mut out, k, on as i64);
        }
        out.into_bytes()
    }
    /// 某个 `.playSE` 文件实际使用的（音量, 静音）。作品有 H 场景音效设置（见
    /// [`set_hse_channel`]）时，文件名以 `hse_` 开头的音效走 volumeHSE/muteHSE，
    /// 其余及没有这项设置的作品都走普通音效。
    pub fn se_mix(&self, file: &str) -> (i64, bool) {
        self.se_mix_with(file, hse_channel())
    }
    pub fn se_mix_with(&self, file: &str, hse_channel: bool) -> (i64, bool) {
        if hse_channel && is_hse_file(file) {
            (self.volume_hse, self.mute_hse)
        } else {
            (self.volume_se, self.mute_se)
        }
    }
    /// 确保 `active_keys` 中的角色键都已登记在 `voice_flags`（缺省为 `true`），便于落盘完整持久化。
    pub fn ensure_voice_keys(&mut self, active_keys: &[String]) {
        for k in active_keys {
            self.voice_flags.entry(k.clone()).or_insert(true);
        }
    }
    pub fn voice_flag(&self, key: &str) -> bool {
        self.voice_flags.get(key).copied().unwrap_or(true)
    }
    pub fn set_voice_flag(&mut self, key: &str, enabled: bool) {
        self.voice_flags.insert(key.to_string(), enabled);
    }
    pub fn toggle_voice_flag(&mut self, key: &str) -> bool {
        let next = !self.voice_flag(key);
        self.voice_flags.insert(key.to_string(), next);
        next
    }
    /// 判定某条语音是否允许按单角色配音开关播放；返回 `(允许播放, 命中的开关名)`。
    /// 若语音前缀命中 `active_keys` 中的命名角色，则用该角色开关；
    /// 否则若 `active_keys` 含 `"etc"`（“其他”），则归入 `"etc"` 开关。
    pub fn voice_allowed(&self, file: &str, active_keys: &[String]) -> (bool, Option<String>) {
        let Some(prefix) = voice_file_prefix(file) else {
            return (true, None);
        };
        if !active_keys.is_empty() {
            if active_keys.iter().any(|k| k == &prefix) {
                return (self.voice_flag(&prefix), Some(prefix));
            }
            if active_keys.iter().any(|k| k == "etc") {
                return (self.voice_flag("etc"), Some("etc".to_string()));
            }
            return (true, None);
        }
        if let Some(&on) = self.voice_flags.get(&prefix) {
            return (on, Some(prefix));
        }
        if let Some(&on) = self.voice_flags.get("etc") {
            return (on, Some("etc".to_string()));
        }
        (true, None)
    }
    pub fn window_rect(&self) -> Option<(i32, i32, u32, u32)> {
        if self.window_width <= 0 || self.window_height <= 0 {
            return None;
        }
        Some((
            self.window_x as i32,
            self.window_y as i32,
            self.window_width as u32,
            self.window_height as u32,
        ))
    }
    pub fn window_maximized(&self) -> bool {
        self.window_mode == 3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 12 项角色配音键：首项 `sak`、中项 `ryk`、末项 `etc`，其余为命名角色。
    const VOICE_KEYS_12: [&str; 12] = [
        "sak", "hot", "rit", "mio", "sio", "ryk", "rei", "yui", "aka", "nna", "rin", "etc",
    ];

    fn keys12() -> Vec<String> {
        VOICE_KEYS_12.iter().map(|k| k.to_string()).collect()
    }

    #[test]
    fn voice_file_prefix_takes_the_role_only_from_the_file_name() {
        assert_eq!(voice_file_prefix("sak-A21_01-0043").as_deref(), Some("sak"));
        assert_eq!(voice_file_prefix("voice\\hot-C01-0001,80,10").as_deref(), Some("hot"));
        assert_eq!(voice_file_prefix("voice/hot-C01-0001,80,10").as_deref(), Some("hot"));
        assert_eq!(voice_file_prefix("kur_001.ogg").as_deref(), Some("kur"));
        // 大小写混合：统一成小写前缀。
        assert_eq!(voice_file_prefix("Sak-A21_01").as_deref(), Some("sak"));
        assert_eq!(voice_file_prefix("KUR_001.ogg").as_deref(), Some("kur"));
        assert_eq!(voice_file_prefix("ETC-C01").as_deref(), Some("etc"));
        assert_eq!(voice_file_prefix("etc-01").as_deref(), Some("etc"));
        // 空串、纯空白、非字母开头都没有前缀。
        assert_eq!(voice_file_prefix(""), None);
        assert_eq!(voice_file_prefix("   "), None);
        assert_eq!(voice_file_prefix("123-456"), None);
        assert_eq!(voice_file_prefix("-.ogg"), None);
        assert_eq!(voice_file_prefix("12"), None);
    }

    #[test]
    fn twelve_voice_switches_and_keys_past_ten_survive_a_round_trip() {
        let keys = keys12();
        let mut s = Settings::default();
        // 登记 12 项角色键（缺省开启），再逐项切换。
        s.ensure_voice_keys(&keys);
        assert_eq!(s.voice_flags.len(), 12);
        assert!(keys.iter().all(|k| s.voice_flag(k)), "登记后缺省全部开启");

        for k in ["sak", "ryk", "etc"] {
            assert!(!s.toggle_voice_flag(k), "{k} 第一次切换应关闭");
        }
        assert!(!s.voice_flag("sak") && !s.voice_flag("ryk") && !s.voice_flag("etc"));
        assert!(s.voice_flag("hot") && s.voice_flag("rit") && s.voice_flag("sio"));
        // 超出已知 10 项的角色键（voice11 / voice12）也要完整保留。
        assert!(s.voice_flag("voice11"), "未登记的角色键缺省开启");
        assert!(!s.toggle_voice_flag("voice11"));
        assert!(!s.toggle_voice_flag("voice12"));
        assert!(s.toggle_voice_flag("voice12"));

        let bytes = s.to_bytes();
        let back = Settings::from_bytes(&bytes);
        assert_eq!(back.voice_flags, s.voice_flags, "往返后开关表必须逐项一致");
        assert_eq!(back.voice_flags.len(), 14, "12 项角色键 + voice11/voice12");
        for k in keys {
            assert_eq!(back.voice_flag(&k), s.voice_flag(&k), "{k}");
        }
        assert!(!back.voice_flag("voice11") && back.voice_flag("voice12"));
        assert_eq!(back, s, "整份设置往返一致");
        // 落盘文本里每个角色键各占一行，且能够再读回来。
        let text = String::from_utf8(bytes).expect("设置文件是文本");
        for k in VOICE_KEYS_12.iter().chain(["voice11", "voice12"].iter()) {
            assert_eq!(text.lines().filter(|l| l.split_once('=').is_some_and(|(key, _)| key == *k)).count(), 1, "{k}");
        }
    }

    #[test]
    fn old_style_voice_lines_are_still_read_back() {
        // 旧版落盘只有已知的几项，没有 ensure_voice_keys 登记过的完整键表。
        let s = Settings::from_bytes(b"sio=0\netc=0\nvoice9=0\n");
        assert_eq!(s.voice_flags.len(), 3);
        assert!(!s.voice_flag("sio") && !s.voice_flag("etc") && !s.voice_flag("voice9"));
        assert!(s.voice_flag("ryo"), "没写进文件的角色键按开启处理");
        let back = Settings::from_bytes(&s.to_bytes());
        assert_eq!(back.voice_flags, s.voice_flags);
    }

    #[test]
    fn voice_allowed_follows_named_roles_and_falls_back_to_etc() {
        let keys = keys12();
        let mut s = Settings::default();
        s.ensure_voice_keys(&keys);
        for k in ["sak", "ryk", "etc"] {
            s.set_voice_flag(k, false);
        }
        let allowed = |s: &Settings, file: &str| s.voice_allowed(file, &keys);

        // 关闭的命名角色（首项、中项、末项）逐被拦截。
        assert_eq!(allowed(&s, "sak-A21_01-0043"), (false, Some("sak".to_string())));
        assert_eq!(allowed(&s, "ryk-B01-0001.ogg"), (false, Some("ryk".to_string())));
        assert_eq!(allowed(&s, "etc-C01"), (false, Some("etc".to_string())));
        // 开启中的命名角色照常播放。
        assert_eq!(allowed(&s, "hot-A01"), (true, Some("hot".to_string())));
        assert_eq!(allowed(&s, "rit-E01"), (true, Some("rit".to_string())));
        assert_eq!(allowed(&s, "voice\\sio-A02,80,10"), (true, Some("sio".to_string())));
        // 不在命名列表里的角色前缀归入 etc：etc 关闭时静音。
        for file in ["kur-01", "mri-01", "mot-01"] {
            assert_eq!(allowed(&s, file), (false, Some("etc".to_string())), "{file}");
        }
        // 解析不出前缀的文件不拦截。
        assert_eq!(allowed(&s, "123-456.ogg"), (true, None));

        s.set_voice_flag("etc", true);
        for file in ["kur-01", "mri-01", "mot-01"] {
            assert_eq!(allowed(&s, file), (true, Some("etc".to_string())), "{file}");
        }
        // 关闭的命名角色与 etc 的开启状态无关。
        assert_eq!(allowed(&s, "sak-A21_01-0043"), (false, Some("sak".to_string())));
    }

    #[test]
    fn hse_sounds_use_their_own_volume_only_when_the_work_has_the_setting() {
        assert!(is_hse_file("hse_cunni.ogg"));
        assert!(is_hse_file("se\\HSE_nyo.ogg,80"));
        assert!(!is_hse_file("se_hse.ogg"));
        assert!(!is_hse_file("hs.ogg"));
        let mut s = Settings::default();
        s.volume_se = 70;
        s.volume_hse = 30;
        s.mute_hse = true;
        assert_eq!(s.se_mix_with("hse_cunni.ogg", true), (30, true));
        assert_eq!(s.se_mix_with("se_door.ogg", true), (70, false));
        assert_eq!(s.se_mix_with("hse_cunni.ogg", false), (70, false));
        let back = Settings::from_bytes(&s.to_bytes());
        assert_eq!((back.volume_hse, back.mute_hse), (30, true));
    }
}
