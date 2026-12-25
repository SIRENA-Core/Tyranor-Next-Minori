//! 消息时钟每 10 ms 前进一次。相同时刻按原文顺序提交。
use crate::scene::Scene;
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq)]
enum Action {
    Visible(bool),
    Move(i32, i32),
    Fade(u32, u8),
    Load(String, u32, u8),
}

#[derive(Debug, Clone, PartialEq)]
struct Op {
    at: u32,
    slot: i64,
    action: Action,
}

fn parse(params: &str) -> Option<Op> {
    let fields: Vec<_> = params.split(',').map(str::trim).collect();
    let [name, delay, id, args @ ..] = fields.as_slice() else {
        return None;
    };
    let action = match (*name, args) {
        ("vis", [flag]) => Action::Visible(match flag.as_bytes().first()? {
            b'1'..=b'9' | b't' | b'T' => true,
            b'0' | b'f' | b'F' => false,
            _ => return None,
        }),
        ("pos", [x, y]) => Action::Move(x.parse().ok()?, y.parse().ok()?),
        ("trans", [d, a]) => Action::Fade(d.parse().ok()?, a.parse().ok()?),
        ("load", [file, rest @ ..]) if !file.is_empty() && rest.len() <= 2 => Action::Load(
            file.to_string(),
            rest.first().unwrap_or(&"0").parse().ok()?,
            rest.get(1).unwrap_or(&"255").parse().ok()?,
        ),
        _ => return None,
    };
    Some(Op {
        at: delay.parse().ok()?,
        slot: id.parse().ok()?,
        action,
    })
}

#[derive(Default, Clone)]
pub(crate) struct Timeline {
    now: u32,
    pending: VecDeque<Op>,
    active: bool,
}
impl Timeline {
    /// 在副本上提交未到期动作，不能提前结束玩家看到的交叉淡化。
    pub fn settled(&self, scene: &Scene) -> Option<Scene> {
        if !self.active { return None; }
        let mut result = scene.clone();
        self.clone().advance(&mut result, true);
        Some(result)
    }
    pub fn start(&mut self, text: &str, scene: &mut Scene) -> String {
        self.advance(scene, true);
        self.now = 0;
        let (body, params) = eden_formats::script::split_inline(text);
        for s in params {
            if let Some(op) = parse(s) {
                self.pending.push_back(op)
            } else {
                log::warn!("忽略无效行内立绘指令: {s}")
            }
        }
        self.pending.make_contiguous().sort_by_key(|op| op.at);
        self.active = !self.pending.is_empty();
        self.dispatch(scene, false);
        body
    }
    pub fn advance(&mut self, scene: &mut Scene, force: bool) {
        if !self.active {
            return;
        }
        self.now = self.now.saturating_add(1);
        self.dispatch(scene, force);
        if force {
            scene.finish_inline_char_ops();
            self.active = false;
        }
    }
    fn dispatch(&mut self, scene: &mut Scene, force: bool) {
        while self
            .pending
            .front()
            .is_some_and(|op| force || op.at <= self.now)
        {
            let Op { slot, action, .. } = self.pending.pop_front().unwrap();
            if force {
                scene.finish_inline_char_ops();
            }
            let ok = match action {
                Action::Visible(on) => scene.char_set_visible(slot, on),
                Action::Move(x, y) => scene.char_move_to(slot, x, y),
                Action::Fade(d, a) => scene.char_fade_to(slot, if force { 0 } else { d }, a),
                Action::Load(file, d, a) => {
                    scene.char_replace(slot, &file, if force { 0 } else { d }, a)
                }
            };
            if !ok {
                log::warn!("行内操作找不到立绘槽 {slot}")
            }
        }
    }
}
#[test]
fn inline_controls_are_not_ruby_and_finish_in_order() {
    let mut t = Timeline::default();
    let mut s = Scene::default();
    let raw = r"甲\x{pos,3,4,-5,6}乙￥x{vis,2,1,true}\x{trans,3,7,4,5}\x{load,9,8,a.png}\x{load,1}";
    assert_eq!(crate::render::text::visible_chars(raw), 2);
    assert_eq!(t.start(raw, &mut s), "甲乙");
    assert_eq!(t.pending.len(), 4);
    assert_eq!(t.pending[0].action, Action::Visible(true));
    assert_eq!(t.pending[1].action, Action::Move(-5, 6));
    assert_eq!(t.pending[2].action, Action::Fade(4, 5));
    assert_eq!(t.pending[3].action, Action::Load("a.png".into(), 0, 255));
    assert_eq!(
        parse("load,0,-3,b,5,80").unwrap().action,
        Action::Load("b".into(), 5, 80)
    );
    t.advance(&mut s, false);
    assert_eq!(t.pending.len(), 4);
    t.advance(&mut s, false);
    assert_eq!(t.pending.len(), 3);
    t.advance(&mut s, true);
    assert!(t.pending.is_empty() && !t.active);
}
