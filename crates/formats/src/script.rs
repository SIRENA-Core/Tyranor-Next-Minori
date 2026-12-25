use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
pub const MAX_SE_CHANNELS: usize = 16;
pub const SE_CHANNEL_NAMES: [&str; MAX_SE_CHANNELS] = ["se1","se2","se3","se4","se5","se6","se7","se8","se9","se10","se11","se12","se13","se14","se15","se16"];
const SE_COMMAND_TAGS: [&str; MAX_SE_CHANNELS] = ["playSE","playSE2","playSE3","playSE4","playSE5","playSE6","playSE7","playSE8","playSE9","playSE10","playSE11","playSE12","playSE13","playSE14","playSE15","playSE16"];
pub const KNOWN_TAGS: &[&str] = &[
    "deleteVar",
    "setGlobal",
    "set",
    "if",
    "label",
    "chain",
    "end",
    "stage",
    "char",
    "select",
    "transition",
    "wait",
    "message",
    "playBGM",
    "playBGM2",
    "playSE",
    "playSE2",
    "playSE3",
    "panel",
    "pragma",
    "goto",
    "endScroll",
    "vscroll",
    "hscroll",
    "scroll",
    "scrollXF",
    "playVoice",
    "shakeScreen",
    "effect",
    "effect2",
    "movie",
    "movie2",
];
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ScriptIr {
    pub nodes: Vec<Node>,
}

#[cfg(test)]
mod translation_tests {
    use super::*;
    #[test]
    fn decodes_gbk_body_without_corrupting_cp932_speaker() {
        let mut script = b".message\t1\ttest-voice\t@".to_vec();
        script.extend(crate::encoding::string_to_cp932("　亮　"));
        script.push(b'\t');
        script.extend(encoding_rs::GBK.encode("测试文本\\v\\a").0.iter());
        let ir = ScriptIr::parse_chinese_bytes(&script);
        let NodeKind::Message(message) = &ir.nodes[0].kind else { panic!("message was not parsed"); };
        assert_eq!(message.speaker.as_ref().unwrap().text, "　亮　");
        assert!(ir.serialize().contains("测试文本"));
        assert!(ir.serialize().contains("\\v\\a"));
    }
    #[test]
    fn decodes_gbk_extension_speaker_without_touching_cp932_names() {
        for (name, gbk) in [("纮", true), ("　纮　", true), ("　景　", true), ("ミズキ", false), ("　亮　", false), ("すみれ", false)] {
            let mut script = b".message 420  ".to_vec();
            if gbk { script.extend(encoding_rs::GBK.encode(name).0.iter()); }
            else { script.extend(crate::encoding::string_to_cp932(name)); }
            script.push(b' ');
            script.extend(encoding_rs::GBK.encode("测试文本").0.iter());
            let ir = ScriptIr::parse_chinese_bytes(&script);
            let NodeKind::Message(message) = &ir.nodes[0].kind else { panic!("message was not parsed"); };
            assert_eq!(message.speaker.as_ref().unwrap().text, name);
        }
    }
    #[test]
    fn accepts_utf8_translations_and_tab_commands() {
        let ir = ScriptIr::parse_chinese_bytes(".wait\t10\r\n.message\t1\tvoice\t@姓名\t合成测试文本".as_bytes());
        assert!(matches!(ir.nodes[0].kind, NodeKind::Wait(_)));
        assert!(ir.serialize().contains("姓名 合成测试文本"));
    }
    #[test]
    fn decodes_gbk_select_and_mixed_speaker_encodings() {
        let mut script = b".message 10 v01 @".to_vec();
        script.extend(crate::encoding::string_to_cp932("　翠　"));
        script.push(b' ');
        script.extend(encoding_rs::GBK.encode("明天见").0.iter());
        script.extend_from_slice(b"\r\n.message 20 v02 @");
        script.extend(encoding_rs::GBK.encode("诗音").0.iter());
        script.push(b' ');
        script.extend(encoding_rs::GBK.encode("简体名测试").0.iter());
        script.extend_from_slice(b"\r\n.select ");
        script.extend(encoding_rs::GBK.encode("花田:label1 图书馆:label2").0.iter());
        let ir = ScriptIr::try_parse_chinese_bytes(&script).expect("valid mixed-encoding chinese script");
        let NodeKind::Message(m0) = &ir.nodes[0].kind else { panic!("m0 missing"); };
        assert_eq!(m0.speaker.as_ref().unwrap().text, "　翠　");
        assert!(m0.body_text().contains("明天见"));
        let NodeKind::Message(m1) = &ir.nodes[1].kind else { panic!("m1 missing"); };
        assert_eq!(m1.speaker.as_ref().unwrap().text, "诗音");
        let NodeKind::Select(sel) = &ir.nodes[2].kind else { panic!("select missing"); };
        assert_eq!(sel.choices.len(), 2);
        assert_eq!(sel.choices[0].text, "花田");
        assert_eq!(sel.choices[0].target, "label1");
        assert_eq!(sel.choices[1].text, "图书馆");
        assert_eq!(sel.choices[1].target, "label2");
    }
    #[test]
    fn recovers_gbk_fullwidth_resource_name_in_command_line() {
        let mut script = b"@stage * bg_0030".to_vec();
        script.extend_from_slice(&[0xa3, 0xed]); // GBK full-width 'ｍ'
        script.extend_from_slice(b"52_01.png 0 0\r\n");
        let ir = ScriptIr::try_parse_chinese_bytes(&script).expect("valid script");
        let NodeKind::Stage(st) = &ir.nodes[0].kind else { panic!("stage missing"); };
        assert_eq!(st.file.to_string(), "bg_0030ｍ52_01.png");
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub line: u32,
    /// 行首 `[x]` 版本前缀（如 ef - the first tale 的 `[e]` 优化演出脚本、`[j]` 初版演出脚本）。
    /// 原程序解析时把前缀字母记在指令上（0x4ca5f1），执行时与设置页所选版本比对，不一致就跳过（0x4e3570）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edition: Option<char>,
    pub kind: NodeKind,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NodeKind {
    NoOp(NoOp),
    Message(Message),
    DeleteVar(String),
    SetGlobal(Assign),
    Set(Assign),
    If(If),
    Label(Label),
    Chain(Chain),
    End,
    Stage(Stage),
    Char(CharCmd),
    Select(Select),
    Transition(Transition),
    Wait(Wait),
    PlayBgm(PlayBgm),
    PlaySe(PlaySe),
    Panel(Panel),
    Pragma(Pragma),
    Goto(Goto),
    EndScroll(EndScroll),
    Vscroll(Scroll2),
    Hscroll(Scroll2),
    Scroll(Scroll3),
    ScrollXf(ScrollXf),
    PlayVoice(PlayVoice),
    ShakeScreen(ShakeScreen),
    Effect(Effect),
    Effect2(Effect),
    Movie(Movie),
    Screen(ScreenFilter),
    Overlay(ScreenFilter),
    HsvFilter(HsvFilter),
    Frame(Frame),
    Cutin(Cutin),
    RotateFg(Rotate),
    Raw(Raw),
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoOp {
    pub kind: NoOpKind,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NoOpKind {
    Comment(String),
    Blank,
    /// 行首第一个词不在原程序命令表里（如 `..message`、`.pwanel`、误入脚本的正文、
    /// `[j]:.wait` 去掉前缀后的 `:.wait`）。原程序加载脚本时查不到这个词就整行丢弃、
    /// 从不执行（ef first 0x4ca510 返回 false，主加载循环 0x4caea6 不检查返回值）。
    Unregistered(String),
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Arg {
    Star,
    Int(i64),
    Word(String),
}
impl Arg {
    fn parse(s: &str) -> Arg {
        if s == "*" {
            Arg::Star
        } else if let Ok(v) = s.parse::<i64>() {
            if v.to_string() == s { Arg::Int(v) } else { Arg::Word(s.to_string()) }
        } else {
            Arg::Word(s.to_string())
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Arg::Int(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_flag(&self) -> Option<bool> {
        let c = match self {
            Arg::Word(s) => s.chars().next()?,
            _ => return None,
        };
        match c {
            '1'..='9' | 't' | 'T' => Some(true),
            '0' | 'f' | 'F' => Some(false),
            _ => None,
        }
    }
    pub fn script_int(&self, default: i64) -> i64 {
        match self {
            Arg::Int(v) => *v,
            Arg::Word(s) => scan_int_prefix(s).unwrap_or(default),
            Arg::Star => default,
        }
    }
}
fn scan_int_prefix(s: &str) -> Option<i64> {
    let s = s.trim_start();
    let bytes = s.as_bytes();
    let mut i = usize::from(bytes.first().is_some_and(|b| *b == b'+' || *b == b'-'));
    let digits = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    (i > digits).then(|| s[..i].parse().ok()).flatten()
}
impl fmt::Display for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Arg::Star => write!(f, "*"),
            Arg::Int(v) => write!(f, "{v}"),
            Arg::Word(s) => write!(f, "{s}"),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub no: u32,
    pub voice: Option<VoiceRef>,
    pub speaker: Option<Speaker>,
    pub body: Vec<BodyToken>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceRef {
    pub name: String,
    pub coords: Vec<i32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Speaker {
    pub sep: Option<SpeakerSep>,
    pub text: String,
}
impl Speaker {
    pub fn token(&self) -> String {
        match self.sep {
            Some(s) => format!("{}{}", s.ch(), self.text),
            None => self.text.clone(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeakerSep {
    At,
    Hash,
}
impl SpeakerSep {
    pub fn ch(self) -> char {
        match self {
            SpeakerSep::At => '@',
            SpeakerSep::Hash => '#',
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BodyToken {
    Text(String),
    Ctrl(String),
}
impl Message {
    pub fn body_text(&self) -> String {
        self.body
            .iter()
            .map(|t| match t {
                BodyToken::Text(s) | BodyToken::Ctrl(s) => s.as_str(),
            })
            .collect()
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assign {
    pub var: String,
    pub value: AssignValue,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AssignValue {
    Simple(Arg),
    Binary { lhs: Arg, op: BinOp, rhs: Arg },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinOp {
    Or,
    And,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}
impl BinOp {
    fn parse(s: &str) -> Option<BinOp> {
        Some(
            match s {
                "|" => BinOp::Or,
                "&" => BinOp::And,
                "+" => BinOp::Add,
                "-" => BinOp::Sub,
                "*" => BinOp::Mul,
                "/" => BinOp::Div,
                "%" => BinOp::Mod,
                _ => return None,
            },
        )
    }
}
impl fmt::Display for BinOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            BinOp::Or => "|",
            BinOp::And => "&",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
        };
        write!(f, "{s}")
    }
}
impl fmt::Display for AssignValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssignValue::Simple(a) => write!(f, "{a}"),
            AssignValue::Binary { lhs, op, rhs } => write!(f, "{lhs} {op} {rhs}"),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct If {
    pub var: String,
    pub op: CmpOp,
    pub value: Arg,
    pub target: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CmpOp {
    Eq,
    Ne,
    Le,
    Ge,
    Lt,
    Gt,
}
impl CmpOp {
    fn parse(s: &str) -> Option<CmpOp> {
        Some(
            match s {
                "==" => CmpOp::Eq,
                "!=" => CmpOp::Ne,
                "<=" => CmpOp::Le,
                ">=" => CmpOp::Ge,
                "<" => CmpOp::Lt,
                ">" => CmpOp::Gt,
                _ => return None,
            },
        )
    }
}
impl fmt::Display for CmpOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            CmpOp::Eq => "==",
            CmpOp::Ne => "!=",
            CmpOp::Le => "<=",
            CmpOp::Ge => ">=",
            CmpOp::Lt => "<",
            CmpOp::Gt => ">",
        };
        write!(f, "{s}")
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chain {
    pub script: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    pub layer: Arg,
    pub file: Arg,
    pub x: Arg,
    pub y: Arg,
    #[serde(default)]
    pub raw_args: Vec<Arg>,
    #[serde(default)]
    pub native: Option<crate::native_stage::NativeStage>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NamedLayerCommand {
    Define { name: String, z: i64, position: [i32; 2], keep_x: bool },
    Load { name: String, file: String, position: Option<[i32; 2]> },
    MoveOfs {
        name: String,
        dx: i32,
        dy: i32,
        duration: u32,
        target_alpha: Option<u8>,
    },
    Finish { name: String },
    FinishAll,
    Update,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CharCmd {
    Named { command: NamedLayerCommand, source: String },
    Load { id: i64, file: String, position: Option<[i32; 2]> },
    Pos { id: i64, x: i64, y: i64 },
    Keep { id: i64 },
    Order { id: i64, z: i64 },
    Order2 { id: i64, z: i64 },
    /// 清掉 `from..=to` 槽；省略参数时原程序取 -1，即 1 号槽；首参为 0 清全部。
    Clear { from: i64, to: i64 },
    Available { id: i64 },
    BlendRate { target: String, rate: u8 },
    Visible { target: String, visible: bool },
    MoveOfs {
        id: i64,
        dx: i32,
        dy: i32,
        duration: u32,
        target_alpha: Option<u8>,
    },
    Movie { target: String, file: String },
    /// `.char seq <id> <t|f> <帧数> <每秒帧数> <保留>`：立绘图按 `名字_0001.png` 起的连号逐帧循环播放；
    /// 第二个参数首字母为 `t`/`T` 才播放，其它值停止（`sppl1_en.exe` 0x44f1a6 解析、0x411bb0 执行）。
    Seq { id: i64, play: bool, count: i64, fps: i64, reserved: i64 },
    Other { subcmd: String, args: Vec<Arg> },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectChoice {
    pub text: String,
    pub target: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Select {
    pub choices: Vec<SelectChoice>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScrollXf {
    pub bg_x0: i64,
    pub bg_y0: i64,
    pub bg_x1: i64,
    pub bg_y1: i64,
    pub fg_x0: i64,
    pub fg_y0: i64,
    pub fg_x1: i64,
    pub fg_y1: i64,
    pub duration: i64,
    pub mode: i64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: Arg,
    pub mask: Arg,
    pub frames: Arg,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wait {
    pub frames: Arg,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayBgm {
    #[serde(default)]
    pub secondary: bool,
    pub file: Arg,
    pub rest: Vec<Arg>,
}
impl PlayBgm {
    pub fn command_tag(&self) -> &'static str {
        if self.secondary { "playBGM2" } else { "playBGM" }
    }
    pub fn state_prefix(&self) -> &'static str {
        if self.secondary { "bgm2" } else { "bgm" }
    }
    pub fn fade_in(&self) -> i64 {
        self.rest.first().map_or(1, |a| a.script_int(2))
    }
    pub fn fade_out(&self) -> i64 {
        self.rest.get(1).map_or(1, |a| a.script_int(2))
    }
    pub fn volume(&self) -> i64 {
        self.rest.get(2).map_or(100, |a| a.script_int(100))
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaySe {
    pub se2: bool,
    #[serde(default)]
    pub channel: usize,
    pub file: Arg,
    pub volume: Option<i64>,
    pub rest: Vec<Arg>,
}
impl PlaySe {
    pub fn channel_index(&self) -> usize { if self.channel == 0 && self.se2 { 1 } else { self.channel } }
    pub fn command_tag(&self) -> &'static str { SE_COMMAND_TAGS.get(self.channel_index()).copied().unwrap_or("playSE?") }

    pub fn looping(&self) -> bool {
        matches!(
            self.rest.first(), Some(Arg::Word(s)) if s.as_bytes().first() == Some(& b't')
        )
    }
    pub fn fade_in(&self) -> i64 {
        self.rest.get(1).map_or(2, |a| a.script_int(2))
    }
    pub fn fade_out(&self) -> i64 {
        self.rest.get(2).map_or(2, |a| a.script_int(2))
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub args: Vec<Arg>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pragma {
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Raw {
    pub tag: String,
    pub text: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Goto {
    pub target: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndScroll {
    pub flag: Arg,
    pub rest: Vec<Arg>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scroll2 {
    pub a: Arg,
    pub b: Option<Arg>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scroll3 {
    pub x: Arg,
    pub y: Option<Arg>,
    pub n: Option<Arg>,
    #[serde(default)]
    pub flag: Option<Arg>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayVoice {
    pub name: Arg,
    pub rest: Vec<Arg>,
}
/// `.screen` / `.overlay`：两个参数是 `背景 立绘`，三个参数是 `前景 背景 立绘`；`*` 清空。
/// 两个参数时前景保持原值（`fg` 为 `None`）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenFilter {
    pub fg: Option<String>,
    pub bg: String,
    pub st: String,
}
/// `.HSVfilter bgH bgS bgV stH stS stV`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HsvFilter {
    pub values: [i64; 6],
}
/// `.frame <图>`：`*` 清除（`file` 为空）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub file: String,
}
/// `.cutin load|present|release <图>` 与 `.cutin releaseall`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Cutin {
    Load(String),
    Present(String),
    Release(String),
    ReleaseAll,
}
/// `.rotateFG start|wait|set|end ...`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rotate {
    pub sub: String,
    pub args: Vec<Arg>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShakeScreen {
    pub mode: Arg,
    pub a: Arg,
    pub b: Arg,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub name: Arg,
    pub name2: Option<Arg>,
    pub ints: Vec<Arg>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Movie {
    /// `.movie` 的编号；`.movie2` 没有编号，固定为 `*`。
    pub id: Arg,
    pub file: Arg,
    pub w: Option<Arg>,
    pub h: Option<Arg>,
    pub skip: Option<Arg>,
    pub x: Option<Arg>,
    pub y: Option<Arg>,
    /// `.movie2` 的独立音轨。有值时这条指令按 `.movie2` 序列化。
    #[serde(default)]
    pub audio: Option<MovieAudio>,
}
/// `.movie2 <视频> <宽> <高> <音轨> <采样率> <声道> [可跳过] [x] [y]` 里的音轨部分。
/// 视频流本身不带声音，音轨与画面同时开始、随画面结束或跳过一起停止。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MovieAudio {
    pub file: Arg,
    pub rate: Arg,
    pub channels: Arg,
}
/// 拆出行首的 [e] / [j] 版本前缀（第 3 个字符是 `]`）。前缀之后的内容照常解析：
/// `[e].wait 20` 是带 `e` 前缀的 `.wait 20`；`[j]:.wait 200` 去掉前缀后首词是 `:.wait`，
/// 原程序的命令表里没有这个词，整行在加载时就被丢弃，两种版本都不执行。
pub fn split_edition(line: &str) -> (Option<char>, &str) {
    let b = line.as_bytes();
    if b.len() >= 3 && b[0] == b'[' && b[2] == b']' && matches!(b[1], b'e' | b'j') {
        (Some(b[1] as char), &line[3..])
    } else {
        (None, line)
    }
}
/// 统计脚本字节里的 GB2312 双字节字数与其它非 ASCII 字节数，用于判断原生简体中文版的脚本编码。
/// 日文 CP932 文本里假名与多数汉字的尾字节会落到 GB2312 范围之外，很难全是 GB2312 双字节。
pub fn gb2312_pair_stats(bytes: &[u8]) -> (usize, usize) {
    let (mut pairs, mut other) = (0usize, 0usize);
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            i += 1;
        } else if (0xa1..=0xfe).contains(&b) && bytes.get(i + 1).is_some_and(|t| (0xa1..=0xfe).contains(t)) {
            pairs += 1;
            i += 2;
        } else {
            other += 1;
            i += 1;
        }
    }
    (pairs, other)
}
fn is_pure_gb2312_or_ascii(bytes: &[u8]) -> bool {
    let mut i = 0;
    let mut has_non_ascii = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            i += 1;
        } else if (0xa1..=0xfe).contains(&b) {
            let Some(&trail) = bytes.get(i + 1) else {
                return false;
            };
            if !(0xa1..=0xfe).contains(&trail) {
                return false;
            }
            has_non_ascii = true;
            i += 2;
        } else {
            return false;
        }
    }
    has_non_ascii
}
fn decode_localized_speaker(bytes: &[u8]) -> String {
    if bytes.is_ascii() {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    if is_pure_gb2312_or_ascii(bytes) {
        let (gbk, errors) = encoding_rs::GBK.decode_without_bom_handling(bytes);
        if !errors {
            return gbk.into_owned();
        }
    }
    let shift_jis = crate::encoding::cp932_to_string(bytes);
    // GBK 扩展区汉字（如「纮」C0 80）的尾字节不在 GB2312 范围，按 CP932 会成为半角片假名或控制符。
    if shift_jis.chars().any(|c| matches!(c, '\u{80}'..='\u{9f}' | '\u{ff61}'..='\u{ff9f}' | '\u{fffd}')) {
        let (gbk, errors) = encoding_rs::GBK.decode_without_bom_handling(bytes);
        if !errors {
            return gbk.into_owned();
        }
    }
    shift_jis
}
impl ScriptIr {
    /// Translation archives can retain CP932 command metadata/speakers while
    /// replacing message bodies and `.select` choices with GBK and separators
    /// with tabs.
    pub fn try_parse_chinese_bytes(bytes: &[u8]) -> Result<ScriptIr, &'static str> {
        Self::parse_chinese_bytes_inner(bytes, true)
    }
    pub fn parse_chinese_bytes(bytes: &[u8]) -> ScriptIr {
        Self::parse_chinese_bytes_inner(bytes, false).expect("non-strict parse cannot fail")
    }
    fn parse_chinese_bytes_inner(bytes: &[u8], strict: bool) -> Result<ScriptIr, &'static str> {
        if let Ok(text) = std::str::from_utf8(bytes) {
            return Ok(Self::parse(
                &text.trim_start_matches('\u{feff}').replace('\t', " "),
            ));
        }
        let mut text = String::new();
        for line in bytes.split(|byte| *byte == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            // 先拆版本标记，避免带标记的台词退回整行 CP932 解码。
            let line = if line.starts_with(b"[e]") || line.starts_with(b"[j]") {
                text.push_str(std::str::from_utf8(&line[..3]).unwrap());
                &line[3..]
            } else { line };
            let delimiter = if line.starts_with(b".message\t") {
                b'\t'
            } else {
                b' '
            };
            let fields: Vec<_> = line.splitn(5, |byte| *byte == delimiter).collect();
            if fields.len() == 5 && fields[0] == b".message" {
                for field in &fields[..3] {
                    text.push_str(&crate::encoding::cp932_or_gbk_to_string(field));
                    text.push(' ');
                }
                text.push_str(&decode_localized_speaker(fields[3]));
                text.push(' ');
                let (body, errors) = encoding_rs::GBK.decode_without_bom_handling(fields[4]);
                if errors {
                    if strict {
                        return Err("GBK 编码无效");
                    }
                    log::warn!("GBK message contains invalid bytes");
                }
                text.push_str(&body.replace('\t', " "));
            } else if line.starts_with(b".select ") || line.starts_with(b".select\t") {
                let (decoded, errors) = encoding_rs::GBK.decode_without_bom_handling(line);
                if errors {
                    if strict {
                        return Err("GBK 编码无效");
                    }
                    log::warn!("GBK select contains invalid bytes");
                }
                text.push_str(&decoded.replace('\t', " "));
            } else {
                text.push_str(&crate::encoding::cp932_or_gbk_to_string(line).replace('\t', " "));
            }
            text.push('\n');
        }
        Ok(Self::parse(&text))
    }
    pub fn parse_bytes(bytes: &[u8]) -> ScriptIr {
        Self::parse(&crate::encoding::cp932_to_string(bytes))
    }
    pub fn parse(text: &str) -> ScriptIr {
        let nodes = text
            .lines()
            .enumerate()
            .map(|(i, line)| {
                let (edition, body) = split_edition(line);
                Node {
                    line: i as u32 + 1,
                    edition,
                    kind: parse_line(body),
                }
            })
            .collect();
        ScriptIr { nodes }
    }
    pub fn serialize(&self) -> String {
        let mut s = String::new();
        for n in &self.nodes {
            if let Some(edition) = n.edition {
                s.push('[');
                s.push(edition);
                s.push(']');
            }
            s.push_str(&n.kind.to_line());
            s.push_str("\r\n");
        }
        s
    }
    pub fn stats(&self) -> ScriptStats {
        let mut st = ScriptStats::default();
        for n in &self.nodes {
            st.lines += 1;
            match &n.kind {
                NodeKind::NoOp(_) => {}
                NodeKind::Raw(r) => {
                    st.command_lines += 1;
                    st.raw += 1;
                    *st.raw_by_tag.entry(r.tag.clone()).or_insert(0) += 1;
                    if KNOWN_TAGS.contains(&r.tag.as_str()) {
                        st.known_tag_lines += 1;
                    }
                }
                kind => {
                    st.command_lines += 1;
                    st.structured += 1;
                    if KNOWN_TAGS.contains(&kind.tag()) {
                        st.known_tag_lines += 1;
                        st.known_tag_structured += 1;
                    }
                }
            }
        }
        st
    }
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ScriptStats {
    pub lines: usize,
    pub command_lines: usize,
    pub structured: usize,
    pub raw: usize,
    pub known_tag_lines: usize,
    pub known_tag_structured: usize,
    pub raw_by_tag: BTreeMap<String, usize>,
}
impl ScriptStats {
    pub fn known_structured_rate(&self) -> Option<f64> {
        if self.known_tag_lines == 0 {
            None
        } else {
            Some(self.known_tag_structured as f64 / self.known_tag_lines as f64)
        }
    }
    pub fn merge(&mut self, other: &ScriptStats) {
        self.lines += other.lines;
        self.command_lines += other.command_lines;
        self.structured += other.structured;
        self.raw += other.raw;
        self.known_tag_lines += other.known_tag_lines;
        self.known_tag_structured += other.known_tag_structured;
        for (k, v) in &other.raw_by_tag {
            *self.raw_by_tag.entry(k.clone()).or_insert(0) += v;
        }
    }
}
impl NodeKind {
    pub fn tag(&self) -> &str {
        match self {
            NodeKind::NoOp(_) => "",
            NodeKind::Message(_) => "message",
            NodeKind::DeleteVar(_) => "deleteVar",
            NodeKind::SetGlobal(_) => "setGlobal",
            NodeKind::Set(_) => "set",
            NodeKind::If(_) => "if",
            NodeKind::Label(_) => "label",
            NodeKind::Chain(_) => "chain",
            NodeKind::End => "end",
            NodeKind::Stage(_) => "stage",
            NodeKind::Char(_) => "char",
            NodeKind::Select(_) => "select",
            NodeKind::Transition(_) => "transition",
            NodeKind::Wait(_) => "wait",
            NodeKind::PlayBgm(p) => p.command_tag(),
            NodeKind::PlaySe(se) => se.command_tag(),
            NodeKind::Panel(_) => "panel",
            NodeKind::Pragma(_) => "pragma",
            NodeKind::Goto(_) => "goto",
            NodeKind::EndScroll(_) => "endScroll",
            NodeKind::Vscroll(_) => "vscroll",
            NodeKind::Hscroll(_) => "hscroll",
            NodeKind::Scroll(_) => "scroll",
            NodeKind::ScrollXf(_) => "scrollXF",
            NodeKind::PlayVoice(_) => "playVoice",
            NodeKind::ShakeScreen(_) => "shakeScreen",
            NodeKind::Effect(_) => "effect",
            NodeKind::Effect2(_) => "effect2",
            NodeKind::Movie(m) if m.audio.is_some() => "movie2",
            NodeKind::Movie(_) => "movie",
            NodeKind::Screen(_) => "screen",
            NodeKind::Overlay(_) => "overlay",
            NodeKind::HsvFilter(_) => "HSVfilter",
            NodeKind::Frame(_) => "frame",
            NodeKind::Cutin(_) => "cutin",
            NodeKind::RotateFg(_) => "rotateFG",
            NodeKind::Raw(r) => r.tag.as_str(),
        }
    }
    pub fn to_line(&self) -> String {
        fn join(tag: &str, parts: &[String]) -> String {
            let mut s = String::from(tag);
            for p in parts {
                s.push(' ');
                s.push_str(p);
            }
            s
        }
        match self {
            NodeKind::NoOp(n) => {
                match &n.kind {
                    NoOpKind::Comment(t) => format!(";{t}"),
                    NoOpKind::Blank => String::new(),
                    NoOpKind::Unregistered(t) => t.clone(),
                }
            }
            NodeKind::Message(m) => {
                let mut s = format!(".message {}", m.no);
                s.push(' ');
                if let Some(v) = &m.voice {
                    s.push_str(&v.name);
                    if !v.coords.is_empty() {
                        let cs: Vec<String> = v
                            .coords
                            .iter()
                            .map(|c| c.to_string())
                            .collect();
                        s.push('[');
                        s.push_str(&cs.join(","));
                        s.push(']');
                    }
                }
                s.push(' ');
                if let Some(sp) = &m.speaker {
                    s.push_str(&sp.token());
                }
                s.push(' ');
                s.push_str(&m.body_text());
                s
            }
            NodeKind::DeleteVar(name) => format!(".deleteVar {name}"),
            NodeKind::SetGlobal(a) => {
                join(".setGlobal", &[a.var.clone(), "=".into(), a.value.to_string()])
            }
            NodeKind::Set(a) => {
                join(".set", &[a.var.clone(), "=".into(), a.value.to_string()])
            }
            NodeKind::If(i) => {
                join(
                    ".if",
                    &[
                        i.var.clone(),
                        i.op.to_string(),
                        i.value.to_string(),
                        i.target.clone(),
                    ],
                )
            }
            NodeKind::Label(l) => join(".label", std::slice::from_ref(&l.name)),
            NodeKind::Chain(c) => join(".chain", std::slice::from_ref(&c.script)),
            NodeKind::End => ".end".into(),
            NodeKind::Stage(t) => {
                if !t.raw_args.is_empty() {
                    let parts: Vec<String> = t.raw_args.iter().map(|a| a.to_string()).collect();
                    join(".stage", &parts)
                } else {
                    join(
                        ".stage",
                        &[
                            t.layer.to_string(),
                            t.file.to_string(),
                            t.x.to_string(),
                            t.y.to_string(),
                        ],
                    )
                }
            }
            NodeKind::Char(c) => match c {
                CharCmd::Named { source, .. } => source.clone(),
                CharCmd::Load { id, file, position } => {
                    let mut parts = vec!["load".into(), id.to_string(), file.clone()];
                    if let Some([x, y]) = position {
                        parts.push(x.to_string());
                        parts.push(y.to_string());
                    }
                    join(".char", &parts)
                }
                CharCmd::Pos { id, x, y } => join(".char", &["pos".into(), id.to_string(), x.to_string(), y.to_string()]),
                CharCmd::Keep { id } => join(".char", &["keep".into(), id.to_string()]),
                CharCmd::Order { id, z } => join(".char", &["order".into(), id.to_string(), z.to_string()]),
                CharCmd::Clear { from: -1, to: -1 } => join(".char", &["clear".into()]),
                CharCmd::Clear { from, to } if from == to => join(".char", &["clear".into(), from.to_string()]),
                CharCmd::Clear { from, to } => join(".char", &["clear".into(), from.to_string(), to.to_string()]),
                CharCmd::Order2 { id, z } => join(".char", &["order2".into(), id.to_string(), z.to_string()]),
                CharCmd::Available { id } => join(".char", &["available".into(), id.to_string()]),
                CharCmd::BlendRate { target, rate } => join(".char", &["blendrate".into(), target.clone(), rate.to_string()]),
                CharCmd::Visible { target, visible } => join(".char", &["visible".into(), target.clone(), if *visible { "on".into() } else { "off".into() }]),
                CharCmd::MoveOfs { id, dx, dy, duration, target_alpha } => {
                    let mut parts = vec![
                        "moveofs".into(),
                        id.to_string(),
                        dx.to_string(),
                        dy.to_string(),
                        "0".into(),
                        "0".into(),
                        duration.to_string(),
                        "on".into(),
                    ];
                    if let Some(a) = target_alpha {
                        parts.push(a.to_string());
                    }
                    join(".char", &parts)
                }
                CharCmd::Movie { target, file } => join(".char", &["movie".into(), target.clone(), file.clone()]),
                CharCmd::Seq { id, play, count, fps, reserved } => join(
                    ".char",
                    &["seq".into(), id.to_string(), if *play { "t" } else { "f" }.into(), count.to_string(), fps.to_string(), reserved.to_string()],
                ),
                CharCmd::Other { subcmd, args } => {
                    let mut parts = vec![subcmd.clone()];
                    parts.extend(args.iter().map(|a| a.to_string()));
                    join(".char", &parts)
                }
            },
            NodeKind::Select(s) => {
                let parts: Vec<String> = s
                    .choices
                    .iter()
                    .map(|c| format!("{}:{}", c.text, c.target))
                    .collect();
                join(".select", &parts)
            }
            NodeKind::Transition(t) => {
                join(
                    ".transition",
                    &[t.kind.to_string(), t.mask.to_string(), t.frames.to_string()],
                )
            }
            NodeKind::Wait(w) => join(".wait", &[w.frames.to_string()]),
            NodeKind::PlayBgm(p) => {
                let mut parts = vec![p.file.to_string()];
                parts.extend(p.rest.iter().map(|a| a.to_string()));
                join(&format!(".{}", p.command_tag()), &parts)
            }
            NodeKind::PlaySe(p) => {
                let mut parts = vec![p.file.to_string()];
                parts.extend(p.rest.iter().map(|a| a.to_string()));
                join(&format!(".{}", p.command_tag()), &parts)
            }
            NodeKind::Panel(p) => {
                let parts: Vec<String> = p.args.iter().map(|a| a.to_string()).collect();
                join(".panel", &parts)
            }
            NodeKind::Pragma(p) => join(".pragma", std::slice::from_ref(&p.name)),
            NodeKind::Goto(g) => join(".goto", std::slice::from_ref(&g.target)),
            NodeKind::EndScroll(e) => {
                let mut parts = vec![e.flag.to_string()];
                parts.extend(e.rest.iter().map(|a| a.to_string()));
                join(".endScroll", &parts)
            }
            NodeKind::Vscroll(s) => {
                let mut parts = vec![s.a.to_string()];
                parts.extend(s.b.iter().map(|a| a.to_string()));
                join(".vscroll", &parts)
            }
            NodeKind::Hscroll(s) => {
                let mut parts = vec![s.a.to_string()];
                parts.extend(s.b.iter().map(|a| a.to_string()));
                join(".hscroll", &parts)
            }
            NodeKind::Scroll(s) => {
                let mut parts = vec![s.x.to_string()];
                parts.extend(s.y.iter().map(|a| a.to_string()));
                parts.extend(s.n.iter().map(|a| a.to_string()));
                parts.extend(s.flag.iter().map(|a| a.to_string()));
                join(".scroll", &parts)
            }
            NodeKind::ScrollXf(s) => {
                join(
                    ".scrollXF",
                    &[
                        s.bg_x0.to_string(),
                        s.bg_y0.to_string(),
                        s.bg_x1.to_string(),
                        s.bg_y1.to_string(),
                        s.fg_x0.to_string(),
                        s.fg_y0.to_string(),
                        s.fg_x1.to_string(),
                        s.fg_y1.to_string(),
                        s.duration.to_string(),
                        s.mode.to_string(),
                    ],
                )
            }
            NodeKind::PlayVoice(p) => {
                let mut parts = vec![p.name.to_string()];
                parts.extend(p.rest.iter().map(|a| a.to_string()));
                join(".playVoice", &parts)
            }
            NodeKind::ShakeScreen(s) => {
                join(
                    ".shakeScreen",
                    &[s.mode.to_string(), s.a.to_string(), s.b.to_string()],
                )
            }
            NodeKind::Effect(e) => {
                let mut parts = vec![e.name.to_string()];
                parts.extend(e.name2.iter().map(|a| a.to_string()));
                parts.extend(e.ints.iter().map(|a| a.to_string()));
                join(".effect", &parts)
            }
            NodeKind::Effect2(e) => {
                let mut parts = vec![e.name.to_string()];
                parts.extend(e.name2.iter().map(|a| a.to_string()));
                parts.extend(e.ints.iter().map(|a| a.to_string()));
                join(".effect2", &parts)
            }
            NodeKind::Movie(m) if m.audio.is_some() => {
                let audio = m.audio.as_ref().expect("checked above");
                let mut parts = vec![m.file.to_string()];
                for a in [&m.w, &m.h].into_iter().flatten() {
                    parts.push(a.to_string());
                }
                parts.extend([audio.file.to_string(), audio.rate.to_string(), audio.channels.to_string()]);
                for a in [&m.skip, &m.x, &m.y].into_iter().flatten() {
                    parts.push(a.to_string());
                }
                join(".movie2", &parts)
            }
            NodeKind::Movie(m) => {
                let mut parts = vec![m.id.to_string(), m.file.to_string()];
                for a in [&m.w, &m.h, &m.skip, &m.x, &m.y].into_iter().flatten() {
                    parts.push(a.to_string());
                }
                join(".movie", &parts)
            }
            NodeKind::Screen(f) | NodeKind::Overlay(f) => {
                let star = |v: &String| if v.is_empty() { "*".to_string() } else { v.clone() };
                let mut parts = Vec::new();
                if let Some(fg) = &f.fg {
                    parts.push(star(fg));
                }
                parts.push(star(&f.bg));
                parts.push(star(&f.st));
                join(&format!(".{}", self.tag()), &parts)
            }
            NodeKind::HsvFilter(h) => {
                let parts: Vec<String> = h.values.iter().map(|v| v.to_string()).collect();
                join(".HSVfilter", &parts)
            }
            NodeKind::Frame(f) => {
                join(".frame", &[if f.file.is_empty() { "*".into() } else { f.file.clone() }])
            }
            NodeKind::Cutin(c) => match c {
                Cutin::Load(n) => join(".cutin", &["load".into(), n.clone()]),
                Cutin::Present(n) => join(".cutin", &["present".into(), n.clone()]),
                Cutin::Release(n) => join(".cutin", &["release".into(), n.clone()]),
                Cutin::ReleaseAll => ".cutin releaseall".into(),
            },
            NodeKind::RotateFg(r) => {
                let mut parts = vec![r.sub.clone()];
                parts.extend(r.args.iter().map(|a| a.to_string()));
                join(".rotateFG", &parts)
            }
            NodeKind::Raw(r) => r.text.clone(),
        }
    }
}
fn parse_line(line: &str) -> NodeKind {
    if line.trim_matches([' ', '\t', '\r']).is_empty() {
        return NodeKind::NoOp(NoOp { kind: NoOpKind::Blank });
    }
    if let Some(rest) = line.strip_prefix(';') {
        return NodeKind::NoOp(NoOp {
            kind: NoOpKind::Comment(rest.to_string()),
        });
    }
    if let Some(args) = line.strip_prefix("@stage ") {
        if let Some(stage) = parse_command("stage", args) {
            return stage;
        }
    }
    if let Some(command) = parse_named_layer(line) {
        return NodeKind::Char(CharCmd::Named { command, source: line.to_owned() });
    }
    if let Some(rest) = line.strip_prefix('.') {
        // 部分作品（如 ef - the latter tale）的指令行用 Tab 分隔参数，与空格同义。
        let normalized;
        let rest = if rest.contains('\t') {
            normalized = rest.replace('\t', " ");
            normalized.as_str()
        } else {
            rest
        };
        let (tag, args_str) = match rest.find(' ') {
            Some(i) => (&rest[..i], &rest[i + 1..]),
            None => (rest, ""),
        };
        match parse_command(tag, args_str) {
            Some(kind) => kind,
            // 两个已核实的错词未登记，查表失败。保留其它未知命令供严格模式和覆盖报告诊断。
            None if matches!(tag, ".message" | "pwanel") => NodeKind::NoOp(NoOp {
                kind: NoOpKind::Unregistered(line.to_string()),
            }),
            // 不带参数的 `.playSE`：原程序的参数解析见到 0 个参数直接返回失败（`sppl1_en.exe`
            // 0x4530c5），加载循环不检查返回值，这一行等于不存在。
            None if tag.starts_with("playSE") && args_str.trim().is_empty() => NodeKind::NoOp(NoOp {
                kind: NoOpKind::Unregistered(line.to_string()),
            }),
            None => {
                NodeKind::Raw(Raw {
                    tag: tag.to_string(),
                    text: line.to_string(),
                })
            }
        }
    } else if !line.starts_with(":.") && line.trim_start().starts_with(|c: char| c.is_ascii()) {
        NodeKind::Raw(Raw {
            tag: line.split_whitespace().next().unwrap_or("").to_string(),
            text: line.to_string(),
        })
    } else {
        // 不以 `.` 开头的正文、`:.wait` 之类：原程序查不到首词，整行丢弃。
        NodeKind::NoOp(NoOp { kind: NoOpKind::Unregistered(line.to_string()) })
    }
}
fn parse_named_layer(line: &str) -> Option<NamedLayerCommand> {
    let (tag, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let parse_i32 = |s: &str| scan_int_prefix(s).and_then(|v| i32::try_from(v).ok());
    let position = |x: &str, y: &str| Some([parse_i32(x)?, parse_i32(y)?]);
    // Named layers are declared before composition and take effect at a stage
    // or update boundary. A star unloads the image while retaining its slot.
    // Musica scans numeric tokens with leading-integer semantics (e.g. `100e` -> 100).
    let args: Vec<_> = args.split_ascii_whitespace().collect();
    match (tag, args.as_slice()) {
        ("@define", [name, z, x, y]) => Some(NamedLayerCommand::Define {
            name: (*name).to_owned(),
            z: scan_int_prefix(z)?,
            position: position(x, y)?,
            keep_x: false,
        }),
        ("@define", [name, z, y]) => Some(NamedLayerCommand::Define {
            name: (*name).to_owned(),
            z: scan_int_prefix(z)?,
            position: [0, parse_i32(y)?],
            keep_x: true,
        }),
        ("@load", [name, file, x, y]) => Some(NamedLayerCommand::Load {
            name: (*name).to_owned(), file: (*file).to_owned(), position: Some(position(x, y)?),
        }),
        ("@load" | ".load", [name, file]) => Some(NamedLayerCommand::Load {
            name: (*name).to_owned(), file: (*file).to_owned(), position: None,
        }),
        ("@moveofs", [name, dx, dy, _m1, _m2, dur, rest @ ..]) => {
            let dx = parse_i32(dx).unwrap_or(0);
            let dy = parse_i32(dy).unwrap_or(0);
            let duration = scan_int_prefix(dur).unwrap_or(0).max(0) as u32;
            let target_alpha = rest
                .last()
                .and_then(|s| scan_int_prefix(s))
                .map(|v| v.clamp(0, 255) as u8);
            Some(NamedLayerCommand::MoveOfs {
                name: (*name).to_owned(),
                dx,
                dy,
                duration,
                target_alpha,
            })
        }
        ("@finish", [name]) => Some(NamedLayerCommand::Finish { name: (*name).to_owned() }),
        ("@finish_all", []) => Some(NamedLayerCommand::FinishAll),
        ("@update", []) => Some(NamedLayerCommand::Update),
        _ => None,
    }
}

fn parse_command(tag: &str, args_str: &str) -> Option<NodeKind> {
    if tag == "message" {
        return parse_message(args_str).map(NodeKind::Message);
    }
    let args: Vec<Arg> = if args_str.is_empty() {
        Vec::new()
    } else {
        args_str.trim_end_matches([' ', '\t']).split(' ').map(Arg::parse).collect()
    };
    let word = |a: &Arg| match a {
        Arg::Word(w) => w.clone(),
        other => other.to_string(),
    };
    match tag {
        "deleteVar" if args_str.split_whitespace().count() == 1 =>
            Some(NodeKind::DeleteVar(args_str.trim().to_owned())),
        "setGlobal" | "set" => {
            let value = if args.len() == 3 && args[1] == Arg::Word("=".into()) {
                AssignValue::Simple(args[2].clone())
            } else if args.len() == 5 && args[1] == Arg::Word("=".into())
                && BinOp::parse(&args[3].to_string()).is_some()
            {
                AssignValue::Binary {
                    lhs: args[2].clone(),
                    op: BinOp::parse(&args[3].to_string()).unwrap(),
                    rhs: args[4].clone(),
                }
            } else {
                return None;
            };
            let a = Assign {
                var: word(&args[0]),
                value,
            };
            Some(
                if tag == "setGlobal" {
                    NodeKind::SetGlobal(a)
                } else {
                    NodeKind::Set(a)
                },
            )
        }
        "if" => {
            if args.len() == 4 {
                Some(
                    NodeKind::If(If {
                        var: word(&args[0]),
                        op: CmpOp::parse(&args[1].to_string())?,
                        value: args[2].clone(),
                        target: word(&args[3]),
                    }),
                )
            } else {
                None
            }
        }
        "label" => {
            (args.len() == 1)
                .then(|| { NodeKind::Label(Label { name: word(&args[0]) }) })
        }
        "chain" => {
            (args.len() == 1)
                .then(|| { NodeKind::Chain(Chain { script: word(&args[0]) }) })
        }
        "end" => (args.is_empty()).then_some(NodeKind::End),
        "stage" | "@stage" => {
            let tokens: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            if let Ok(native) = crate::native_stage::parse(&tokens) {
                let (file, x, y) = match &native.background {
                    Some(bg) => (Arg::Word(bg.resource.clone()), Arg::Int(bg.x as i64), Arg::Int(bg.y as i64)),
                    None => (Arg::Star, Arg::Int(0), Arg::Int(0)),
                };
                Some(NodeKind::Stage(Stage {
                    layer: args[0].clone(),
                    file,
                    x,
                    y,
                    raw_args: args,
                    native: Some(native),
                }))
            } else if args.len() == 4 {
                Some(NodeKind::Stage(Stage {
                    layer: args[0].clone(),
                    file: args[1].clone(),
                    x: args[2].clone(),
                    y: args[3].clone(),
                    raw_args: args,
                    native: None,
                }))
            } else {
                None
            }
        }
        "char" => {
            if args.is_empty() {
                return None;
            }
            let subcmd = word(&args[0]);
            match subcmd.as_str() {
                "load" if args.len() == 3 => Some(NodeKind::Char(CharCmd::Load {
                    id: args[1].script_int(0),
                    file: word(&args[2]),
                    position: None,
                })),
                "load" if args.len() == 5 => Some(NodeKind::Char(CharCmd::Load {
                    id: args[1].script_int(0),
                    file: word(&args[2]),
                    position: Some([args[3].script_int(0) as i32, args[4].script_int(0) as i32]),
                })),
                "load" if args.len() == 4 => Some(NodeKind::Char(CharCmd::Load {
                    id: args[1].script_int(0),
                    file: word(&args[2]),
                    position: None,
                })),
                // 原程序按位置取前三个参数、数字取前导整数，多余的词丢弃
                // （Supipara Chapter 2 有 `.char pos -227 600 -50.char keep 919` 这样漏了换行的行）。
                "pos" if args.len() >= 4 => Some(NodeKind::Char(CharCmd::Pos {
                    id: args[1].script_int(0),
                    x: args[2].script_int(0),
                    y: args[3].script_int(0),
                })),
                "keep" if args.len() == 2 => Some(NodeKind::Char(CharCmd::Keep {
                    id: args[1].script_int(0),
                })),
                "order" if args.len() == 3 => Some(NodeKind::Char(CharCmd::Order {
                    id: args[1].script_int(0),
                    z: args[2].script_int(0),
                })),
                // 先行篇 0x440fcc：缺省两端都是 -1，只写一个时两端相同。
                "clear" if args.len() <= 3 => {
                    let from = args.get(1).map_or(-1, |a| a.script_int(0));
                    Some(NodeKind::Char(CharCmd::Clear {
                        from,
                        to: args.get(2).map_or(from, |a| a.script_int(0)),
                    }))
                }
                "order2" if args.len() == 3 => Some(NodeKind::Char(CharCmd::Order2 {
                    id: args[1].script_int(0),
                    z: args[2].script_int(0),
                })),
                "available" if args.len() == 2 => Some(NodeKind::Char(CharCmd::Available {
                    id: args[1].script_int(0),
                })),
                "blendrate" if args.len() == 3 => Some(NodeKind::Char(CharCmd::BlendRate {
                    target: word(&args[1]),
                    rate: args[2].script_int(255).clamp(0, 255) as u8,
                })),
                "visible" if args.len() == 3 => {
                    let v = word(&args[2]);
                    let visible = matches!(
                        v.to_ascii_lowercase().as_str(),
                        "on" | "true" | "t" | "1"
                    );
                    Some(NodeKind::Char(CharCmd::Visible {
                        target: word(&args[1]),
                        visible,
                    }))
                }
                "moveofs" if args.len() >= 7 => {
                    let id = args[1].script_int(0);
                    let dx = args[2].script_int(0) as i32;
                    let dy = args[3].script_int(0) as i32;
                    let duration = args[6].script_int(0).max(0) as u32;
                    let target_alpha = args
                        .get(8)
                        .and_then(|a| scan_int_prefix(&a.to_string()))
                        .map(|v| v.clamp(0, 255) as u8);
                    Some(NodeKind::Char(CharCmd::MoveOfs {
                        id,
                        dx,
                        dy,
                        duration,
                        target_alpha,
                    }))
                }
                "seq" if args.len() >= 3 => Some(NodeKind::Char(CharCmd::Seq {
                    id: args[1].script_int(0),
                    play: word(&args[2]).starts_with(['t', 'T']),
                    count: args.get(3).map_or(1, |a| a.script_int(1)).max(1),
                    fps: args.get(4).map_or(1, |a| a.script_int(1)).max(1),
                    reserved: args.get(5).map_or(0, |a| a.script_int(0)),
                })),
                "movie" if args.len() == 3 => Some(NodeKind::Char(CharCmd::Movie {
                    target: word(&args[1]),
                    file: word(&args[2]),
                })),
                _ => Some(NodeKind::Char(CharCmd::Other {
                    subcmd,
                    args: args[1..].to_vec(),
                })),
            }
        }
        "select" => {
            if args.is_empty() {
                return None;
            }
            let mut choices = Vec::with_capacity(args.len());
            for a in &args {
                let raw = a.to_string();
                let (text, target) = raw.rsplit_once(':')?;
                if text.is_empty() || target.is_empty() {
                    return None;
                }
                choices.push(SelectChoice {
                    text: text.to_string(),
                    target: target.to_string(),
                });
            }
            Some(NodeKind::Select(Select { choices }))
        }
        "transition" => {
            (args.len() == 3)
                .then(|| {
                    NodeKind::Transition(Transition {
                        kind: args[0].clone(),
                        mask: args[1].clone(),
                        frames: args[2].clone(),
                    })
                })
        }
        "wait" => {
            // 原程序只取第一个参数的前导整数，后面的词丢弃
            // （Supipara Chapter 01 有 `.wait 100.transition 0 * 10` 这样漏了换行的行）。
            match args.len() {
                1 => Some(NodeKind::Wait(Wait { frames: args[0].clone() })),
                n if n > 1 => Some(NodeKind::Wait(Wait { frames: Arg::Int(args[0].script_int(0)) })),
                _ => None,
            }
        }
        "playBGM" | "playBGM2" => {
            (!args.is_empty())
                .then(|| {
                    let mut it = args.into_iter();
                    let file = it.next().unwrap();
                    NodeKind::PlayBgm(PlayBgm {
                        secondary: tag == "playBGM2",
                        file,
                        rest: it.collect(),
                    })
                })
        }
        tag if tag.starts_with("playSE") => {
            let suffix = &tag[6..];
            let channel = if suffix.is_empty() { 0 } else { suffix.parse::<usize>().ok()?.checked_sub(1)? };
            if channel >= MAX_SE_CHANNELS { return None; }
            parse_playse(channel, args).map(NodeKind::PlaySe)
        }
        "panel" => Some(NodeKind::Panel(Panel { args })),
        "pragma" => {
            (args.len() == 1)
                .then(|| { NodeKind::Pragma(Pragma { name: word(&args[0]) }) })
        }
        "goto" => {
            (args.len() == 1)
                .then(|| { NodeKind::Goto(Goto { target: word(&args[0]) }) })
        }
        "endScroll" => {
            (!args.is_empty())
                .then(|| {
                    let mut it = args.into_iter();
                    let flag = it.next().unwrap();
                    NodeKind::EndScroll(EndScroll {
                        flag,
                        rest: it.collect(),
                    })
                })
        }
        "vscroll" | "hscroll" => {
            ((1..=2).contains(&args.len()))
                .then(|| {
                    let s = Scroll2 {
                        a: args[0].clone(),
                        b: args.get(1).cloned(),
                    };
                    if tag == "vscroll" {
                        NodeKind::Vscroll(s)
                    } else {
                        NodeKind::Hscroll(s)
                    }
                })
        }
        "scroll" => {
            // Observed four-operand scripts use an explicit false flag.
            // Leave active/unknown flags unsupported until their effect is established.
            ((1..=3).contains(&args.len())
                || (args.len() == 4 && args[3].as_flag() == Some(false)))
                .then(|| {
                    NodeKind::Scroll(Scroll3 {
                        x: args[0].clone(),
                        y: args.get(1).cloned(),
                        n: args.get(2).cloned(),
                        flag: args.get(3).cloned(),
                    })
                })
        }
        "scrollXF" => {
            (args.len() == 10).then(|| {
                NodeKind::ScrollXf(ScrollXf {
                    bg_x0: args[0].script_int(0),
                    bg_y0: args[1].script_int(0),
                    bg_x1: args[2].script_int(0),
                    bg_y1: args[3].script_int(0),
                    fg_x0: args[4].script_int(0),
                    fg_y0: args[5].script_int(0),
                    fg_x1: args[6].script_int(0),
                    fg_y1: args[7].script_int(0),
                    duration: args[8].script_int(0),
                    mode: args[9].script_int(0),
                })
            })
        }
        "playVoice" => {
            (!args.is_empty())
                .then(|| {
                    let mut it = args.into_iter();
                    let name = it.next().unwrap();
                    NodeKind::PlayVoice(PlayVoice {
                        name,
                        rest: it.collect(),
                    })
                })
        }
        "shakeScreen" => {
            (args.len() == 3)
                .then(|| {
                    NodeKind::ShakeScreen(ShakeScreen {
                        mode: args[0].clone(),
                        a: args[1].clone(),
                        b: args[2].clone(),
                    })
                })
        }
        "effect" | "effect2" => {
            ((1..=5).contains(&args.len()))
                .then(|| {
                    let name2 = args.get(1).cloned();
                    let ints = if args.len() > 2 {
                        args[2..].to_vec()
                    } else {
                        Vec::new()
                    };
                    let eff = Effect {
                        name: args[0].clone(),
                        name2,
                        ints,
                    };
                    if tag == "effect2" {
                        NodeKind::Effect2(eff)
                    } else {
                        NodeKind::Effect(eff)
                    }
                })
        }
        "movie" => {
            ((4..=7).contains(&args.len()))
                .then(|| {
                    NodeKind::Movie(Movie {
                        id: args[0].clone(),
                        file: args[1].clone(),
                        w: args.get(2).cloned(),
                        h: args.get(3).cloned(),
                        skip: args.get(4).cloned(),
                        x: args.get(5).cloned(),
                        y: args.get(6).cloned(),
                        audio: None,
                    })
                })
        }
        // 参数顺序来自脚本用法与原程序的解析：视频、宽、高、音轨、采样率、声道、可跳过、x、y。
        // 原程序少于 6 个参数时整条忽略；这里同样只接受 6..=9 个。
        "movie2" => {
            ((6..=9).contains(&args.len()))
                .then(|| {
                    NodeKind::Movie(Movie {
                        id: Arg::Star,
                        file: args[0].clone(),
                        w: Some(args[1].clone()),
                        h: Some(args[2].clone()),
                        skip: args.get(6).cloned(),
                        x: args.get(7).cloned(),
                        y: args.get(8).cloned(),
                        audio: Some(MovieAudio {
                            file: args[3].clone(),
                            rate: args[4].clone(),
                            channels: args[5].clone(),
                        }),
                    })
                })
        }
        // 两个参数是 `背景 立绘`，三个参数是 `前景 背景 立绘`（ef first 0x4e8f70 / 0x4eb9a0）。
        "screen" | "overlay" => {
            let name = |a: &Arg| match a {
                Arg::Star => String::new(),
                other => other.to_string(),
            };
            let filter = match args.as_slice() {
                [bg, st] => ScreenFilter { fg: None, bg: name(bg), st: name(st) },
                [fg, bg, st] => ScreenFilter { fg: Some(name(fg)), bg: name(bg), st: name(st) },
                _ => return None,
            };
            Some(if tag == "screen" { NodeKind::Screen(filter) } else { NodeKind::Overlay(filter) })
        }
        "HSVfilter" => {
            (args.len() == 6).then(|| {
                let mut values = [0i64; 6];
                for (v, a) in values.iter_mut().zip(&args) {
                    *v = a.script_int(0);
                }
                NodeKind::HsvFilter(HsvFilter { values })
            })
        }
        // 原程序只取第一个参数（ef first 0x4ee1f0）。
        "frame" => args.first().map(|a| {
            NodeKind::Frame(Frame {
                file: match a {
                    Arg::Star => String::new(),
                    other => other.to_string(),
                },
            })
        }),
        "cutin" => {
            let sub = args.first().map(word)?;
            let name = args.get(1).map(word);
            match (sub.as_str(), name) {
                ("load", Some(n)) => Some(NodeKind::Cutin(Cutin::Load(n))),
                ("present", Some(n)) => Some(NodeKind::Cutin(Cutin::Present(n))),
                ("release", Some(n)) => Some(NodeKind::Cutin(Cutin::Release(n))),
                ("releaseall", _) => Some(NodeKind::Cutin(Cutin::ReleaseAll)),
                _ => None,
            }
        }
        "rotateFG" => {
            let sub = args.first().map(word)?;
            Some(NodeKind::RotateFg(Rotate { sub, args: args[1..].to_vec() }))
        }
        _ => None,
    }
}
fn parse_message(args_str: &str) -> Option<Message> {
    let digits: usize = args_str.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let no: u32 = args_str[..digits].parse().ok()?;
    if args_str.as_bytes().get(digits) != Some(&b' ') {
        return None;
    }
    let rest = &args_str[digits + 1..];
    let mut fields = rest.splitn(3, ' ');
    let voice_tok = fields.next().unwrap_or("");
    let speaker_tok = fields.next().unwrap_or("");
    let body_str = fields.next().unwrap_or("");
    let voice = (!voice_tok.is_empty()).then(|| parse_voice(voice_tok));
    let speaker = parse_speaker(speaker_tok);
    Some(Message {
        no,
        voice,
        speaker,
        body: split_body(body_str),
    })
}
fn parse_speaker(tok: &str) -> Option<Speaker> {
    match tok.chars().next() {
        None => None,
        Some('@') => {
            Some(Speaker {
                sep: Some(SpeakerSep::At),
                text: tok[1..].to_string(),
            })
        }
        Some('#') => {
            Some(Speaker {
                sep: Some(SpeakerSep::Hash),
                text: tok[1..].to_string(),
            })
        }
        Some(_) => {
            Some(Speaker {
                sep: None,
                text: tok.to_string(),
            })
        }
    }
}
fn parse_voice(tok: &str) -> VoiceRef {
    if let Some(i) = tok.find('[') {
        if let Some(c) = tok[i + 1..].strip_suffix(']') {
            let coords: Option<Vec<i32>> = c
                .split(',')
                .map(|p| p.parse::<i32>().ok())
                .collect();
            if let Some(coords) = coords {
                return VoiceRef {
                    name: tok[..i].to_string(),
                    coords,
                };
            }
        }
    }
    VoiceRef {
        name: tok.to_string(),
        coords: Vec::new(),
    }
}
fn split_body(s: &str) -> Vec<BodyToken> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            if let Some(&(_, next)) = chars.peek() {
                if !text.is_empty() {
                    out.push(BodyToken::Text(std::mem::take(&mut text)));
                }
                let n = next.len_utf8();
                out.push(BodyToken::Ctrl(s[i..i + 1 + n].to_string()));
                chars.next();
                continue;
            }
        }
        text.push(c);
    }
    if !text.is_empty() {
        out.push(BodyToken::Text(text));
    }
    out
}
fn parse_playse(channel: usize, args: Vec<Arg>) -> Option<PlaySe> {
    if args.is_empty() {
        return None;
    }
    let mut it = args.into_iter();
    let file = it.next().unwrap();
    Some(PlaySe {
        se2: channel == 1,
        channel,
        file,
        volume: None,
        rest: it.collect(),
    })
}

#[cfg(test)]
mod optional_argument_tests {
    use super::*;
    #[test]
    fn trailing_command_space_keeps_stage_and_wait_semantics() {
        let ir = ScriptIr::parse(".stage * synthetic.png 7 0  \n.wait 50  ");
        let NodeKind::Stage(stage) = &ir.nodes[0].kind else { panic!("stage"); };
        assert_eq!(stage.x, Arg::Int(7)); assert_eq!(stage.y, Arg::Int(0));
        assert!(matches!(ir.nodes[1].kind, NodeKind::Wait(_)));
    }
    #[test]
    fn glued_lines_keep_leading_integer_and_drop_the_rest() {
        let ir = ScriptIr::parse(".wait 100.transition 0 * 10\n.char pos -227 600 -50.char keep 919\n.playSE \n.char seq -1 t 360 12 0");
        assert!(matches!(&ir.nodes[0].kind, NodeKind::Wait(Wait { frames: Arg::Int(100) })));
        assert!(matches!(&ir.nodes[1].kind, NodeKind::Char(CharCmd::Pos { id: -227, x: 600, y: -50 })));
        assert!(matches!(&ir.nodes[2].kind, NodeKind::NoOp(NoOp { kind: NoOpKind::Unregistered(_) })));
        assert!(matches!(&ir.nodes[3].kind, NodeKind::Char(CharCmd::Seq { id: -1, play: true, count: 360, fps: 12, reserved: 0 })));
    }
}

#[cfg(test)]
mod sound_channel_tests {
    use super::*;
    #[test]
    fn numbered_sound_commands_roundtrip_without_aliasing_legacy_channels() {
        for channel in 0..MAX_SE_CHANNELS {
            let tag = SE_COMMAND_TAGS[channel];
            let text = format!(".{tag} synthetic.ogg true");
            let ir = ScriptIr::parse(&text);
            let NodeKind::PlaySe(se) = &ir.nodes[0].kind else { panic!("{tag}"); };
            assert_eq!(se.channel_index(), channel);
            assert_eq!(ir.serialize().trim(), text);
        }
        assert!(matches!(ScriptIr::parse(".playSE0 synthetic.ogg").nodes[0].kind, NodeKind::Raw(_)));
        assert!(matches!(ScriptIr::parse(".playSE17 synthetic.ogg").nodes[0].kind, NodeKind::Raw(_)));
    }
}

#[cfg(test)]
mod generic_command_tests {
    use super::*;
    #[test]
    fn parses_multilayer_stage_char_select_scrollxf_and_effect2() {
        let src = "\
.stage fg_sc.png:* bg01.png 0 0 st_a.png 727,1685\n\
.char load -100 st_b.png\n\
.char pos -100 271 -817\n\
.char keep 200\n\
.select 路线一:label1 路线二:label2\n\
.scrollXF 0 720 1280 720 0 0 1280 0 1200 0\n\
.effect2 SnowH\n\
.effect2 fadeout\n";
        let ir = ScriptIr::parse(src);
        assert_eq!(ir.stats().raw, 0);
        let NodeKind::Stage(st) = &ir.nodes[0].kind else { panic!("stage") };
        assert_eq!(st.file, Arg::Word("bg01.png".into()));
        let native = st.native.as_ref().expect("native stage");
        assert_eq!(native.foreground.prefix.as_deref(), Some("fg_sc.png"));
        assert_eq!(native.stands.len(), 1);
        assert_eq!(native.stands[0].position, 727);
        assert_eq!(native.stands[0].resource_parameter, 1685);
        assert!(matches!(&ir.nodes[1].kind, NodeKind::Char(CharCmd::Load { id: -100, file, .. }) if file == "st_b.png"));
        assert!(matches!(&ir.nodes[2].kind, NodeKind::Char(CharCmd::Pos { id: -100, x: 271, y: -817 })));
        assert!(matches!(&ir.nodes[3].kind, NodeKind::Char(CharCmd::Keep { id: 200 })));
        let NodeKind::Select(sel) = &ir.nodes[4].kind else { panic!("select") };
        assert_eq!(sel.choices.len(), 2);
        assert_eq!(sel.choices[1].text, "路线二");
        assert_eq!(sel.choices[1].target, "label2");
        assert!(matches!(&ir.nodes[5].kind, NodeKind::ScrollXf(xf) if xf.bg_x1 == 1280 && xf.duration == 1200));
        assert!(matches!(&ir.nodes[6].kind, NodeKind::Effect2(e) if e.name == Arg::Word("SnowH".into())));
        assert!(matches!(&ir.nodes[7].kind, NodeKind::Effect2(e) if e.name == Arg::Word("fadeout".into())));
    }
    #[test]
    fn edition_prefix_is_kept_on_the_node_and_colon_lines_are_dropped() {
        let src = ".label a\r\n[e].transition 0 * 20\r\n[j].transition 0 * 10\r\n[j]:.wait 200\r\n.end";
        let ir = ScriptIr::parse(src);
        assert_eq!(ir.nodes.len(), 5);
        assert_eq!(ir.nodes[1].edition, Some('e'));
        assert!(matches!(&ir.nodes[1].kind, NodeKind::Transition(_)));
        assert_eq!(ir.nodes[2].edition, Some('j'));
        assert_eq!(ir.nodes[3].edition, Some('j'));
        assert!(matches!(&ir.nodes[3].kind, NodeKind::NoOp(NoOp { kind: NoOpKind::Unregistered(t) }) if t == ":.wait 200"));
        assert!(ir.serialize().contains("[e].transition 0 * 20"));
    }
    #[test]
    fn unregistered_first_words_become_ignored_lines() {
        let ir = ScriptIr::parse("..message 5390 v a text\n.pwanel 0\n合成正文。\n.screen a.png\n#include x.sc\n@unknown 1\n.newOpcode 1");
        for node in &ir.nodes[..3] {
            assert!(matches!(&node.kind, NodeKind::NoOp(NoOp { kind: NoOpKind::Unregistered(_) })), "{:?}", node.kind);
        }
        // 登记过的命令参数不对仍按未实现处理；`#`、`@` 开头的行保持原样。
        assert!(matches!(&ir.nodes[3].kind, NodeKind::Raw(r) if r.tag == "screen"));
        assert!(matches!(&ir.nodes[4].kind, NodeKind::Raw(_)));
        assert!(matches!(&ir.nodes[5].kind, NodeKind::Raw(_)));
        assert!(matches!(&ir.nodes[6].kind, NodeKind::Raw(r) if r.tag == "newOpcode"));
    }
    #[test]
    fn parses_screen_overlay_hsv_frame_cutin_and_rotate() {
        let ir = ScriptIr::parse(
            ".screen sc_a.png sc_b.png\n.overlay or_f.png * or_s.png\n.HSVfilter 0 0 0 0 5 -5\n\
.frame finder.png\n.frame *\n.cutin load x.png\n.cutin present *\n.cutin releaseall\n.rotateFG end",
        );
        assert!(matches!(&ir.nodes[0].kind, NodeKind::Screen(f) if f.fg.is_none() && f.bg == "sc_a.png" && f.st == "sc_b.png"));
        assert!(matches!(&ir.nodes[1].kind, NodeKind::Overlay(f) if f.fg.as_deref() == Some("or_f.png") && f.bg.is_empty()));
        assert!(matches!(&ir.nodes[2].kind, NodeKind::HsvFilter(h) if h.values == [0, 0, 0, 0, 5, -5]));
        assert!(matches!(&ir.nodes[3].kind, NodeKind::Frame(f) if f.file == "finder.png"));
        assert!(matches!(&ir.nodes[4].kind, NodeKind::Frame(f) if f.file.is_empty()));
        assert!(matches!(&ir.nodes[5].kind, NodeKind::Cutin(Cutin::Load(n)) if n == "x.png"));
        assert!(matches!(&ir.nodes[6].kind, NodeKind::Cutin(Cutin::Present(n)) if n == "*"));
        assert!(matches!(&ir.nodes[7].kind, NodeKind::Cutin(Cutin::ReleaseAll)));
        assert!(matches!(&ir.nodes[8].kind, NodeKind::RotateFg(r) if r.sub == "end"));
        for node in &ir.nodes {
            assert_eq!(ScriptIr::parse(&node.kind.to_line()).nodes[0].kind, node.kind);
        }
    }
    #[test]
    fn gb2312_pair_stats_separates_simplified_chinese_from_japanese() {
        let (gbk, _, _) = encoding_rs::GBK.encode("我强行把话说了出来，然后一切都变得不同了。");
        let (pairs, other) = gb2312_pair_stats(&gbk);
        assert!(pairs >= 15 && other == 0, "{pairs} {other}");
        let (sjis, _, _) = encoding_rs::SHIFT_JIS.encode("私はそれからしばらく、くだらない話をしながら続けた。");
        let (pairs, other) = gb2312_pair_stats(&sjis);
        assert!(other > pairs, "{pairs} {other}");
    }
    #[test]
    fn tab_separated_command_lines_parse_like_space_separated() {
        let src = ".stage\t* synthetic_bg.png\t0 0\n\
.message\t100\t\t\t合成旁白\n\
.message\t570\tsynthetic-0001\t合成角色\t合成台词 带空格\n\
.wait\t10\n";
        let ir = ScriptIr::parse(src);
        assert_eq!(ir.stats().raw, 0, "Tab 分隔的指令不应落入 Raw");
        let NodeKind::Stage(st) = &ir.nodes[0].kind else { panic!("stage") };
        assert_eq!(st.file, Arg::Word("synthetic_bg.png".into()));
        let NodeKind::Message(narration) = &ir.nodes[1].kind else { panic!("message") };
        assert!(narration.voice.is_none() && narration.speaker.is_none());
        let NodeKind::Message(line) = &ir.nodes[2].kind else { panic!("message") };
        assert_eq!(line.no, 570);
        assert_eq!(line.voice.as_ref().map(|v| v.name.as_str()), Some("synthetic-0001"));
        assert_eq!(line.speaker.as_ref().map(|s| s.text.as_str()), Some("合成角色"));
    }
    #[test]
    fn char_order_and_clear_roundtrip() {
        let text = ".char order -1 940000\n.char clear\n.char clear 3\n.char clear 2 5\n";
        let ir = ScriptIr::parse(text);
        assert_eq!(ir.nodes[0].kind, NodeKind::Char(CharCmd::Order { id: -1, z: 940000 }));
        assert_eq!(ir.nodes[1].kind, NodeKind::Char(CharCmd::Clear { from: -1, to: -1 }));
        assert_eq!(ir.nodes[2].kind, NodeKind::Char(CharCmd::Clear { from: 3, to: 3 }));
        assert_eq!(ir.nodes[3].kind, NodeKind::Char(CharCmd::Clear { from: 2, to: 5 }));
        assert_eq!(ir.serialize().replace("\r\n", "\n").trim_end(), text.trim_end());
    }
    #[test]
    fn parses_extended_named_layers_char_subcommands_and_bare_panel() {
        let src = "\
@define hero 100e 640 -600\n\
@define hero 200 -1409\n\
@moveofs flash 0 0 normal normal 50 t 0\n\
.char load -2000 WHITE.png 0 0\n\
.char blendrate -2000 0\n\
.char order2 -2000 1000000\n\
.char available 2000\n\
.char visible @signal off\n\
.char moveofs 2000 0 0 0 0 100 on 255\n\
.char movie @@train clip.avi\n\
.panel\n";
        let ir = ScriptIr::parse(src);
        assert_eq!(ir.stats().raw, 0, "all extended commands should parse without falling back to Raw");
        assert!(matches!(
            &ir.nodes[0].kind,
            NodeKind::Char(CharCmd::Named { command: NamedLayerCommand::Define { name, z: 100, position: [640, -600], keep_x: false }, .. }) if name == "hero"
        ));
        assert!(matches!(
            &ir.nodes[1].kind,
            NodeKind::Char(CharCmd::Named { command: NamedLayerCommand::Define { name, z: 200, position: [0, -1409], keep_x: true }, .. }) if name == "hero"
        ));
        assert!(matches!(
            &ir.nodes[2].kind,
            NodeKind::Char(CharCmd::Named { command: NamedLayerCommand::MoveOfs { name, duration: 50, target_alpha: Some(0), .. }, .. }) if name == "flash"
        ));
        assert!(matches!(&ir.nodes[3].kind, NodeKind::Char(CharCmd::Load { id: -2000, position: Some([0, 0]), .. })));
        assert!(matches!(&ir.nodes[4].kind, NodeKind::Char(CharCmd::BlendRate { target, rate: 0 }) if target == "-2000"));
        assert!(matches!(&ir.nodes[5].kind, NodeKind::Char(CharCmd::Order2 { id: -2000, z: 1000000 })));
        assert!(matches!(&ir.nodes[6].kind, NodeKind::Char(CharCmd::Available { id: 2000 })));
        assert!(matches!(&ir.nodes[7].kind, NodeKind::Char(CharCmd::Visible { target, visible: false }) if target == "@signal"));
        assert!(matches!(&ir.nodes[8].kind, NodeKind::Char(CharCmd::MoveOfs { id: 2000, duration: 100, target_alpha: Some(255), .. })));
        assert!(matches!(&ir.nodes[9].kind, NodeKind::Char(CharCmd::Movie { target, file }) if target == "@@train" && file == "clip.avi"));
        assert!(matches!(&ir.nodes[10].kind, NodeKind::Panel(p) if p.args.is_empty()));
    }
}

#[cfg(test)]
mod movie2_tests {
    use super::*;
    #[test]
    fn movie2_parses_separate_audio_track_and_roundtrips() {
        let src = ".movie2\tsynthetic.avi\t800\t600\tsynthetic.ogg\t44100\t2\tf\n\
.movie2 synthetic.avi 800 600 synthetic.ogg 44100 2 t 16 24\n\
.movie2 synthetic.avi 800 600 synthetic.ogg 44100 2\n";
        let ir = ScriptIr::parse(src);
        assert_eq!(ir.stats().raw, 0);
        let NodeKind::Movie(first) = &ir.nodes[0].kind else { panic!("movie2") };
        assert_eq!(ir.nodes[0].kind.tag(), "movie2");
        assert_eq!(first.file, Arg::Word("synthetic.avi".into()));
        assert_eq!(first.w, Some(Arg::Int(800)));
        assert_eq!(first.h, Some(Arg::Int(600)));
        assert_eq!(first.skip.as_ref().and_then(Arg::as_flag), Some(false));
        let audio = first.audio.as_ref().expect("audio track");
        assert_eq!(audio.file, Arg::Word("synthetic.ogg".into()));
        assert_eq!(audio.rate, Arg::Int(44100));
        assert_eq!(audio.channels, Arg::Int(2));
        let NodeKind::Movie(offset) = &ir.nodes[1].kind else { panic!("movie2 with offset") };
        assert_eq!((offset.x.clone(), offset.y.clone()), (Some(Arg::Int(16)), Some(Arg::Int(24))));
        let NodeKind::Movie(no_flag) = &ir.nodes[2].kind else { panic!("movie2 without skip flag") };
        assert!(no_flag.skip.is_none());
        let text = ir.serialize();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], ".movie2 synthetic.avi 800 600 synthetic.ogg 44100 2 f");
        assert_eq!(lines[1], ".movie2 synthetic.avi 800 600 synthetic.ogg 44100 2 t 16 24");
        assert_eq!(ScriptIr::parse(&text), ir);
    }
    #[test]
    fn movie2_with_too_few_arguments_stays_raw_and_movie_keeps_no_audio() {
        let ir = ScriptIr::parse(".movie2 synthetic.avi 800 600 synthetic.ogg 44100\n.movie 1 synthetic.avi 800 600 t\n");
        assert!(matches!(&ir.nodes[0].kind, NodeKind::Raw(r) if r.tag == "movie2"));
        let NodeKind::Movie(movie) = &ir.nodes[1].kind else { panic!("movie") };
        assert!(movie.audio.is_none());
        assert_eq!(ir.nodes[1].kind.tag(), "movie");
    }
}

/// 剥离行内立绘指令，返回纯正文和按原顺序排列的参数串。
pub fn split_inline(mut text: &str) -> (String, Vec<&str>) {
    let mut out = String::with_capacity(text.len());
    let mut args = Vec::new();
    while let Some(i) = text.find(['\\', '￥']) {
        let len = text[i..].chars().next().unwrap().len_utf8();
        if let Some(rest) = text[i+len..].strip_prefix("x{") {
            out.push_str(&text[..i]);
            // 不能把后面正文的注音结束符误当成行内动作的结尾。
            let Some((params, tail)) = rest.split_once('}').filter(|(p,_)| !p.contains('{')) else {
                args.push("");
                text = rest;
                continue;
            };
            args.push(params);
            text = tail;
        } else {
            out.push_str(&text[..i+len]);
            text = &text[i+len..];
        }
    }
    out.push_str(text);
    (out, args)
}

#[test]
fn broken_inline_does_not_consume_text_or_ruby() {
    for (text, body) in [(r"甲\x{pos,2正文", "甲pos,2正文"),
                         (r"甲\x{load,乙{おつ}丙", "甲load,乙{おつ}丙")] {
        let (clean, ops) = split_inline(text);
        assert_eq!(clean, body);
        assert_eq!(ops, [""]);
    }
}
