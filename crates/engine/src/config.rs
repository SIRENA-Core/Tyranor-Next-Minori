use crate::settings::Settings;
pub const WIDGETS: &[(f32, f32, f32, f32, u8)] = &[
    (133.0, 100.0, 357.0, 136.0, 1),
    (133.0, 176.0, 357.0, 212.0, 2),
    (133.0, 248.0, 357.0, 292.0, 3),
    (341.0, 440.0, 369.0, 468.0, 4),
    (341.0, 468.0, 369.0, 496.0, 5),
    (133.0, 532.0, 233.0, 566.0, 6),
    (133.0, 566.0, 233.0, 600.0, 7),
    (405.0, 64.0, 621.0, 108.0, 8),
    (405.0, 108.0, 621.0, 148.0, 9),
    (405.0, 192.0, 621.0, 236.0, 10),
    (405.0, 236.0, 621.0, 280.0, 11),
    (405.0, 280.0, 621.0, 320.0, 12),
    (405.0, 320.0, 621.0, 360.0, 13),
    (405.0, 408.0, 621.0, 459.0, 14),
    (405.0, 464.0, 621.0, 508.0, 15),
    (405.0, 556.0, 621.0, 600.0, 16),
    (669.0, 96.0, 889.0, 136.0, 17),
    (669.0, 172.0, 889.0, 212.0, 18),
    (669.0, 248.0, 889.0, 288.0, 19),
    (833.0, 70.0, 877.0, 92.0, 23),
    (833.0, 146.0, 877.0, 168.0, 24),
    (833.0, 218.0, 877.0, 240.0, 25),
    (777.0, 70.0, 833.0, 92.0, 20),
    (777.0, 146.0, 833.0, 168.0, 21),
    (777.0, 218.0, 833.0, 240.0, 22),
    (665.0, 368.0, 785.0, 408.0, 26),
    (785.0, 368.0, 877.0, 408.0, 27),
    (665.0, 408.0, 785.0, 444.0, 28),
    (785.0, 408.0, 877.0, 444.0, 29),
    (665.0, 444.0, 785.0, 480.0, 30),
    (785.0, 444.0, 877.0, 480.0, 31),
    (665.0, 484.0, 785.0, 540.0, 32),
    (785.0, 484.0, 877.0, 540.0, 33),
    (681.0, 543.0, 757.0, 595.0, 100),
    (776.0, 543.0, 904.0, 595.0, 101),
];
pub const SLIDERS: &[(u8, f32, f32, f32)] = &[
    (1, 133.0, 138.0, 112.0),
    (2, 133.0, 138.0, 187.0),
    (3, 133.0, 138.0, 262.0),
    (17, 669.0, 674.0, 108.0),
    (18, 669.0, 674.0, 183.0),
    (19, 669.0, 674.0, 258.0),
];
pub const MUTE_CHECKS: [(f32, f32); 3] = [(781.0, 62.0), (781.0, 138.0), (781.0, 210.0)];
pub const VOICE_CHECKS: [(f32, f32); 8] = [
    (671.0, 374.0),
    (792.0, 374.0),
    (671.0, 411.0),
    (792.0, 411.0),
    (671.0, 448.0),
    (792.0, 448.0),
    (671.0, 485.0),
    (792.0, 485.0),
];
pub const CHECKS: &[(u8, f32, f32)] = &[
    (6, 136.0, 534.0),
    (7, 136.0, 568.0),
    (10, 415.0, 197.0),
    (11, 415.0, 240.0),
    (12, 415.0, 284.0),
    (13, 415.0, 324.0),
    (14, 415.0, 413.0),
    (15, 415.0, 468.0),
    (16, 415.0, 561.0),
];
pub fn check_state(s: &Settings, cmd: u8) -> bool {
    match cmd {
        6 => s.play_mode != 0,
        7 => s.play_mode == 0,
        10 => s.skip_showing != 0,
        11 => s.screen_effect != 0,
        12 => s.shadow != 0,
        13 => s.animation != 0,
        14 => s.backlog_voice_playback != 0,
        15 => s.stop_voice_at_next != 0,
        16 => s.progress_in_background != 0,
        _ => false,
    }
}
pub const WIDGETS_HD: &[(f32, f32, f32, f32, u8)] = &[
    (40.0, 152.0, 260.0, 192.0, 1),
    (40.0, 228.0, 260.0, 268.0, 2),
    (40.0, 304.0, 260.0, 344.0, 3),
    (246.0, 490.0, 282.0, 520.0, 4),
    (246.0, 520.0, 282.0, 552.0, 5),
    (36.0, 588.0, 136.0, 624.0, 6),
    (148.0, 588.0, 260.0, 624.0, 7),
    (312.0, 118.0, 520.0, 160.0, 8),
    (312.0, 164.0, 520.0, 206.0, 9),
    (312.0, 246.0, 520.0, 288.0, 11),
    (312.0, 290.0, 520.0, 332.0, 12),
    (312.0, 334.0, 520.0, 376.0, 13),
    (312.0, 428.0, 520.0, 476.0, 14),
    (312.0, 484.0, 520.0, 532.0, 15),
    (312.0, 580.0, 520.0, 624.0, 16),
    (570.0, 152.0, 790.0, 192.0, 17),
    (570.0, 228.0, 790.0, 268.0, 18),
    (570.0, 304.0, 790.0, 344.0, 19),
    (680.0, 118.0, 738.0, 150.0, 20),
    (680.0, 195.0, 738.0, 227.0, 21),
    (680.0, 272.0, 738.0, 304.0, 22),
    (738.0, 118.0, 790.0, 150.0, 23),
    (738.0, 195.0, 790.0, 227.0, 24),
    (738.0, 272.0, 790.0, 304.0, 25),
    (570.0, 430.0, 686.0, 466.0, 26),
    (570.0, 468.0, 686.0, 504.0, 27),
    (570.0, 506.0, 686.0, 542.0, 28),
    (570.0, 544.0, 686.0, 580.0, 29),
    (690.0, 430.0, 790.0, 466.0, 30),
    (580.0, 594.0, 666.0, 652.0, 100),
    (684.0, 594.0, 798.0, 652.0, 101),
];
pub const SLIDERS_HD: &[(u8, f32, f32, f32)] = &[
    (1, 46.0, 46.0, 160.0),
    (2, 46.0, 46.0, 236.0),
    (3, 46.0, 46.0, 312.0),
    (17, 576.0, 576.0, 160.0),
    (18, 576.0, 576.0, 236.0),
    (19, 576.0, 576.0, 312.0),
];
pub const MUTE_CHECKS_HD: [(f32, f32); 3] = [(684.0, 120.0), (684.0, 197.0), (684.0, 274.0)];
pub const VOICE_CHECKS_HD: [(f32, f32); 5] = [
    (574.0, 434.0),
    (574.0, 472.0),
    (574.0, 510.0),
    (574.0, 548.0),
    (696.0, 434.0),
];
pub const CHECKS_HD: &[(u8, f32, f32)] = &[
    (6, 40.0, 592.0),
    (7, 152.0, 592.0),
    (11, 318.0, 250.0),
    (12, 318.0, 294.0),
    (13, 318.0, 338.0),
    (14, 318.0, 436.0),
    (15, 318.0, 490.0),
    (16, 318.0, 586.0),
];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigLayout {
    Standard,
    Hd,
    Subdir,
}
/// Layout for subdirectory-packaged `config/configBase.png` (1280x720 three-column UI).
pub const WIDGETS_SUBDIR: &[(f32, f32, f32, f32, u8)] = &[
    // Left column: MESSAGE SPEED sliders (track x=252..478)
    (246.0, 108.0, 484.0, 140.0, 1),
    (246.0, 145.0, 484.0, 177.0, 2),
    (246.0, 182.0, 484.0, 214.0, 3),
    // Left column: FONT up / down buttons
    (210.0, 244.0, 246.0, 278.0, 4),
    (210.0, 310.0, 246.0, 344.0, 5),
    // Left column: PLAY MODE (auto / skip)
    (256.0, 376.0, 366.0, 412.0, 6),
    (368.0, 376.0, 478.0, 412.0, 7),
    // Left column: BROWSING SIZE (1280:720 window=9 / FULL=8)
    (256.0, 502.0, 368.0, 540.0, 9),
    (372.0, 502.0, 478.0, 540.0, 8),
    // Left column: VISUAL EFFECT
    (256.0, 608.0, 478.0, 638.0, 11),
    (256.0, 640.0, 478.0, 670.0, 12),
    (256.0, 672.0, 478.0, 704.0, 13),
    // Center column: OK / CANCEL
    (555.0, 350.0, 714.0, 481.0, 100),
    (555.0, 495.0, 714.0, 552.0, 101),
    // Right column: VOLUME sliders (track x=1001..1227)
    (995.0, 108.0, 1233.0, 140.0, 17),
    (995.0, 145.0, 1233.0, 177.0, 18),
    (995.0, 182.0, 1233.0, 214.0, 19),
    // Right column: MUTE (BGM / VOICE / SE label area) & TEST buttons
    (806.0, 108.0, 906.0, 140.0, 20),
    (806.0, 145.0, 906.0, 177.0, 21),
    (806.0, 182.0, 906.0, 214.0, 22),
    (908.0, 108.0, 976.0, 140.0, 23),
    (908.0, 145.0, 976.0, 177.0, 24),
    (908.0, 182.0, 976.0, 214.0, 25),
    // Right column: VOICE character toggles (7 entries)
    (922.0, 270.0, 1078.0, 300.0, 26),
    (922.0, 302.0, 1078.0, 332.0, 27),
    (922.0, 334.0, 1078.0, 364.0, 28),
    (922.0, 366.0, 1078.0, 398.0, 29),
    (1080.0, 270.0, 1234.0, 300.0, 30),
    (1080.0, 302.0, 1234.0, 332.0, 31),
    (1080.0, 334.0, 1234.0, 364.0, 32),
    // Right column: BACK LOG & OTHER OPTIONS
    (922.0, 450.0, 1220.0, 486.0, 14),
    (922.0, 600.0, 1220.0, 646.0, 15),
    (922.0, 650.0, 1220.0, 696.0, 16),
];
pub const SLIDERS_SUBDIR: &[(u8, f32, f32, f32)] = &[
    (1, 252.0, 252.0, 111.0),
    (2, 252.0, 252.0, 148.0),
    (3, 252.0, 252.0, 185.0),
    (17, 1001.0, 1001.0, 111.0),
    (18, 1001.0, 1001.0, 148.0),
    (19, 1001.0, 1001.0, 185.0),
];
pub const MUTE_CHECKS_SUBDIR: [(f32, f32); 3] = [(796.0, 104.0), (796.0, 141.0), (796.0, 178.0)];
pub const VOICE_CHECKS_SUBDIR: [(f32, f32); 7] = [
    (938.0, 284.0),
    (938.0, 317.0),
    (938.0, 349.0),
    (938.0, 382.0),
    (1096.0, 284.0),
    (1096.0, 317.0),
    (1096.0, 350.0),
];
pub const CHECKS_SUBDIR: &[(u8, f32, f32)] = &[
    (6, 274.0, 393.0),
    (7, 384.0, 393.0),
    (11, 274.0, 622.0),
    (12, 274.0, 654.0),
    (13, 274.0, 688.0),
    (14, 938.0, 467.0),
    (15, 938.0, 618.0),
    (16, 938.0, 668.0),
];
pub fn hit(x: f32, y: f32) -> Option<u8> {
    hit_for(false, x, y)
}
pub fn hit_for(hd: bool, x: f32, y: f32) -> Option<u8> {
    hit_layout(if hd { ConfigLayout::Hd } else { ConfigLayout::Standard }, x, y)
}
pub fn hit_layout(layout: ConfigLayout, x: f32, y: f32) -> Option<u8> {
    let list = match layout {
        ConfigLayout::Standard => WIDGETS,
        ConfigLayout::Hd => WIDGETS_HD,
        ConfigLayout::Subdir => WIDGETS_SUBDIR,
    };
    list.iter()
        .find(|&&(x0, y0, x1, y1, _)| x >= x0 && x < x1 && y >= y0 && y < y1)
        .map(|&(_, _, _, _, cmd)| cmd)
}
pub fn slider_value(cmd: u8, x: f32) -> i64 {
    slider_value_for(false, cmd, x)
}
pub fn slider_value_for(hd: bool, cmd: u8, x: f32) -> i64 {
    slider_value_layout(if hd { ConfigLayout::Hd } else { ConfigLayout::Standard }, cmd, x)
}
pub fn slider_value_layout(layout: ConfigLayout, cmd: u8, x: f32) -> i64 {
    let (list, pad, span) = match layout {
        ConfigLayout::Standard => (SLIDERS, 11.0, 200.0),
        ConfigLayout::Hd => (SLIDERS_HD, 0.0, 200.0),
        ConfigLayout::Subdir => (SLIDERS_SUBDIR, 12.0, 201.0),
    };
    let x0 = list.iter().find(|s| s.0 == cmd).map(|s| s.1).unwrap_or(0.0);
    let v = (x - x0 - pad).clamp(0.0, span);
    slider_mirror(layout, cmd, (v * 100.0 / span).round() as i64)
}
/// Converts between a slider's stored value and its knob position (the mapping is its own inverse).
/// Message speeds are stored as wait times, while the subdirectory UI labels those tracks
/// slow → fast, so their knobs run the other way there.
pub fn slider_mirror(layout: ConfigLayout, cmd: u8, value: i64) -> i64 {
    if layout == ConfigLayout::Subdir && (1..=3).contains(&cmd) {
        100 - value
    } else {
        value
    }
}
pub struct ConfigState {
    fade_in: u32,
    fade_out: u32,
    closing: bool,
    pub dead: bool,
    pub drag: Option<u8>,
    pub hover: Option<u8>,
    pub pressed_button: Option<u8>,
    pub screen_mode: i64,
    pub font_name: String,
    pub original_font_name: String,
}
impl ConfigState {
    pub fn new(s: &Settings, active_font: &str) -> Self {
        ConfigState {
            fade_in: 0,
            fade_out: 0,
            closing: false,
            dead: false,
            drag: None,
            hover: None,
            pressed_button: None,
            screen_mode: s.screen_mode,
            font_name: active_font.to_string(),
            original_font_name: active_font.to_string(),
        }
    }
    pub fn is_active(&self) -> bool {
        !self.closing && self.fade_in >= 255
    }
    pub fn begin_close(&mut self) {
        self.closing = true;
        self.drag = None;
        self.pressed_button = None;
    }
    pub fn tick(&mut self) {
        if self.closing {
            self.fade_out = (self.fade_out + 4).min(255);
            if self.fade_out >= 255 {
                self.dead = true;
            }
        } else {
            self.fade_in = (self.fade_in + 4).min(255);
        }
    }
    pub fn alpha(&self) -> f32 {
        let a = self.fade_in.saturating_sub(self.fade_out).min(255);
        a as f32 / 255.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subdir_config_hits_core_widgets_and_maps_sliders() {
        assert_eq!(hit_layout(ConfigLayout::Subdir, 300.0, 120.0), Some(1));
        assert_eq!(hit_layout(ConfigLayout::Subdir, 1100.0, 120.0), Some(17));
        assert_eq!(hit_layout(ConfigLayout::Subdir, 630.0, 410.0), Some(100));
        assert_eq!(hit_layout(ConfigLayout::Subdir, 630.0, 520.0), Some(101));
        assert_eq!(hit_layout(ConfigLayout::Subdir, 274.0, 393.0), Some(6));
        assert_eq!(hit_layout(ConfigLayout::Subdir, 390.0, 520.0), Some(8));
        // 左端是「慢」（等待时间最长），右端是「快」。
        assert_eq!(slider_value_layout(ConfigLayout::Subdir, 1, 252.0), 100);
        assert_eq!(slider_value_layout(ConfigLayout::Subdir, 1, 478.0), 0);
        assert_eq!(slider_mirror(ConfigLayout::Subdir, 3, 25), 75);
        assert_eq!(slider_mirror(ConfigLayout::Subdir, 17, 25), 25);
        assert_eq!(slider_mirror(ConfigLayout::Standard, 1, 25), 25);
        assert_eq!(slider_value_layout(ConfigLayout::Subdir, 17, 1001.0), 0);
        assert_eq!(slider_value_layout(ConfigLayout::Subdir, 17, 1227.0), 100);
    }
}

