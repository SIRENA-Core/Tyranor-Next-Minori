use super::super::Vm;
use crate::host::{Host, StageFilters};
use eden_formats::script::NodeKind;
pub fn exec<H: Host>(vm: &mut Vm<H>) -> crate::Step {
    match &vm.ir.nodes[vm.pc as usize - 1].kind {
        NodeKind::Stage(s) => {
            vm.system.insert("stage_BGFilename".into(), s.file.to_string());
            vm.system.insert("stage_BGX".into(), s.x.to_string());
            vm.system.insert("stage_BGY".into(), s.y.to_string());
            vm.system.insert("stage_FGX".into(), "0".into());
            vm.system.insert("stage_FGY".into(), "0".into());
            vm.system.insert("stage_Layer".into(), s.layer.to_string());
            let tokens: Vec<String> = s.raw_args.iter().map(|a| a.to_string()).collect();
            if !tokens.is_empty() {
                vm.system.insert("stage_Tokens".into(), tokens.join(" "));
            }
            vm.host.stage(s)
        }
        NodeKind::Char(c) => vm.host.char_cmd(c),
        NodeKind::Transition(t) => {
            vm.system.insert("tr_Method".into(), t.kind.to_string());
            vm.system.insert("tr_Param".into(), t.frames.to_string());
            vm.host.transition(t)
        }
        NodeKind::Vscroll(s) => {
            vm.host.scroll_vh(true, arg_i(s.a.clone()), opt_i(s.b.clone(), 10))
        }
        NodeKind::Hscroll(s) => {
            vm.host.scroll_vh(false, arg_i(s.a.clone()), opt_i(s.b.clone(), 10))
        }
        NodeKind::Scroll(s) => {
            vm.host
                .scroll(
                    arg_i(s.x.clone()),
                    opt_i(s.y.clone(), 0),
                    opt_i(s.n.clone(), 10),
                )
        }
        NodeKind::ScrollXf(s) => vm.host.scroll_xf(s),
        NodeKind::EndScroll(e) => {
            let flag = e.flag.as_flag().unwrap_or(false);
            let active = vm.host.end_scroll(flag);
            return if flag || !active {
                crate::Step::Continue
            } else {
                vm.state = crate::RunState::WaitScroll;
                crate::Step::AwaitInput
            };
        }
        NodeKind::ShakeScreen(s) => {
            let mode = s.mode.to_string();
            vm.host.shake_screen(&mode, arg_i(s.a.clone()), arg_i(s.b.clone()));
            vm.state = crate::RunState::WaitShake;
            return crate::Step::WaitShake;
        }
        NodeKind::Effect(e) => {
            vm.host.effect(e);
            record_effect(&mut vm.system, "eff", e);
        }
        NodeKind::Effect2(e) => {
            vm.host.effect2(e);
            record_effect(&mut vm.system, "eff2", e);
        }
        NodeKind::Screen(f) | NodeKind::Overlay(f) => {
            let keys = if matches!(&vm.ir.nodes[vm.pc as usize - 1].kind, NodeKind::Screen(_)) {
                StageFilters::SCREEN_KEYS
            } else {
                StageFilters::OVERLAY_KEYS
            };
            if let Some(fg) = &f.fg {
                vm.system.insert(keys[0].into(), fg.clone());
            }
            vm.system.insert(keys[1].into(), f.bg.clone());
            vm.system.insert(keys[2].into(), f.st.clone());
            let filters = StageFilters::from_system(&vm.system);
            vm.host.stage_filters(&filters);
        }
        NodeKind::HsvFilter(h) => {
            // 原程序把 H 夹到 ±180、S/V 夹到 ±100 后保存（渲染器 +0x42c..0x440）。
            for (i, (key, value)) in StageFilters::HSV_KEYS.iter().zip(h.values).enumerate() {
                let limit = if i % 3 == 0 { 180 } else { 100 };
                vm.system.insert((*key).into(), value.clamp(-limit, limit).to_string());
            }
            let filters = StageFilters::from_system(&vm.system);
            vm.host.stage_filters(&filters);
        }
        NodeKind::Frame(f) => {
            vm.system.insert("frameFilename".into(), f.file.clone());
            vm.host.frame(&f.file);
        }
        NodeKind::Cutin(c) => vm.host.cutin(c),
        NodeKind::RotateFg(r) => vm.host.rotate_fg(r),
        _ => {}
    }
    crate::Step::Continue
}
fn arg_i(a: eden_formats::script::Arg) -> i64 {
    opt_i(Some(a), 0)
}
fn opt_i(a: Option<eden_formats::script::Arg>, def: i64) -> i64 {
    a.map(|x| x.to_string()).and_then(|t| t.parse::<i64>().ok()).unwrap_or(def)
}

// 两条特效通道各存启动参数，不保存瞬间的粒子坐标。
type Fields = std::collections::BTreeMap<String, String>;

fn clear_effect(fields: &mut Fields, channel: &str) {
    for suffix in ["Method","Filename","Count","Speed","Param","Width","Height"] {
        fields.remove(&format!("{channel}_{suffix}"));
    }
}

fn record_effect(fields: &mut Fields, channel: &str, e: &eden_formats::script::Effect) {
    let name = e.name.to_string();
    match name.as_str() {
        "fadeout" | "end" | "*" => return clear_effect(fields, channel),
        "Snow" | "SnowH" => {}
        "Rain" if channel == "eff" => {}
        _ if channel == "eff2" => return,
        // 卷轴已有独立状态，不能同时复活它替换的特效。
        "WScroll2" | "WScrollST" => return clear_effect(fields, channel),
        "CrossFade" | "CrossFade2" | "Snow2" | "Snow2H" | "Snow2HR" | "Firefly" | "Cutin" => {}
        _ => return,
    }
    clear_effect(fields, channel);
    if name == "Firefly" {
        // VM 旧档缺省为 -1，显式保存脚本省略时宿主使用的值。
        fields.insert("eff_Count".into(), "45".into());
        fields.insert("eff_Speed".into(), "6000".into());
    }
    fields.insert(format!("{channel}_Method"), name);
    if let Some(file) = &e.name2 {
        fields.insert(format!("{channel}_Filename"), file.to_string());
    }
    for (suffix, value) in ["Count","Speed","Param"].into_iter().zip(&e.ints) {
        fields.insert(format!("{channel}_{suffix}"), value.to_string());
    }
}

impl<H: Host> Vm<H> {
    /// 一次性插图可在没有下一条脚本命令时自行结束。
    pub fn sync_effect_cutin(&mut self, size: Option<(i32,i32)>) {
        if !self.system.get("eff_Method").is_some_and(|v| v == "Cutin") { return; }
        if let Some((w,h)) = size {
            if !self.system.contains_key("eff_Width") {
                self.set_system("eff_Width",w.to_string());
                self.set_system("eff_Height",h.to_string());
            }
        } else {
            clear_effect(&mut self.system,"eff");
        }
    }
}
