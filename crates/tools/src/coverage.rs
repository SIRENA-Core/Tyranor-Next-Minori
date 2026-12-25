use eden_formats::script::{
    Arg, BodyToken, CharCmd, Cutin, NamedLayerCommand, NoOpKind, NodeKind, ScriptIr,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportStatus {
    Implemented,
    Partial,
    Unimplemented,
}

impl SupportStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            SupportStatus::Implemented => "implemented",
            SupportStatus::Partial => "partial",
            SupportStatus::Unimplemented => "unimplemented",
        }
    }

    fn merge(self, other: Self) -> Self {
        match (self, other) {
            (SupportStatus::Unimplemented, _) | (_, SupportStatus::Unimplemented) => {
                SupportStatus::Unimplemented
            }
            (SupportStatus::Partial, _) | (_, SupportStatus::Partial) => SupportStatus::Partial,
            (SupportStatus::Implemented, SupportStatus::Implemented) => SupportStatus::Implemented,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CommandStat {
    pub tag: String,
    pub status: SupportStatus,
    pub count: usize,
    pub script_count: usize,
    #[serde(skip)]
    pub scripts: BTreeSet<String>,
    pub shapes: BTreeMap<String, usize>,
    pub partial_or_unimplemented_shapes: BTreeMap<String, usize>,
}

impl CommandStat {
    fn new(tag: String, status: SupportStatus) -> Self {
        Self {
            tag,
            status,
            count: 0,
            script_count: 0,
            scripts: BTreeSet::new(),
            shapes: BTreeMap::new(),
            partial_or_unimplemented_shapes: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CoverageReport {
    pub profile: String,
    pub language: String,
    pub scripts_total: usize,
    pub command_lines: usize,
    pub implemented_lines: usize,
    pub partial_lines: usize,
    pub unimplemented_lines: usize,
    pub message_controls: BTreeMap<String, usize>,
    pub commands: BTreeMap<String, CommandStat>,
    /// 原程序加载脚本时整行丢弃的行（首词不在命令表里），按首词计数。不计入命令行数。
    pub ignored_lines: usize,
    pub ignored: BTreeMap<String, usize>,
}

impl CoverageReport {
    pub fn new(profile: impl Into<String>, language: impl Into<String>) -> Self {
        Self {
            profile: profile.into(),
            language: language.into(),
            scripts_total: 0,
            command_lines: 0,
            implemented_lines: 0,
            partial_lines: 0,
            unimplemented_lines: 0,
            message_controls: BTreeMap::new(),
            commands: BTreeMap::new(),
            ignored_lines: 0,
            ignored: BTreeMap::new(),
        }
    }

    pub fn analyze_script(&mut self, script_name: &str, ir: &ScriptIr) {
        self.scripts_total += 1;
        for node in &ir.nodes {
            if let NodeKind::NoOp(eden_formats::script::NoOp { kind: NoOpKind::Unregistered(line) }) = &node.kind {
                self.ignored_lines += 1;
                let word = line.split_whitespace().next().unwrap_or_default();
                let word = if word.starts_with(['.', ':']) { word } else { "(正文)" };
                *self.ignored.entry(word.to_owned()).or_default() += 1;
                continue;
            }
            let Some((tag, status, shape, detail)) = classify_node(&node.kind) else {
                continue;
            };
            if let NodeKind::Message(m) = &node.kind {
                for tok in &m.body {
                    if let BodyToken::Ctrl(c) = tok {
                        *self.message_controls.entry(c.clone()).or_default() += 1;
                    }
                }
            }
            self.command_lines += 1;
            match status {
                SupportStatus::Implemented => self.implemented_lines += 1,
                SupportStatus::Partial => self.partial_lines += 1,
                SupportStatus::Unimplemented => self.unimplemented_lines += 1,
            }
            let entry = self
                .commands
                .entry(tag.clone())
                .or_insert_with(|| CommandStat::new(tag, status));
            entry.status = entry.status.merge(status);
            entry.count += 1;
            if entry.scripts.insert(script_name.to_string()) {
                entry.script_count = entry.scripts.len();
            }
            *entry.shapes.entry(shape).or_default() += 1;
            if status != SupportStatus::Implemented {
                if let Some(d) = detail {
                    *entry.partial_or_unimplemented_shapes.entry(d).or_default() += 1;
                }
            }
        }
    }

    pub fn format_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "profile={} language={} scripts={} commands={} implemented={} partial={} unimplemented={}\n",
            self.profile,
            self.language,
            self.scripts_total,
            self.command_lines,
            self.implemented_lines,
            self.partial_lines,
            self.unimplemented_lines
        ));
        if !self.message_controls.is_empty() {
            out.push_str("message_controls:");
            for (ctrl, count) in &self.message_controls {
                out.push_str(&format!(" {ctrl}={count}"));
            }
            out.push('\n');
        }
        if self.ignored_lines > 0 {
            let words: Vec<String> = self
                .ignored
                .iter()
                .take(12)
                .map(|(k, v)| format!("{k}({v})"))
                .collect();
            out.push_str(&format!(
                "ignored_by_original={} ({})\n",
                self.ignored_lines,
                words.join(", ")
            ));
        }
        out.push_str("tag\tstatus\tcount\tscripts\tshapes\n");
        for stat in self.commands.values() {
            let shapes: Vec<String> = stat
                .shapes
                .iter()
                .map(|(k, v)| format!("{k}({v})"))
                .collect();
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                stat.tag,
                stat.status.as_str(),
                stat.count,
                stat.script_count,
                shapes.join(", ")
            ));
            if !stat.partial_or_unimplemented_shapes.is_empty() {
                let details: Vec<String> = stat
                    .partial_or_unimplemented_shapes
                    .iter()
                    .take(12)
                    .map(|(k, v)| format!("{k}({v})"))
                    .collect();
                out.push_str(&format!("  -> details: {}\n", details.join(" | ")));
            }
        }
        out
    }
}

fn classify_arg(a: &Arg) -> &'static str {
    match a {
        Arg::Star => "*",
        Arg::Int(_) => "int",
        Arg::Word(w) => classify_word(w),
    }
}

fn classify_word(w: &str) -> &'static str {
    if w == "*" {
        "*"
    } else if w.eq_ignore_ascii_case("true") || w.eq_ignore_ascii_case("false") {
        "bool"
    } else if w.parse::<i64>().is_ok() {
        "int"
    } else if let Some((_, ext)) = w.rsplit_once('.') {
        match ext.to_ascii_lowercase().as_str() {
            "png" | "bmp" | "jpg" | "sqz" | "ani" => "img",
            "ogg" | "wav" => "audio",
            "avi" | "mpg" | "mpeg" | "mp4" | "wmv" => "video",
            "sc" => "script",
            _ => "dotted",
        }
    } else {
        "word"
    }
}

fn classify_node(kind: &NodeKind) -> Option<(String, SupportStatus, String, Option<String>)> {
    match kind {
        NodeKind::NoOp(_) => None,
        NodeKind::Message(m) => {
            let v = if m.voice.is_some() { "V" } else { "-" };
            let s = if m.speaker.is_some() { "S" } else { "-" };
            Some(("message".into(), SupportStatus::Implemented, format!("{v}{s}"), None))
        }
        NodeKind::DeleteVar(_) => Some(("deleteVar".into(), SupportStatus::Implemented, "name".into(), None)),
        NodeKind::SetGlobal(a) => {
            let shape = match &a.value {
                eden_formats::script::AssignValue::Simple(v) => format!("simple({})", classify_arg(v)),
                eden_formats::script::AssignValue::Binary { op, .. } => format!("bin({op})"),
            };
            Some(("setGlobal".into(), SupportStatus::Implemented, shape, None))
        }
        NodeKind::Set(a) => {
            let shape = match &a.value {
                eden_formats::script::AssignValue::Simple(v) => format!("simple({})", classify_arg(v)),
                eden_formats::script::AssignValue::Binary { op, .. } => format!("bin({op})"),
            };
            Some(("set".into(), SupportStatus::Implemented, shape, None))
        }
        NodeKind::If(i) => Some((
            "if".into(),
            SupportStatus::Implemented,
            format!("cmp({})", i.op),
            None,
        )),
        NodeKind::Label(_) => Some(("label".into(), SupportStatus::Implemented, "1".into(), None)),
        NodeKind::Chain(_) => Some(("chain".into(), SupportStatus::Implemented, "1".into(), None)),
        NodeKind::End => Some(("end".into(), SupportStatus::Implemented, "0".into(), None)),
        NodeKind::Goto(_) => Some(("goto".into(), SupportStatus::Implemented, "1".into(), None)),
        NodeKind::Select(s) => Some((
            "select".into(),
            SupportStatus::Implemented,
            format!("choices={}", s.choices.len()),
            None,
        )),
        NodeKind::Stage(s) => {
            let shape = if let Some(native) = &s.native {
                format!(
                    "native(ref={},stands={})",
                    native.reference_position.is_some() as u8,
                    native.stands.len()
                )
            } else {
                format!("legacy({})", s.raw_args.len())
            };
            Some(("stage".into(), SupportStatus::Implemented, shape, None))
        }
        NodeKind::Char(c) => match c {
            CharCmd::Named { command, .. } => {
                let shape = match command {
                    NamedLayerCommand::Define { keep_x: false, .. } => "@define(4)",
                    NamedLayerCommand::Define { keep_x: true, .. } => "@define(3)",
                    NamedLayerCommand::Load { position: Some(_), .. } => "@load(4)",
                    NamedLayerCommand::Load { position: None, .. } => "@load(2)",
                    NamedLayerCommand::MoveOfs { .. } => "@moveofs",
                    NamedLayerCommand::Finish { .. } => "@finish(1)",
                    NamedLayerCommand::FinishAll => "@finish_all(0)",
                    NamedLayerCommand::Update => "@update(0)",
                };
                Some(("char/named".into(), SupportStatus::Implemented, shape.into(), None))
            }
            CharCmd::Load { position: None, .. } => {
                Some(("char".into(), SupportStatus::Implemented, "load(2)".into(), None))
            }
            CharCmd::Load { position: Some(_), .. } => {
                Some(("char".into(), SupportStatus::Implemented, "load(4)".into(), None))
            }
            CharCmd::Pos { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "pos(3)".into(), None))
            }
            CharCmd::Keep { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "keep(1)".into(), None))
            }
            CharCmd::Order { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "order(2)".into(), None))
            }
            CharCmd::Clear { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "clear".into(), None))
            }
            CharCmd::Order2 { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "order2(2)".into(), None))
            }
            CharCmd::Available { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "available(1)".into(), None))
            }
            CharCmd::BlendRate { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "blendrate(2)".into(), None))
            }
            CharCmd::Visible { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "visible(2)".into(), None))
            }
            CharCmd::MoveOfs { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "moveofs".into(), None))
            }
            CharCmd::Seq { .. } => {
                Some(("char".into(), SupportStatus::Implemented, "seq(5)".into(), None))
            }
            CharCmd::Movie { .. } => Some((
                "char".into(),
                SupportStatus::Implemented,
                "movie(2)".into(),
                None,
            )),
            CharCmd::Other { subcmd, args } => {
                let arg_types: Vec<&str> = args.iter().map(classify_arg).collect();
                let shape = format!("other:{subcmd}({})", arg_types.join(","));
                Some((
                    "char".into(),
                    SupportStatus::Partial,
                    shape.clone(),
                    Some(shape),
                ))
            }
        },
        NodeKind::Transition(t) => {
            let mask_ty = classify_arg(&t.mask);
            let shape = format!("kind={},mask={mask_ty}", t.kind);
            // 2 型已按原曲线缩放，历史帧混合仍缺，3–13 暂用淡化；未知整数（含 22）按原程序直切。
            let status = match t.kind {
                Arg::Int(2..=13) => SupportStatus::Partial,
                Arg::Int(_) => SupportStatus::Implemented,
                _ => SupportStatus::Partial,
            };
            let detail = (status == SupportStatus::Partial).then(|| match t.kind {
                Arg::Int(2) => format!("{shape}（原曲线，未混合上一帧）"),
                _ => shape.clone(),
            });
            Some(("transition".into(), status, shape, detail))
        }
        NodeKind::Wait(w) => Some((
            "wait".into(),
            SupportStatus::Implemented,
            classify_arg(&w.frames).into(),
            None,
        )),
        NodeKind::PlayBgm(p) => {
            let shape = format!(
                "argc={},stop={}",
                1 + p.rest.len(),
                (p.file == Arg::Star) as u8
            );
            Some((
                p.command_tag().into(),
                SupportStatus::Implemented,
                shape,
                None,
            ))
        }
        NodeKind::PlaySe(p) => {
            let shape = format!(
                "argc={},loop={},stop={}",
                1 + p.rest.len(),
                p.looping() as u8,
                (p.file == Arg::Star) as u8
            );
            Some((
                p.command_tag().into(),
                SupportStatus::Implemented,
                shape,
                None,
            ))
        }
        NodeKind::PlayVoice(p) => {
            // 原程序只读第一个参数（ef latter 0x47186e），多余参数一律不看。
            let status = SupportStatus::Implemented;
            let rest_types: Vec<&str> = p.rest.iter().map(classify_arg).collect();
            let shape = if rest_types.is_empty() {
                format!("1({})", classify_arg(&p.name))
            } else {
                format!("{}({},{})", 1 + rest_types.len(), classify_arg(&p.name), rest_types.join(","))
            };
            let detail = (status != SupportStatus::Implemented).then(|| shape.clone());
            Some(("playVoice".into(), status, shape, detail))
        }
        NodeKind::Panel(p) => {
            let first = p.args.first().map(|a| a.to_string()).unwrap_or_default();
            let shape = format!("mode={first},argc={}", p.args.len());
            let status = if p.args.len() <= 3 {
                SupportStatus::Implemented
            } else {
                SupportStatus::Partial
            };
            let detail = (status != SupportStatus::Implemented).then(|| shape.clone());
            Some(("panel".into(), status, shape, detail))
        }
        NodeKind::Pragma(p) => {
            let known = matches!(
                p.name.as_str(),
                "skip_enable" | "skip_disable" | "monologue" | "monologue_end" | "clear_global_var" | "clear_local_var"
            ) || p.name.starts_with("enable_")
                || p.name.starts_with("disable_");
            let status = if known {
                SupportStatus::Implemented
            } else {
                SupportStatus::Partial
            };
            let detail = (!known).then(|| p.name.clone());
            Some(("pragma".into(), status, p.name.clone(), detail))
        }
        NodeKind::EndScroll(e) => {
            let shape = format!("flag={},rest={}", e.flag, e.rest.len());
            Some(("endScroll".into(), SupportStatus::Implemented, shape, None))
        }
        NodeKind::Vscroll(s) => Some((
            "vscroll".into(),
            SupportStatus::Implemented,
            format!("argc={}", 1 + usize::from(s.b.is_some())),
            None,
        )),
        NodeKind::Hscroll(s) => Some((
            "hscroll".into(),
            SupportStatus::Implemented,
            format!("argc={}", 1 + usize::from(s.b.is_some())),
            None,
        )),
        NodeKind::Scroll(s) => {
            let argc = 1
                + usize::from(s.y.is_some())
                + usize::from(s.n.is_some())
                + usize::from(s.flag.is_some());
            let shape = match &s.flag {
                Some(f) => format!("argc={argc},flag={f}"),
                None => format!("argc={argc}"),
            };
            Some(("scroll".into(), SupportStatus::Implemented, shape, None))
        }
        NodeKind::ScrollXf(s) => Some((
            "scrollXF".into(),
            if matches!(s.mode, 0..=2) { SupportStatus::Implemented } else { SupportStatus::Partial },
            format!("mode={}", s.mode),
            (!matches!(s.mode, 0..=2)).then(|| format!("mode={}", s.mode)),
        )),
        NodeKind::ShakeScreen(s) => {
            let mode = s.mode.to_string();
            // 原程序只看首字母（ef first 0x4d9bf0）：Z/V/H/O 各有模式，T 是另一种模式（本引擎未实现），
            // 其余一律随机方向。
            let known = !mode.as_bytes().first().is_some_and(|b| b.eq_ignore_ascii_case(&b'T'));
            let status = if known {
                SupportStatus::Implemented
            } else {
                SupportStatus::Partial
            };
            let shape = format!("mode={mode}");
            let detail = (!known).then(|| shape.clone());
            Some(("shakeScreen".into(), status, shape, detail))
        }
        NodeKind::Effect(e) => {
            let name = e.name.to_string();
            let known = matches!(
                name.as_str(),
                "CrossFade" | "CrossFade2" | "Firefly" | "WScroll2" | "WScrollST" | "Snow" | "SnowH" | "Snow2"
                    | "Snow2H" | "Snow2HR" | "Rain" | "Cutin" | "fadeout" | "end" | "*"
            );
            let status = if known {
                SupportStatus::Implemented
            } else {
                SupportStatus::Partial
            };
            let argc = 1 + usize::from(e.name2.is_some()) + e.ints.len();
            let shape = format!("{name}(argc={argc})");
            let detail = (!known).then(|| {
                let n2 = e.name2.as_ref().map(classify_arg).unwrap_or("-");
                format!("{name} n2={n2} ints={}", e.ints.len())
            });
            Some(("effect".into(), status, shape, detail))
        }
        NodeKind::Effect2(e) => {
            let name = e.name.to_string();
            let known = matches!(name.as_str(), "SnowH" | "Snow" | "fadeout" | "end" | "*");
            let status = if known {
                SupportStatus::Implemented
            } else {
                SupportStatus::Partial
            };
            let argc = 1 + usize::from(e.name2.is_some()) + e.ints.len();
            let shape = format!("{name}(argc={argc})");
            let detail = (!known).then(|| {
                let n2 = e.name2.as_ref().map(classify_arg).unwrap_or("-");
                format!("{name} n2={n2} ints={}", e.ints.len())
            });
            Some(("effect2".into(), status, shape, detail))
        }
        NodeKind::Movie(m) => {
            // `.movie2` 没有编号，多出音轨、采样率、声道三个参数。
            let base = if m.audio.is_some() { 4 } else { 2 };
            let argc = base
                + usize::from(m.w.is_some())
                + usize::from(m.h.is_some())
                + usize::from(m.skip.is_some())
                + usize::from(m.x.is_some())
                + usize::from(m.y.is_some());
            let skip = m
                .skip
                .as_ref()
                .map(|a| a.to_string())
                .unwrap_or_else(|| "-".into());
            Some((
                kind.tag().into(),
                SupportStatus::Implemented,
                format!("argc={argc},skip={skip}"),
                None,
            ))
        }
        NodeKind::Screen(f) | NodeKind::Overlay(f) => Some((
            kind.tag().into(),
            SupportStatus::Implemented,
            format!("argc={}", 2 + usize::from(f.fg.is_some())),
            None,
        )),
        NodeKind::HsvFilter(_) => {
            Some(("HSVfilter".into(), SupportStatus::Implemented, "argc=6".into(), None))
        }
        NodeKind::Frame(f) => Some((
            "frame".into(),
            SupportStatus::Implemented,
            classify_word(&f.file).into(),
            None,
        )),
        NodeKind::Cutin(c) => {
            let shape = match c {
                Cutin::Load(_) => "load",
                Cutin::Present(_) => "present",
                Cutin::Release(_) => "release",
                Cutin::ReleaseAll => "releaseall",
            };
            Some(("cutin".into(), SupportStatus::Implemented, shape.into(), None))
        }
        NodeKind::RotateFg(r) => {
            let status = if matches!((r.sub.as_str(), r.args.len()),
                ("end" | "wait", 0) | ("start", 8) | ("set", 5)) {
                SupportStatus::Implemented
            } else {
                SupportStatus::Partial
            };
            let shape = format!("{}(argc={})", r.sub, r.args.len());
            let detail = (status != SupportStatus::Implemented).then(|| shape.clone());
            Some(("rotateFG".into(), status, shape, detail))
        }
        NodeKind::Raw(r) => {
            let tokens: Vec<&str> = r.text.split_whitespace().collect();
            let args: Vec<&str> = tokens.iter().skip(1).map(|t| classify_word(t)).collect();
            let shape = format!("argc={}({})", args.len(), args.join(","));
            // Include non-sensitive structural detail (up to 8 tokens) for diagnosis.
            let detail = tokens.iter().take(8).copied().collect::<Vec<_>>().join(" ");
            Some((
                r.tag.clone(),
                SupportStatus::Unimplemented,
                shape,
                Some(detail),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_skip_and_variable_commands() {
        let ir = ScriptIr::parse(".pragma skip_disable\n.deleteVar x\n.pragma skip_enable");
        let mut report = CoverageReport::new("synthetic","ja");
        report.analyze_script("a",&ir);
        assert_eq!(report.implemented_lines,3);
    }

    #[test]
    fn reports_fallback_transitions_separately() {
        let ir = ScriptIr::parse(".transition 0 * 40\n.transition 1 mask.png 30\n.transition 17 * 40\n.transition 22 * 40\n.transition 2 * 40");
        let mut report = CoverageReport::new("test", "ja");
        report.analyze_script("test.sc", &ir);
        assert_eq!((report.implemented_lines, report.partial_lines), (4, 1));
    }

    #[test]
    fn classifies_implemented_partial_and_unimplemented_commands() {
        let ir = ScriptIr::parse(
            "\
.stage * bg.png 0 0\n\
.char custom 1 2\n\
.effect Unknown 30\n\
.pragma custom_flag\n\
@unknown_cmd foo 10 20\n\
.end\n",
        );
        let mut report = CoverageReport::new("synthetic", "ja");
        report.analyze_script("synthetic.sc", &ir);
        assert_eq!(report.scripts_total, 1);
        assert_eq!(report.command_lines, 6);
        assert_eq!(report.implemented_lines, 2);
        assert_eq!(report.partial_lines, 3);
        assert_eq!(report.unimplemented_lines, 1);
        assert_eq!(report.commands["stage"].status, SupportStatus::Implemented);
        assert_eq!(report.commands["char"].status, SupportStatus::Partial);
        assert_eq!(report.commands["effect"].status, SupportStatus::Partial);
        assert_eq!(report.commands["pragma"].status, SupportStatus::Partial);
        assert_eq!(
            report.commands["@unknown_cmd"].status,
            SupportStatus::Unimplemented
        );
    }

    #[test]
    fn classifies_stage_filters_frame_cutin_and_ignored_lines() {
        let ir = ScriptIr::parse(
            "\
.screen * grad.png *\n\
.overlay a.png b.png\n\
.HSVfilter 0 -20 0 0 -20 0\n\
.frame finder.png\n\
.cutin present img.png\n\
.rotateFG end\n\
.rotateFG start 1 2\n\
.effect Snow2HR leaf 40 -300\n\
.effect Cutin c.png 0 200\n\
.shakeScreen O 3 100\n\
.shakeScreen T 3 100\n\
.playVoice v001 extra 1\n\
..message\n\
.pwanel 1\n",
        );
        let mut report = CoverageReport::new("synthetic", "ja");
        report.analyze_script("synthetic.sc", &ir);
        for tag in ["screen", "overlay", "HSVfilter", "frame", "cutin", "playVoice", "effect"] {
            assert_eq!(report.commands[tag].status, SupportStatus::Implemented, "{tag}");
        }
        assert_eq!(report.commands["rotateFG"].status, SupportStatus::Partial);
        assert_eq!(report.commands["shakeScreen"].status, SupportStatus::Partial);
        assert_eq!(report.partial_lines, 2);
        assert_eq!(report.ignored_lines, 2);
        assert_eq!(report.ignored.get(".pwanel"), Some(&1));
    }
}
