use super::super::Vm;
use crate::host::Host;
use eden_formats::script::NodeKind;
pub fn exec<H: Host>(vm: &mut Vm<H>) -> crate::Step {
    let NodeKind::Message(m) = &vm.ir.nodes[vm.pc as usize - 1].kind else {
        return crate::Step::Continue;
    };
    let is_read = vm.host.message_is_read(&vm.script_name, m.no);
    vm.host.message(m, is_read);
    vm.last_message_no = Some(m.no);
    let voice = m
        .voice
        .as_ref()
        .map(|v| {
            let mut s = v.name.clone();
            if !v.coords.is_empty() {
                s.push('[');
                s.push_str(
                    &v.coords.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(","),
                );
                s.push(']');
            }
            s
        })
        .unwrap_or_default();
    let speaker = m.speaker.as_ref().map(|s| s.token()).unwrap_or_default();
    let mut view = crate::MessageView::capture(&vm.system);
    vm.host.capture_view(&mut view);
    let body = eden_formats::script::split_inline(&m.body_text()).0;
    // 行内 load 文件路径里的反斜杠不是消息控制符。
    let mut auto = false;
    let mut wait_voice = false;
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if matches!(c, '\\' | '￥') {
            match chars.next() {
                Some('a') => auto = true,
                Some('w') => auto = false,
                Some('v') => wait_voice = true,
                _ => {}
            }
        }
    }
    vm.backlog
        .push(crate::BacklogEntry {
            script: vm.script_name.clone(),
            line: vm.pc,
            no: m.no,
            voice,
            speaker,
            body,
            view,
        });
    vm.state = if auto {
        crate::RunState::AwaitAutoMessage {
            wait_voice,
        }
    } else {
        crate::RunState::AwaitInput
    };
    crate::Step::AwaitInput
}
