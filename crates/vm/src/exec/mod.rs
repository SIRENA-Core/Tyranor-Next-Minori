use crate::host::Host;
use eden_formats::script::{If, NodeKind, ScriptIr, SelectChoice};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
pub mod handlers;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    Continue,
    Wait { frames: u32 },
    AwaitInput,
    AwaitSelect,
    WaitShake,
    Chain { next: String },
    Ended,
    Jumped,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunState {
    Running,
    WaitFrames(u32),
    AwaitInput,
    AwaitSelect { choices: Vec<SelectChoice> },
    AwaitAutoMessage { wait_voice: bool },
    WaitShake,
    WaitScroll,
    Ended,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ViewStand {
    pub resource: String,
    pub x: i32,
    pub y_off: i32,
    pub z: i64,
    pub alpha: u8,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MessageView {
    pub panel_resource: String,
    pub tr_method: String,
    pub tr_resource: String,
    pub eff_name: String,
    pub eff_resource: String,
    pub fg: Vec<String>,
    pub fg_x: String,
    pub fg_y: String,
    pub stands: Vec<ViewStand>,
    pub filters: Vec<(String, String)>,
    pub font_color: String,
    pub font_size: String,
    pub ruby_size: String,
    pub panel_mode: String,
    pub bg: String,
    pub bg_x: String,
    pub bg_y: String,
    pub panel_fade: String,
    pub bgm: String,
    pub bgm_volume: String,
    pub se1: String,
    pub se2: String,
    pub eff_count: String,
    pub eff_speed: String,
    pub eff_param: String,
    pub frame_param: String,
    pub bg_h: String,
    pub bg_s: String,
    pub bg_v: String,
    pub st_h: String,
    pub st_s: String,
    pub st_v: String,
    pub tr_param: String,
}
const VIEW_FILTERS: [(&str, &str); 12] = [
    ("CO0","overlay_FGFilename"), ("CO1","overlay_BGFilename"), ("CO2","overlay_STFilename"),
    ("Cs0","screen_FGFilename"), ("Cs1","screen_BGFilename"), ("Cs2","screen_STFilename"),
    ("bgH","bgH"), ("bgS","bgS"), ("bgV","bgV"), ("stH","stH"), ("stS","stS"), ("stV","stV"),
];
impl MessageView {
    fn from_raw(e: &eden_formats::save::BacklogEntryRaw) -> Self {
        let g = |k: &str| e.get(k).unwrap_or("").to_string();
        MessageView {
            panel_resource: g("CP2"),
            tr_method: g("Ct1"),
            tr_resource: g("Ct2"),
            eff_name: g("Ce1"),
            eff_resource: g("Ce2"),
            fg: g("CT1").split([',', '+', ':']).filter(|s| !s.is_empty() && *s != "*").map(String::from).collect(),
            fg_x: g("CT6"),
            fg_y: g("CT7"),
            stands: e.fields.iter().filter_map(|(key, resource)| {
                let slot = key.strip_prefix("CT6_")?;
                if resource.is_empty() || resource == "*" { return None; }
                Some(ViewStand {
                    resource: resource.clone(),
                    x: g(&format!("CT7_{slot}")).parse().unwrap_or(0),
                    y_off: g(&format!("CT7Y_{slot}")).parse().unwrap_or(0),
                    z: g(&format!("CTZ_{slot}")).parse().unwrap_or_else(|_| slot.parse().unwrap_or(0)),
                    alpha: g(&format!("CTA_{slot}")).parse().unwrap_or(255),
                })
            }).collect(),
            filters: VIEW_FILTERS.iter().filter_map(|&(field,key)|
                e.get(field).filter(|s| !s.is_empty()).map(|s| (key.into(),s.into()))).collect(),
            font_color: g("CF1"),
            font_size: g("CF2"),
            ruby_size: g("CF3"),
            panel_mode: g("CP1"),
            bg: g("CT2"),
            bg_x: g("CT3"),
            bg_y: g("CT4"),
            panel_fade: g("CT5"),
            bgm: g("CB1"),
            bgm_volume: g("CB1v"),
            se1: g("CE1"),
            se2: g("CE2"),
            eff_count: g("Ce3"),
            eff_speed: g("Ce4"),
            eff_param: g("Ce5"),
            frame_param: g("FrP"),
            bg_h: g("bgH"),
            bg_s: g("bgS"),
            bg_v: g("bgV"),
            st_h: g("stH"),
            st_s: g("stS"),
            st_v: g("stV"),
            tr_param: g("Ct3"),
        }
    }
    fn capture(system: &BTreeMap<String, String>) -> Self {
        let defaults = system_defaults();
        let g = |k: &str| {
            system.get(k).or_else(|| defaults.get(k)).cloned().unwrap_or_default()
        };
        MessageView {
            font_color: g("font_Color"),
            font_size: g("font_FontSize"),
            ruby_size: g("font_RubySize"),
            panel_mode: system.get("panel_Mode").cloned().unwrap_or_else(|| "0".into()),
            bg: g("stage_BGFilename"),
            bg_x: g("stage_BGX"),
            bg_y: g("stage_BGY"),
            panel_fade: "0".into(),
            filters: VIEW_FILTERS.iter().filter_map(|&(_,key)|
                system.get(key).filter(|s| !s.is_empty()).map(|s| (key.into(),s.clone()))).collect(),
            tr_method: g("tr_Method"),
            tr_resource: g("tr_Mask"),
            bgm: g("bgm_Filename"),
            bgm_volume: g("bgm_Volume"),
            se1: g("se1_Filename"),
            se2: g("se2_Filename"),
            eff_count: g("eff_Count"),
            eff_speed: g("eff_Speed"),
            eff_param: g("eff_Param"),
            frame_param: g("frameParam"),
            bg_h: g("bgH"),
            bg_s: g("bgS"),
            bg_v: g("bgV"),
            st_h: g("stH"),
            st_s: g("stS"),
            st_v: g("stV"),
            tr_param: g("tr_Param"),
            ..Self::default()
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BacklogEntry {
    pub script: String,
    pub line: u32,
    pub no: u32,
    pub voice: String,
    pub speaker: String,
    pub body: String,
    #[serde(default)]
    pub view: MessageView,
}
impl BacklogEntry {
    pub fn to_raw(&self) -> eden_formats::save::BacklogEntryRaw {
        let f = |k: &str, v: &str| (k.to_string(), v.to_string());
        let v = &self.view;
        let mut entry = eden_formats::save::BacklogEntryRaw {
            fields: vec![
                f("LC", "0"), f("L0", & self.no.to_string()), f("L1", & self.voice),
                f("L2", & self.speaker), f("L3", & self.body), f("CS1", & self.script),
                f("CS2", & self.line.to_string()), f("CS3", & self.no.to_string()),
                f("CF1", & v.font_color), f("CF2", & v.font_size), f("CF3", & v
                .ruby_size), f("CP1", & v.panel_mode), f("CP2", &v.panel_resource), f("CT1", &v.fg.join(",")),
                f("CT2", & v.bg), f("CT3", & v.bg_x), f("CT4", & v.bg_y), f("CT5", &v.stands.len().to_string()), f("CT6", &v.fg_x), f("CT7", &v.fg_y), f("Frm", ""), f("FrP", & v
                .frame_param), f("CO0", ""), f("CO1", ""), f("CO2", ""), f("Cs0", ""),
                f("Cs1", ""), f("Cs2", ""), f("bgH", & v.bg_h), f("bgS", & v.bg_s),
                f("bgV", & v.bg_v), f("stH", & v.st_h), f("stS", & v.st_s), f("stV", & v
                .st_v), f("CB1", & v.bgm), f("CB1v", & v.bgm_volume), f("CE1", & v.se1),
                f("CE2", & v.se2), f("Ce1", &v.eff_name), f("Ce2", &v.eff_resource), f("Ce3", & v.eff_count),
                f("Ce4", & v.eff_speed), f("Ce5", & v.eff_param), f("Ct1", &v.tr_method), f("Ct2", &v.tr_resource), f("Ct3", & v.tr_param),
            ],
        };
        for (field,key) in VIEW_FILTERS {
            if let Some((_,value)) = v.filters.iter().find(|(k,_)| k == key) {
                if let Some((_,dest)) = entry.fields.iter_mut().find(|(k,_)| k == field) {
                    dest.clone_from(value);
                }
            }
        }
        for (i, stand) in v.stands.iter().enumerate() {
            for (prefix, value) in [("CT6",stand.resource.clone()),("CT7",stand.x.to_string()),
                ("CT7Y",stand.y_off.to_string()),("CTZ",stand.z.to_string()),("CTA",stand.alpha.to_string())] {
                entry.fields.push((format!("{prefix}_{i}"),value));
            }
        }
        entry
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveState {
    pub script: String,
    pub line: u32,
    pub message_no: Option<u32>,
    pub state: RunState,
    pub globals: BTreeMap<String, String>,
    pub locals: BTreeMap<String, String>,
    pub pragmas: BTreeSet<String>,
    pub system: BTreeMap<String, String>,
    pub backlog: Vec<BacklogEntry>,
}
/// 影片指令写入的脚本变量：开播时为 0，被玩家跳过时为 1。
pub(crate) const MOVIE_INTERRUPTED: &str = "movieInterrupted";
pub struct Vm<H: Host> {
    pub(super) host: H,
    script_name: String,
    ir: ScriptIr,
    labels: HashMap<String, u32>,
    pc: u32,
    globals: BTreeMap<String, String>,
    locals: BTreeMap<String, String>,
    pragmas: BTreeSet<String>,
    pub(super) system: BTreeMap<String, String>,
    backlog: Vec<BacklogEntry>,
    state: RunState,
    last_message_no: Option<u32>,
    commands: u64,
    checkpoint: bool,
    prepared: Option<u32>,
    auto_delay: Option<u32>,
    auto_ticks: u32,
}
impl<H: Host> Vm<H> {
    pub fn new(host: H, script_name: impl Into<String>, ir: ScriptIr) -> Self {
        let labels = label_map(&ir);
        Vm {
            host,
            script_name: script_name.into(),
            ir,
            labels,
            pc: 1,
            globals: BTreeMap::new(),
            locals: BTreeMap::new(),
            pragmas: BTreeSet::new(),
            system: system_defaults(),
            backlog: Vec::new(),
            state: RunState::Running,
            last_message_no: None,
            commands: 0,
            checkpoint: false,
            prepared: None,
            auto_delay: None,
            auto_ticks: 0,
        }
    }
    pub fn host(&self) -> &H {
        &self.host
    }
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }
    pub fn script_name(&self) -> &str {
        &self.script_name
    }
    pub fn pc(&self) -> u32 {
        self.pc
    }
    pub fn current_message_no(&self) -> Option<u32> {
        self.last_message_no
    }
    pub fn state(&self) -> &RunState {
        &self.state
    }
    pub fn globals(&self) -> &BTreeMap<String, String> {
        &self.globals
    }
    pub fn seed_globals(&mut self, vars: &BTreeMap<String, String>) {
        for (k, v) in vars {
            self.globals.insert(k.clone(), v.clone());
        }
    }
    pub fn locals(&self) -> &BTreeMap<String, String> {
        &self.locals
    }
    /// 宿主回写局部变量（如取景框计时显示的 `finderCounter`）。
    pub fn set_local(&mut self, name: &str, value: String) {
        self.locals.insert(name.to_string(), value);
    }
    /// 宿主回写存档变量（如取景框计时 `frameParam`）。
    pub fn set_system(&mut self, name: &str, value: String) {
        self.system.insert(name.to_string(), value);
    }
    /// 玩家跳过影片时调用：脚本里的 `movieInterrupted` 变为 1。
    pub fn mark_movie_interrupted(&mut self) {
        self.locals.insert(MOVIE_INTERRUPTED.into(), "1".into());
    }
    pub fn pragma_enabled(&self, name: &str) -> bool {
        self.pragmas.contains(name)
    }
    pub fn backlog(&self) -> &[BacklogEntry] {
        &self.backlog
    }
    pub fn system_snapshot(&self) -> BTreeMap<String, String> {
        let mut m = self.system.clone();
        m.insert("script_Filename".into(), self.script_name.clone());
        m.insert("script_Pointer".into(), self.pc.to_string());
        if let Some(no) = self.last_message_no {
            m.insert("script_ID".into(), no.to_string());
        }
        m
    }
    pub fn restore_save(&mut self, data: &eden_formats::save::SaveData) {
        self.locals = data.script_variables.iter().cloned().collect();
        let mut line = self.pc;
        for (k, v) in &data.variables {
            match k.as_str() {
                "script_Pointer" => line = v.parse().unwrap_or(1),
                "script_ID" => self.last_message_no = v.parse().ok(),
                "script_Filename" => {}
                _ => {
                    self.system.insert(k.clone(), v.clone());
                }
            }
        }
        self.pc = line.clamp(1, self.ir.nodes.len() as u32);
        self.backlog = data
            .backlog
            .iter()
            .filter_map(|e| {
                Some(BacklogEntry {
                    script: e.get("CS1")?.to_string(),
                    line: e.get("CS2").and_then(|s| s.parse().ok()).unwrap_or(0),
                    no: e.get("L0").and_then(|s| s.parse().ok()).unwrap_or(0),
                    voice: e.get("L1").unwrap_or("").to_string(),
                    speaker: e.get("L2").unwrap_or("").to_string(),
                    body: e.get("L3").unwrap_or("").to_string(),
                    view: MessageView::from_raw(e),
                })
            })
            .collect();
        self.state = RunState::Running;
    }
    pub fn save_data(&self) -> eden_formats::save::SaveData {
        self.save_data_limited(usize::MAX)
    }
    pub fn save_data_limited(&self, limit: usize) -> eden_formats::save::SaveData {
        eden_formats::save::SaveData {
            script_variables: self.locals.iter().map(|(k,v)| (k.clone(),v.clone())).collect(),
            variables: self.system_snapshot().into_iter().collect(),
            backlog: self.backlog[self.backlog.len().saturating_sub(limit)..].iter().map(|e| e.to_raw()).collect(),
        }
    }
    pub fn save(&self) -> SaveState {
        SaveState {
            script: self.script_name.clone(),
            line: self.pc,
            message_no: self.last_message_no,
            state: self.state.clone(),
            globals: self.globals.clone(),
            locals: self.locals.clone(),
            pragmas: self.pragmas.clone(),
            system: self.system.clone(),
            backlog: self.backlog.clone(),
        }
    }
    pub fn restore(
        &mut self,
        ir: ScriptIr,
        script_name: impl Into<String>,
        s: SaveState,
    ) {
        self.labels = label_map(&ir);
        self.ir = ir;
        self.script_name = script_name.into();
        self.pc = s.line.clamp(1, self.ir.nodes.len() as u32);
        self.globals = s.globals;
        self.locals = s.locals;
        self.pragmas = s.pragmas;
        self.system = s.system;
        self.backlog = s.backlog;
        self.state = s.state;
        self.last_message_no = s.message_no;
    }
    pub fn step(&mut self) -> Step {
        match self.state.clone() {
            RunState::Running => {}
            RunState::WaitFrames(f) => return Step::Wait { frames: f },
            RunState::AwaitInput => return Step::AwaitInput,
            RunState::AwaitSelect { .. } => return Step::AwaitSelect,
            RunState::AwaitAutoMessage { .. } => return Step::AwaitInput,
            RunState::WaitShake => return Step::WaitShake,
            RunState::WaitScroll => return Step::AwaitInput,
            RunState::Ended => return Step::Ended,
        }
        if self.pc as usize > self.ir.nodes.len() {
            self.state = RunState::Ended;
            return Step::Ended;
        }
        let node = &self.ir.nodes[self.pc as usize - 1];
        // 另一演出脚本版本的指令跳过不执行（ef first 0x4e3570）。
        let kind = if node.edition.is_some_and(|e| e != self.host.script_edition()) {
            NodeKind::NoOp(eden_formats::script::NoOp { kind: eden_formats::script::NoOpKind::Blank })
        } else {
            node.kind.clone()
        };
        if !matches!(kind, NodeKind::NoOp(_) | NodeKind::Label(_)) {
            self.commands = self.commands.saturating_add(1);
        }
        if matches!(kind, NodeKind::Movie(_) | NodeKind::Select(_)) {
            self.checkpoint |= self.prepared.take() != Some(self.pc) && !self.autosave_blocked();
        }
        if matches!(kind, NodeKind::Chain(_)) {
            self.prepared = None;
        }
        let step = self.dispatch(kind);
        match step {
            Step::Continue => self.pc += 1,
            Step::Jumped => {}
            other => return other,
        }
        if self.pc as usize > self.ir.nodes.len() {
            self.state = RunState::Ended;
            return Step::Ended;
        }
        if step == Step::Jumped {
            return Step::Continue;
        }
        step
    }
    fn autosave_blocked(&self) -> bool {
        ["exitFromEvent", "prohibitAutoSave", "prohibitSaveLoad"].iter().any(|&key| {
            self.locals.get(key).or_else(|| self.globals.get(key)).is_some_and(|v| atoi_def0(v) != 0)
        })
    }

    /// 只在执行台词后取一次。直线代码可提前保存；经跳转才遇到的事件推迟到下一句。
    pub fn take_autosave(&mut self, cycle: i64) -> bool {
        if !matches!(self.state, RunState::AwaitInput | RunState::AwaitAutoMessage { .. }) {
            return false;
        }
        let edition = self.host.script_edition();
        self.prepared = None;
        for (i,node) in self.ir.nodes.iter().enumerate().skip(self.pc as usize) {
            if node.edition.is_some_and(|e| e != edition) { continue; }
            match &node.kind {
                NodeKind::Select(_) | NodeKind::Movie(_) => {
                    self.prepared = Some(i as u32 + 1);
                    break;
                }
                NodeKind::Message(_) | NodeKind::Goto(_) | NodeKind::If(_) | NodeKind::Chain(_)
                | NodeKind::End | NodeKind::Pragma(_) => break,
                NodeKind::Set(a) | NodeKind::SetGlobal(a) if matches!(a.var.as_str(),
                    "exitFromEvent" | "prohibitAutoSave" | "prohibitSaveLoad") => break,
                _ => {}
            }
        }
        if self.prepared.is_none() && !self.checkpoint && (cycle <= 0 || self.commands < cycle as u64) {
            return false;
        }
        self.checkpoint = false;
        self.commands = 0;
        if self.autosave_blocked() {
            self.prepared = None;
            return false;
        }
        true
    }

    pub fn skip_wait(&mut self) {
        if !self.pragma_enabled("disable_control") && !self.pragma_enabled("skip_disable") && matches!(self.state, RunState::WaitFrames(_))
            && matches!(self.ir.nodes.get(self.pc as usize - 1).map(|n| &n.kind), Some(NodeKind::Wait(_))) {
            self.pump(u32::MAX);
        }
    }
    pub fn pump(&mut self, frames: u32) -> RunState {
        if let RunState::WaitFrames(n) = self.state {
            let n = n.saturating_sub(frames);
            if n == 0 {
                self.pc += 1;
                if self.pc as usize > self.ir.nodes.len() {
                    self.state = RunState::Ended;
                } else {
                    self.state = RunState::Running;
                }
            } else {
                self.state = RunState::WaitFrames(n);
            }
        }
        self.state.clone()
    }
    pub fn advance_input(&mut self) {
        if matches!(
            self.state, RunState::AwaitInput | RunState::AwaitAutoMessage { .. }
        ) {
            self.host.finish_message();
            self.pc += 1;
            self.auto_ticks = 0;
            if self.pc as usize > self.ir.nodes.len() {
                self.state = RunState::Ended;
            } else {
                self.state = RunState::Running;
            }
        }
    }
    pub fn advance_scroll(&mut self) {
        if self.state == RunState::WaitScroll {
            self.pc += 1;
            if self.pc as usize > self.ir.nodes.len() {
                self.state = RunState::Ended;
            } else {
                self.state = RunState::Running;
            }
        }
    }
    pub fn advance_shake(&mut self) {
        if self.state == RunState::WaitShake {
            self.pc += 1;
            if self.pc as usize > self.ir.nodes.len() {
                self.state = RunState::Ended;
            } else {
                self.state = RunState::Running;
            }
        }
    }
    pub fn choose_select(&mut self, index: usize) -> bool {
        let target = match &self.state {
            RunState::AwaitSelect { choices } => choices.get(index).map(|c| c.target.clone()),
            _ => None,
        };
        let Some(target) = target else { return false; };
        if self.jump_to_label(&target) {
            self.state = RunState::Running;
            true
        } else {
            self.pc += 1;
            self.state = if self.pc as usize > self.ir.nodes.len() {
                RunState::Ended
            } else {
                RunState::Running
            };
            false
        }
    }
    pub fn set_auto(&mut self, delay_ticks: Option<u32>) {
        self.auto_delay = delay_ticks;
        self.auto_ticks = 0;
    }
    pub fn tick(&mut self) -> RunState {
        if matches!(self.state, RunState::WaitFrames(_)) {
            self.pump(1);
        }
        if self.state == RunState::AwaitInput {
            if let Some(delay) = self.auto_delay {
                self.auto_ticks = self.auto_ticks.saturating_add(1);
                if self.auto_ticks >= delay {
                    self.advance_input();
                }
            }
        }
        if let RunState::AwaitAutoMessage { wait_voice } = self.state {
            if self.host.message_complete()
                && (!wait_voice || !self.host.voice_playing())
            {
                self.advance_input();
            }
        }
        self.state.clone()
    }
    fn dispatch(&mut self, kind: NodeKind) -> Step {
        use NodeKind::*;
        match kind {
            NoOp(_) | Label(_) => Step::Continue,
            Message(_) => handlers::text::exec(self),
            Stage(_) => {
                let enabled = self.locals.get("NOADDCGV").is_none_or(|v| atoi_def0(v) == 0);
                self.host.set_cg_registration(enabled);
                handlers::scene::exec(self)
            }
            Char(_)
            | Transition(_)
            | Vscroll(_)
            | Hscroll(_)
            | Scroll(_)
            | ScrollXf(_)
            | EndScroll(_)
            | ShakeScreen(_)
            | Effect(_)
            | Effect2(_)
            | Screen(_)
            | Overlay(_)
            | HsvFilter(_)
            | Frame(_)
            | Cutin(_)
            | RotateFg(_) => handlers::scene::exec(self),
            PlayBgm(_) | PlaySe(_) | PlayVoice(_) | Movie(_) => handlers::av::exec(self),
            DeleteVar(_) | SetGlobal(_) | Set(_) | Pragma(_) | Panel(_) | Wait(_) | Raw(_) => {
                handlers::system::exec(self)
            }
            Goto(_) | If(_) | Select(_) | Chain(_) | End => handlers::flow::exec(self),
        }
    }
    pub(super) fn jump_to_label(&mut self, name: &str) -> bool {
        if let Some(&line) = self.labels.get(name) {
            self.pc = line;
            true
        } else {
            log::warn!("label miss: {name}（{}:{})", self.script_name, self.pc);
            false
        }
    }
    fn resolve_operand(&self, t: &str) -> String {
        self.locals
            .get(t)
            .or_else(|| self.globals.get(t))
            .cloned()
            .unwrap_or_else(|| t.to_string())
    }
    pub(super) fn eval_if(&self, i: &If) -> bool {
        let l = self.resolve_operand(&i.var);
        let r_raw = i.value.to_string();
        let r = self.resolve_operand(&r_raw);
        let (li, ri) = (atoi_def0(&l), atoi_def0(&r));
        use eden_formats::script::CmpOp::*;
        match i.op {
            Eq => li == ri || l == r,
            Ne => li != ri,
            Le => li <= ri,
            Ge => li >= ri,
            Lt => li < ri,
            Gt => li > ri,
        }
    }
    pub(super) fn set_var(
        &mut self,
        global: bool,
        var: &str,
        value: &eden_formats::script::AssignValue,
    ) {
        use eden_formats::script::AssignValue;
        let v = match value {
            AssignValue::Simple(a) => a.to_string(),
            AssignValue::Binary { lhs, op, rhs } => {
                let lt = lhs.to_string();
                let rt = rhs.to_string();
                let (l, r) = (
                    atoi_def0(&self.resolve_operand(&lt)),
                    atoi_def0(&self.resolve_operand(&rt)),
                );
                use eden_formats::script::BinOp::*;
                let out = match op {
                    Or => l | r,
                    And => l & r,
                    Add => l.wrapping_add(r),
                    Sub => l.wrapping_sub(r),
                    Mul => l.wrapping_mul(r),
                    Div | Mod => {
                        if r == 0 {
                            log::warn!(
                                "set 表达式除零: {var}（{}:{}）", self.script_name,
                                self.pc
                            );
                            0
                        } else if *op == Div {
                            l / r
                        } else {
                            l % r
                        }
                    }
                };
                out.to_string()
            }
        };
        if global {
            self.globals.insert(var.to_string(), v);
        } else {
            self.host.local_var_set(var, &v);
            self.locals.insert(var.to_string(), v);
        }
    }
}
pub fn atoi_def0(s: &str) -> i64 {
    s.trim_start()
        .split(|c: char| !c.is_ascii_digit() && c != '-' && c != '+')
        .next()
        .and_then(|t| t.parse::<i64>().ok())
        .unwrap_or(0)
}
fn system_defaults() -> BTreeMap<String, String> {
    let kv: &[(&str, &str)] = &[
        ("angBG", "0000000000000000"),
        ("angFG", "0000000000000000"),
        ("bgH", "0"),
        ("bgS", "0"),
        ("bgV", "0"),
        ("bgm_Volume", "100"),
        ("eff_Count", "-1"),
        ("eff_Param", "-1"),
        ("eff_Speed", "-1"),
        ("font_Color", "16777215"),
        ("font_FontSize", "22"),
        ("font_RubySize", "10"),
        ("frameParam", "-1"),
        ("rotBG_dest.x", "0"),
        ("rotBG_dest.y", "0"),
        ("rotBG_source.x", "0"),
        ("rotBG_source.y", "0"),
        ("rotFG_dest.x", "0"),
        ("rotFG_dest.y", "0"),
        ("rotFG_source.x", "0"),
        ("rotFG_source.y", "0"),
        ("stH", "0"),
        ("stS", "0"),
        ("stV", "0"),
    ];
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
fn label_map(ir: &ScriptIr) -> HashMap<String, u32> {
    ir.nodes
        .iter()
        .filter_map(|n| match &n.kind {
            NodeKind::Label(l) => Some((l.name.clone(), n.line)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod select_tests {
    use super::*;
    use crate::TraceHost;
    #[test]
    fn select_pauses_vm_and_jumps_to_chosen_label() {
        let ir = ScriptIr::parse("\
.select A:l1 B:l2\n\
.label l1\n\
.set chosen = 1\n\
.end\n\
.label l2\n\
.set chosen = 2\n\
.end\n");
        let mut vm = Vm::new(TraceHost::new(), "synthetic.sc", ir);
        assert_eq!(vm.step(), Step::AwaitSelect);
        assert!(matches!(vm.state(), RunState::AwaitSelect { choices } if choices.len() == 2));
        assert!(vm.choose_select(1));
        while matches!(vm.state(), RunState::Running) {
            vm.step();
        }
        assert_eq!(vm.locals().get("chosen").map(String::as_str), Some("2"));
    }
}

#[cfg(test)]
mod edition_and_filter_tests {
    use super::*;
    use crate::TraceHost;
    fn run(edition: char, src: &str) -> Vm<TraceHost> {
        let mut host = TraceHost::new();
        host.edition = edition;
        let mut vm = Vm::new(host, "synthetic.sc", ScriptIr::parse(src));
        while matches!(vm.state(), RunState::Running) {
            vm.step();
        }
        vm
    }
    #[test]
    fn skip_wait_only_for_unlocked_script_wait() {
        let mut vm = run('e', ".wait 50\n.end");
        vm.advance_input();
        assert_eq!(vm.state(), &RunState::WaitFrames(50));
        vm.skip_wait();
        assert_eq!(vm.state(), &RunState::Running);
        let mut vm = run('e', ".pragma disable_control\n.wait 50\n.end");
        vm.skip_wait();
        assert_eq!(vm.state(), &RunState::WaitFrames(50));
        let mut vm = run('e', ".panel 1\n.end");
        vm.pc = 1;
        vm.state = RunState::WaitFrames(20);
        vm.skip_wait();
        assert_eq!(vm.state(), &RunState::WaitFrames(20));
    }
    #[test]
    fn edition_prefixed_lines_follow_the_selected_script_edition() {
        let src = "[e].set a = 1\n[j].set a = 2\n[j]:.set b = 3\n.set c = 4\n.end\n";
        let e = run('e', src);
        assert_eq!(e.locals().get("a").map(String::as_str), Some("1"));
        assert_eq!(e.locals().get("b"), None);
        assert_eq!(e.locals().get("c").map(String::as_str), Some("4"));
        let j = run('j', src);
        assert_eq!(j.locals().get("a").map(String::as_str), Some("2"));
        assert_eq!(j.locals().get("b"), None);
    }
    #[test]
    fn delete_both_scopes_and_toggle_skip() {
        let mut vm = run('e', ".set x = 1\n.setGlobal x = 2\n.deleteVar x\n.pragma skip_disable\n.wait 2\n.pragma skip_enable\n.wait 2\n.end");
        assert!(!vm.locals.contains_key("x") && !vm.globals.contains_key("x"));
        vm.skip_wait();
        assert_eq!(vm.state(),&RunState::WaitFrames(2));
        vm.pump(2);
        vm.step();
        vm.step();
        vm.skip_wait();
        assert_eq!(vm.state(),&RunState::Running);
    }
    #[test]
    fn timed_pause_cancels_auto_until_enabled_again() {
        let vm = run('e', r".message 1 v @ A\x{load,0,1,dir\a.png}B");
        assert_eq!(vm.state(), &RunState::AwaitInput);
        assert_eq!(vm.backlog[0].body, "AB");
        assert_eq!(run('e',r".message 1 v @ A\a\wB").state(), &RunState::AwaitInput);
        assert_eq!(run('e',r".message 1 v @ A\wB\a\v").state(), &RunState::AwaitAutoMessage{wait_voice:true});
    }
    #[test]
    fn local_save_roundtrip_preserves_current_global_state() {
        use eden_formats::save::{parse_body, write_body};
        let mut vm = run('e', ".set flag = 7\n.message 1 v @ test");
        let save = parse_body(&write_body(&vm.save_data())).unwrap();
        vm.locals.clear();
        vm.globals.insert("flag".into(),"99".into());
        vm.restore_save(&save);
        assert_eq!(vm.locals()["flag"],"7");
        assert_eq!(vm.globals()["flag"],"99");
        let native = parse_body("<begin variables>\n!script_Pointer\t1\nlocal\t-2\n<end variables>").unwrap();
        vm.restore_save(&native);
        assert_eq!(vm.locals()["local"],"-2");
        let old = parse_body("<begin variables>\n!script_Pointer\t1\n<end variables>").unwrap();
        vm.restore_save(&old);
        assert!(vm.locals().is_empty());
    }
    #[test]
    fn checkpoints_use_command_count_events_and_flags() {
        let mut vm = run('e', ".set a = 1\n.message 2 v @ A\n.message 3 v @ B");
        assert!(!vm.take_autosave(3));
        vm.advance_input();
        vm.step();
        assert!(vm.take_autosave(3));
        assert_eq!(vm.save_data_limited(1).backlog.len(),1);
        for event in [".select A:l1 B:l2",".movie 1 synthetic.avi 800 600 t"] {
            let mut vm = run('e', &format!(".message 1 v @ A\n{event}"));
            assert!(vm.take_autosave(200),"{event}");
        }
        for flag in ["exitFromEvent","prohibitAutoSave","prohibitSaveLoad"] {
            let mut vm = run('e', &format!(".set {flag} = 1\n.message 1 v @ A\n.select A:l1 B:l2"));
            assert!(!vm.take_autosave(1));
        }
    }
    #[test]
    fn backlog_stage_fields_survive_body_roundtrip() {
        let mut vm = run('e', ".overlay fg bg st\n.message 5 v @ test");
        let v = &mut vm.backlog[0].view;
        v.fg = vec!["a".into(),"b".into()];
        v.stands.push(ViewStand {resource:"x".into(),x:12,y_off:-4,z:9,alpha:80});
        v.panel_resource="p".into();
        v.eff_name="Firefly".into();
        let data = eden_formats::save::parse_body(&eden_formats::save::write_body(&vm.save_data())).unwrap();
        let saved = MessageView::from_raw(&data.backlog[0]);
        let orig = &vm.backlog[0].view;
        assert_eq!(saved.stands,orig.stands);
        assert_eq!(saved.fg,orig.fg);
        assert_eq!(saved.panel_resource,"p");
        assert_eq!(saved.eff_name,"Firefly");
        assert!(saved.filters.contains(&("overlay_BGFilename".into(),"bg".into())));
        let old = MessageView::from_raw(&Default::default());
        assert!(old.fg.is_empty() && old.stands.is_empty() && old.filters.is_empty());
    }
    #[test]
    fn filter_commands_update_save_keys_and_host_state() {
        let mut vm = run('e', ".screen sc_a.png sc_b.png\n.overlay or_f.png * or_s.png\n.HSVfilter 300 -200 5 0 0 -8\n.screen * *\n.end\n");
        let snap = vm.system_snapshot();
        assert_eq!(snap.get("screen_BGFilename").map(String::as_str), Some(""));
        assert_eq!(snap.get("overlay_FGFilename").map(String::as_str), Some("or_f.png"));
        assert_eq!(snap.get("bgH").map(String::as_str), Some("180"));
        assert_eq!(snap.get("bgS").map(String::as_str), Some("-100"));
        assert_eq!(snap.get("stV").map(String::as_str), Some("-8"));
        let trace = vm.host_mut().take_trace();
        assert!(trace[0].contains("screen=[\"\", \"sc_a.png\", \"sc_b.png\"]"), "{trace:?}");
        assert!(trace[2].contains("hsv=[180, -100, 5, 0, 0, -8]"), "{trace:?}");
    }
}
