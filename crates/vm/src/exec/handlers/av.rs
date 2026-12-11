use super::super::Vm;
use crate::host::Host;
use eden_formats::script::NodeKind;
pub fn exec<H: Host>(vm: &mut Vm<H>) -> crate::Step {
    match &vm.ir.nodes[vm.pc as usize - 1].kind {
        NodeKind::PlayBgm(p) => {
            let filename_key = format!("{}_Filename", p.state_prefix());
            let volume_key = format!("{}_Volume", p.state_prefix());
            if p.file == eden_formats::script::Arg::Star {
                vm.system.remove(&filename_key);
            } else {
                vm.system.insert(filename_key, p.file.to_string());
            }
            vm.system.insert(volume_key, p.volume().to_string());
            vm.host.play_bgm(p)
        }
        NodeKind::PlaySe(p) => {
            let key = format!("se{}_Filename", p.channel_index() + 1);
            if p.file == eden_formats::script::Arg::Star || !p.looping() {
                vm.system.remove(&key);
            } else if p.looping() {
                let mut name = p.file.to_string();
                if let Some(v) = p.volume {
                    name.push('[');
                    name.push_str(&v.to_string());
                    name.push(']');
                }
                vm.system.insert(key.into(), name);
            }
            vm.host.play_se(p)
        }
        NodeKind::PlayVoice(p) => {
            let name = p.name.to_string();
            vm.host.play_voice(&name, &p.rest)
        }
        NodeKind::Movie(m) => {
            // 原程序开播时把 movieInterrupted 清零，玩家跳过时置 1，脚本可据此分支。
            vm.locals.insert(super::super::MOVIE_INTERRUPTED.into(), "0".into());
            vm.host.movie(m);
            vm.state = crate::RunState::AwaitInput;
            return crate::Step::AwaitInput;
        }
        _ => {}
    }
    crate::Step::Continue
}

#[cfg(test)]
mod movie_tests {
    use crate::{RunState, TraceHost, Vm};
    use eden_formats::ScriptIr;
    #[test]
    fn movie_waits_and_reports_interruption_to_the_script() {
        let src = ".movie2 synthetic.avi 800 600 synthetic.ogg 44100 2 t\n.if movieInterrupted != 0 skipped\n.set result = 1\n.end\n.label skipped\n.set result = 2\n.end";
        let mut vm = Vm::new(TraceHost::new(), "synthetic.sc", ScriptIr::parse(src));
        vm.step();
        assert!(matches!(vm.state(), RunState::AwaitInput));
        assert_eq!(vm.locals().get("movieInterrupted").map(String::as_str), Some("0"));
        vm.mark_movie_interrupted();
        vm.advance_input();
        for _ in 0..4 { vm.step(); }
        assert_eq!(vm.locals().get("result").map(String::as_str), Some("2"));

        let mut vm = Vm::new(TraceHost::new(), "synthetic.sc", ScriptIr::parse(src));
        vm.step();
        vm.advance_input();
        for _ in 0..4 { vm.step(); }
        assert_eq!(vm.locals().get("result").map(String::as_str), Some("1"));
    }
}

#[cfg(test)]
mod sound_save_tests {
    use crate::{TraceHost, Vm};
    use eden_formats::ScriptIr;
    #[test]
    fn secondary_bgm_has_an_independent_save_and_stop_state() {
        let ir = ScriptIr::parse(".playBGM one.ogg * * 20\n.playBGM2 two.ogg * * 0\n.playBGM2 two.ogg 1000 * 80\n.playBGM2 * * 300\n.end");
        let mut vm = Vm::new(TraceHost::new(), "synthetic.sc", ir);
        for _ in 0..3 { vm.step(); }
        let state = vm.system_snapshot();
        assert_eq!(state["bgm_Filename"], "one.ogg");
        assert_eq!(state["bgm2_Filename"], "two.ogg");
        assert_eq!(state["bgm2_Volume"], "80");
        vm.step();
        assert_eq!(vm.system_snapshot()["bgm_Filename"], "one.ogg");
        assert!(!vm.system_snapshot().contains_key("bgm2_Filename"));
    }
    #[test]
    fn each_sound_channel_keeps_its_own_saved_loop_and_stop_state() {
        let ir = ScriptIr::parse(".playSE synthetic1.ogg true\n.playSE2 synthetic2.ogg true\n.playSE3 synthetic3.ogg true\n.playSE3 * false\n.end");
        let mut vm = Vm::new(TraceHost::new(), "synthetic.sc", ir);
        for _ in 0..3 { vm.step(); }
        let state = vm.system_snapshot();
        assert_eq!(state.get("se1_Filename").unwrap(), "synthetic1.ogg");
        assert_eq!(state.get("se2_Filename").unwrap(), "synthetic2.ogg");
        assert_eq!(state.get("se3_Filename").unwrap(), "synthetic3.ogg");
        vm.step();
        let state = vm.system_snapshot();
        assert!(!state.contains_key("se3_Filename"));
        assert!(state.contains_key("se1_Filename") && state.contains_key("se2_Filename"));
    }
}
