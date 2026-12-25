use eden_formats::script::{
    CharCmd, Cutin, Effect, Message, Movie, Panel, PlayBgm, PlaySe, Raw, Rotate, ScrollXf, Select,
    Stage, Transition,
};
/// `.screen` / `.overlay` / `.HSVfilter` 的当前值（存档键 `screen_*Filename`、`overlay_*Filename`、
/// `bgH`…`stV`）。下标 0/1/2 依次是前景、背景、立绘；空串表示不套。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StageFilters {
    pub screen: [String; 3],
    pub overlay: [String; 3],
    pub hsv: [i64; 6],
}
impl StageFilters {
    pub const SCREEN_KEYS: [&'static str; 3] =
        ["screen_FGFilename", "screen_BGFilename", "screen_STFilename"];
    pub const OVERLAY_KEYS: [&'static str; 3] =
        ["overlay_FGFilename", "overlay_BGFilename", "overlay_STFilename"];
    pub const HSV_KEYS: [&'static str; 6] = ["bgH", "bgS", "bgV", "stH", "stS", "stV"];
    /// 从存档变量表读出滤镜状态；缺省为全部不套。
    pub fn from_system(system: &std::collections::BTreeMap<String, String>) -> Self {
        let name = |k: &str| system.get(k).cloned().filter(|v| v != "*").unwrap_or_default();
        let int = |k: &str| system.get(k).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0);
        StageFilters {
            screen: Self::SCREEN_KEYS.map(name),
            overlay: Self::OVERLAY_KEYS.map(name),
            hsv: Self::HSV_KEYS.map(int),
        }
    }
}
pub trait Host {
    fn message(&mut self, msg: &Message, is_read: bool);
    fn capture_view(&self, _view: &mut crate::MessageView) {}
    fn finish_message(&mut self) {}
    fn finish_script(&mut self) {}
    fn message_is_read(&mut self, _script: &str, _message_no: u32) -> bool {
        false
    }
    fn message_complete(&self) -> bool {
        true
    }
    fn voice_playing(&self) -> bool {
        false
    }
    fn set_cg_registration(&mut self, _enabled: bool) {}
    fn stage(&mut self, s: &Stage);
    fn char_cmd(&mut self, _c: &CharCmd) {}
    fn select(&mut self, _s: &Select) {}
    fn transition(&mut self, t: &Transition);
    fn scroll_vh(&mut self, vertical: bool, a: i64, b: i64);
    fn scroll(&mut self, x: i64, y: i64, n: i64);
    fn scroll_xf(&mut self, _s: &ScrollXf) {}
    fn end_scroll(&mut self, flag: bool) -> bool;
    fn shake_screen(&mut self, mode: &str, a: i64, b: i64);
    fn effect(&mut self, e: &Effect);
    fn effect2(&mut self, _e: &Effect) {}
    fn play_bgm(&mut self, p: &PlayBgm);
    fn play_se(&mut self, p: &PlaySe);
    fn play_voice(&mut self, name: &str, rest: &[eden_formats::script::Arg]);
    fn movie(&mut self, m: &Movie);
    fn panel(&mut self, p: &Panel) -> bool;
    fn pragma(&mut self, name: &str);
    fn end(&mut self);
    fn load_script(&mut self, name: &str) -> Option<eden_formats::ScriptIr>;
    fn unknown(&mut self, _raw: &Raw) {}
    /// 当前演出脚本版本：带 `[x]` 前缀的指令只在 `x` 与之相同时执行。
    fn script_edition(&self) -> char {
        'e'
    }
    /// `.screen` / `.overlay` / `.HSVfilter` 改变后的完整滤镜状态，从下一次 `.stage` 起生效。
    fn stage_filters(&mut self, _filters: &StageFilters) {}
    fn frame(&mut self, _file: &str) {}
    fn cutin(&mut self, _c: &Cutin) {}
    fn rotate_fg(&mut self, _r: &Rotate) {}
    /// 局部变量被 `.set` 改写之后调用（原程序对个别变量名有钩子，如 `finderCounter`）。
    fn local_var_set(&mut self, _name: &str, _value: &str) {}
}
