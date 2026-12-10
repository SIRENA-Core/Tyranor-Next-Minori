//! 宿主快捷操作：把屏上控件需要的状态和动作收口到引擎已有的通用逻辑上。
//! 不依赖任何作品的脚本名、资源名或坐标。
use super::*;
use std::time::SystemTime;

/// 快速槽独立于 0-99 号普通槽，格式与普通存档一致、位于同一 userdata 目录。
const QUICK_SLOT: &str = "quicksave.sav";

/// 当前画面对快捷操作的适用情况。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QuickStatus {
    /// 处于剧情画面且脚本允许操作；标题、视频、存读档、设置、鉴赏等为 false。
    pub available: bool,
    pub backlog: bool,
    pub auto: bool,
    pub skip: bool,
    pub panel_hidden: bool,
    pub can_save: bool,
    pub can_backlog: bool,
    /// 正在等待玩家点选项。
    pub choosing: bool,
    /// 当前加载的是汉化数据。
    pub chinese: bool,
    pub quick_slot: Option<SystemTime>,
}

impl Engine {
    pub fn quick_status(&self) -> QuickStatus {
        let available = matches!(self.phase, Phase::Game)
            && self.scene.borrow().movie.is_none()
            && !self
                .vm
                .as_ref()
                .is_some_and(|vm| vm.pragma_enabled("disable_control"))
            && self.runtime_error().is_none();
        QuickStatus {
            available,
            backlog: self.backlog.is_some(),
            auto: self.adv_mode == 1,
            skip: self.adv_mode == 2,
            panel_hidden: self.message_panel_hidden,
            can_save: !self.vm_prohibit_save(),
            can_backlog: self.vm.as_ref().is_some_and(|vm| !vm.backlog().is_empty()),
            choosing: self
                .vm
                .as_ref()
                .is_some_and(|vm| matches!(vm.state(), RunState::AwaitSelect { .. })),
            chinese: self.native_vfs.as_ref().is_some_and(|vfs| vfs.is_chinese()),
            quick_slot: std::fs::metadata(Self::save_dir().join(QUICK_SLOT))
                .and_then(|meta| meta.modified())
                .ok(),
        }
    }
    /// 快进是否刚因碰到未读文本而停下；读取后清除。
    pub fn take_skip_stopped_unread(&mut self) -> bool {
        std::mem::take(&mut self.skip_stopped_unread)
    }
    pub fn quick_toggle_auto(&mut self) {
        self.context_menu_command(ContextMenuCommand::ToggleAuto);
    }
    pub fn quick_toggle_skip(&mut self) {
        self.context_menu_command(ContextMenuCommand::ToggleSkip);
    }
    pub fn quick_stop_advance(&mut self) {
        self.adv_mode = 0;
        self.auto_ticks = 0;
    }
    pub fn quick_toggle_panel(&mut self) {
        self.toggle_message_panel();
    }
    pub fn quick_toggle_backlog(&mut self) {
        if self.backlog.is_some() {
            self.exit_backlog();
        } else {
            self.enter_backlog();
        }
    }
    pub fn quick_open_save(&mut self) {
        self.context_menu_command(ContextMenuCommand::Save);
    }
    pub fn quick_open_load(&mut self) {
        self.context_menu_command(ContextMenuCommand::Load);
    }
    pub fn quick_open_config(&mut self) {
        self.context_menu_command(ContextMenuCommand::Config);
    }
    pub fn quick_return_to_title(&mut self) {
        self.quick_stop_advance();
        self.context_menu_command(ContextMenuCommand::ReturnToTitle);
    }
    pub fn quick_slot_save(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(
            matches!(self.phase, Phase::Game) && !self.vm_prohibit_save(),
            "当前画面不能存档"
        );
        self.quick_save(&Self::save_dir().join(QUICK_SLOT))
    }
    pub fn quick_slot_load(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(
            matches!(self.phase, Phase::Game) && !self.vm_prohibit_save(),
            "当前画面不能读档"
        );
        let path = Self::save_dir().join(QUICK_SLOT);
        anyhow::ensure!(path.is_file(), "没有快速存档");
        self.load(&path)
    }
}
