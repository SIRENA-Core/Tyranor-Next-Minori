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
        36 => s.mode_nnl == 0,
        37 => s.mode_nnl != 0,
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
/// 800x600 `configBase.png`：与 eden 同一设计，整体偏移约 (105, 16)；
/// OK / CANCEL 间距不同，角色语音开关最多五行。
pub const WIDGETS_CLASSIC: &[(f32, f32, f32, f32, u8)] = &[
    (28.0, 84.0, 252.0, 120.0, 1),
    (28.0, 160.0, 252.0, 196.0, 2),
    (28.0, 232.0, 252.0, 276.0, 3),
    (236.0, 424.0, 264.0, 452.0, 4),
    (236.0, 452.0, 264.0, 480.0, 5),
    (28.0, 516.0, 128.0, 550.0, 6),
    (28.0, 550.0, 128.0, 584.0, 7),
    // 初版/优化演出脚本（ef - the first tale 的设置页底图上有这两项；只在脚本带 `[e]`/`[j]` 时生效）。
    (136.0, 516.0, 252.0, 550.0, 36),
    (136.0, 550.0, 252.0, 584.0, 37),
    (300.0, 48.0, 516.0, 92.0, 8),
    (300.0, 92.0, 516.0, 132.0, 9),
    (300.0, 176.0, 516.0, 220.0, 10),
    (300.0, 220.0, 516.0, 264.0, 11),
    (300.0, 264.0, 516.0, 304.0, 12),
    (300.0, 304.0, 516.0, 344.0, 13),
    (300.0, 392.0, 516.0, 443.0, 14),
    (300.0, 448.0, 516.0, 492.0, 15),
    (300.0, 540.0, 516.0, 584.0, 16),
    (564.0, 80.0, 784.0, 120.0, 17),
    (564.0, 156.0, 784.0, 196.0, 18),
    (564.0, 232.0, 784.0, 272.0, 19),
    (728.0, 54.0, 772.0, 76.0, 23),
    (728.0, 130.0, 772.0, 152.0, 24),
    (728.0, 202.0, 772.0, 224.0, 25),
    (672.0, 54.0, 728.0, 76.0, 20),
    (672.0, 130.0, 728.0, 152.0, 21),
    (672.0, 202.0, 728.0, 224.0, 22),
    (560.0, 360.0, 676.0, 398.0, 26),
    (680.0, 360.0, 796.0, 398.0, 27),
    (560.0, 398.0, 676.0, 436.0, 28),
    (680.0, 398.0, 796.0, 436.0, 29),
    (560.0, 436.0, 676.0, 474.0, 30),
    (680.0, 436.0, 796.0, 474.0, 31),
    (560.0, 474.0, 676.0, 512.0, 32),
    (680.0, 474.0, 796.0, 512.0, 33),
    (560.0, 512.0, 676.0, 550.0, 34),
    (680.0, 512.0, 796.0, 550.0, 35),
    (586.0, 548.0, 648.0, 592.0, 100),
    (662.0, 548.0, 758.0, 592.0, 101),
];
pub const SLIDERS_CLASSIC: &[(u8, f32, f32, f32)] = &[
    (1, 28.0, 33.0, 96.0),
    (2, 28.0, 33.0, 171.0),
    (3, 28.0, 33.0, 246.0),
    (17, 564.0, 569.0, 92.0),
    (18, 564.0, 569.0, 167.0),
    (19, 564.0, 569.0, 242.0),
];
pub const MUTE_CHECKS_CLASSIC: [(f32, f32); 3] = [(676.0, 46.0), (676.0, 122.0), (676.0, 194.0)];
pub const VOICE_CHECKS_CLASSIC: [(f32, f32); 10] = [
    (566.0, 360.0),
    (687.0, 360.0),
    (566.0, 398.0),
    (687.0, 398.0),
    (566.0, 436.0),
    (687.0, 436.0),
    (566.0, 474.0),
    (687.0, 474.0),
    (566.0, 513.0),
    (687.0, 513.0),
];
pub const CHECKS_CLASSIC: &[(u8, f32, f32)] = &[
    (6, 31.0, 518.0),
    (7, 31.0, 552.0),
    (36, 144.0, 518.0),
    (37, 144.0, 552.0),
    (10, 310.0, 181.0),
    (11, 310.0, 224.0),
    (12, 310.0, 268.0),
    (13, 310.0, 308.0),
    (14, 310.0, 397.0),
    (15, 310.0, 452.0),
    (16, 310.0, 545.0),
];

/// 整页底图式设置页（标准、HD、800x600）的绘制坐标。
pub struct ArtGeometry {
    pub sliders: &'static [(u8, f32, f32, f32)],
    pub mute_checks: &'static [(f32, f32)],
    pub voice_checks: &'static [(f32, f32)],
    pub checks: &'static [(u8, f32, f32)],
    /// OK、CANCEL 的悬停圈左上角。
    pub hover: [(f32, f32); 2],
    /// 屏幕模式勾选：窗口、全屏。
    pub screen: [(f32, f32); 2],
    pub face_box: [f32; 4],
    pub sample_box: [f32; 4],
}

pub fn art_geometry(layout: ConfigLayout) -> ArtGeometry {
    match layout {
        ConfigLayout::Hd => ArtGeometry {
            sliders: SLIDERS_HD,
            mute_checks: &MUTE_CHECKS_HD,
            voice_checks: &VOICE_CHECKS_HD,
            checks: CHECKS_HD,
            hover: [(584.0, 594.0), (700.0, 594.0)],
            screen: [(318.0, 168.0), (318.0, 122.0)],
            face_box: [42.0, 422.0, 270.0, 466.0],
            sample_box: [48.0, 470.0, 240.0, 542.0],
        },
        ConfigLayout::Classic => ArtGeometry {
            sliders: SLIDERS_CLASSIC,
            mute_checks: &MUTE_CHECKS_CLASSIC,
            voice_checks: &VOICE_CHECKS_CLASSIC,
            checks: CHECKS_CLASSIC,
            hover: [(579.0, 541.0), (673.0, 541.0)],
            screen: [(310.0, 96.0), (310.0, 52.0)],
            face_box: [24.0, 358.0, 256.0, 406.0],
            sample_box: [40.0, 402.0, 218.0, 484.0],
        },
        ConfigLayout::Standard | ConfigLayout::Subdir => ArtGeometry {
            sliders: SLIDERS,
            mute_checks: &MUTE_CHECKS,
            voice_checks: &VOICE_CHECKS,
            checks: CHECKS,
            hover: [(679.0, 541.0), (803.0, 541.0)],
            screen: [(415.0, 112.0), (415.0, 68.0)],
            face_box: [129.0, 374.0, 361.0, 422.0],
            sample_box: [145.0, 418.0, 323.0, 500.0],
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigLayout {
    Standard,
    Hd,
    Subdir,
    Classic,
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
/// H 场景音效（volumeHSE/muteHSE）：设置页第 4 行的滑块、MUTE、TEST。
pub const HSE_VOLUME: u8 = 40;
pub const HSE_MUTE: u8 = 41;
pub const HSE_TEST: u8 = 42;
/// 最多支持的角色配音开关数量（0..10 沿用 26..=35，10..40 使用 50..=79，避开 36/37/40..42/100/101）。
pub const MAX_VOICE_TOGGLES: usize = 40;

pub fn voice_cmd(index: usize) -> Option<u8> {
    if index < 10 {
        Some(26 + index as u8)
    } else if index < MAX_VOICE_TOGGLES {
        Some(50 + (index - 10) as u8)
    } else {
        None
    }
}

pub fn voice_cmd_index(cmd: u8) -> Option<usize> {
    match cmd {
        26..=35 => Some((cmd - 26) as usize),
        50..=79 => Some(10 + (cmd - 50) as usize),
        _ => None,
    }
}

/// 扁平设置页（HD / Standard / Classic）从 `configBase.png` 推导出的角色语音勾选框位置与点击区。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FlatVoiceRows {
    /// 每个角色配音开关对应的 `checkmark.png` 左上角坐标（按当前版式角色顺序排列）。
    pub checks: Vec<(f32, f32)>,
    /// 每个角色配音开关对应的点击命中矩形 `[x0, y0, x1, y1]`（覆盖方框及右侧文字）。
    pub hits: Vec<[f32; 4]>,
}
impl FlatVoiceRows {
    pub fn hit(&self, x: f32, y: f32) -> Option<u8> {
        for (i, r) in self.hits.iter().enumerate() {
            if x >= r[0] && x < r[2] && y >= r[1] && y < r[3] {
                return voice_cmd(i);
            }
        }
        None
    }
    pub fn table_cmd_replaced(&self, cmd: u8) -> bool {
        !self.hits.is_empty() && voice_cmd_index(cmd).is_some()
    }
}
/// 子目录设置页里与上面坐标表版式不同的部分，从底图推导（见 `Engine::subdir_config_rows`）。
/// 例如 genesis 的音量有四行且每行带 MUTE、角色语音有八项，前奏诗是三行无 MUTE、七项。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubdirRows {
    /// 右栏音量滑轨，从上到下：BGM、语音、音效、H 场景音效（作品有这项设置时）。
    pub volume: Vec<[f32; 4]>,
    /// 每行音量左侧的 MUTE 按钮（底图上画着）；没有时为 None。
    pub mutes: Vec<Option<[f32; 4]>>,
    /// 全部角色语音选项的圆点中心，按列排（左列从上到下，再右列）。
    pub voices: Vec<(f32, f32)>,
    /// 作品有 H 场景音效设置时，第 4 行接 volumeHSE/muteHSE。
    pub hse: bool,
}
impl SubdirRows {
    /// 推导出的控件命中；返回 None 时再查坐标表（`table_cmd_replaced` 为 true 的命令跳过）。
    pub fn hit(&self, x: f32, y: f32) -> Option<u8> {
        let inside = |r: [f32; 4]| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        let rows = self.rows();
        for (i, t) in self.volume.iter().enumerate().take(rows) {
            if inside([t[0] - 6.0, t[1] - 3.0, t[2] + 6.0, t[3] + 3.0]) {
                return Some(if i == 3 { HSE_VOLUME } else { 17 + i as u8 });
            }
        }
        for (i, m) in self.mutes.iter().enumerate().take(rows) {
            let Some(m) = m else { continue };
            if inside(*m) {
                return Some(if i == 3 { HSE_MUTE } else { 20 + i as u8 });
            }
            // TEST 在 MUTE 左边。
            if inside([m[0] - 48.0, m[1], m[0], m[3]]) {
                return Some(if i == 3 { HSE_TEST } else { 23 + i as u8 });
            }
        }
        for (i, &(cx, cy)) in self.voices.iter().enumerate().take(MAX_VOICE_TOGGLES) {
            if inside([cx - 16.0, cy - 15.0, cx + 140.0, cy + 15.0]) {
                return voice_cmd(i);
            }
        }
        None
    }
    /// 有设置对应的音量行数：BGM、语音、音效，加上可选的 H 场景音效。
    pub fn rows(&self) -> usize {
        if self.hse { 4 } else { 3 }
    }
    /// 坐标表里被推导结果取代的命令（音量、MUTE、TEST、角色语音）。
    pub fn table_cmd_replaced(&self, cmd: u8) -> bool {
        (!self.volume.is_empty() && (17..=25).contains(&cmd))
            || (!self.voices.is_empty() && voice_cmd_index(cmd).is_some())
    }
    /// 音量滑轨上旋钮的左端（旋钮宽 `knob_w`，值 0..100）。
    pub fn knob_x(&self, row: usize, value: i64, knob_w: f32) -> Option<f32> {
        let t = self.volume.get(row)?;
        Some(t[0] + (t[2] - t[0] - knob_w) * value.clamp(0, 100) as f32 / 100.0)
    }
    pub fn slider_value(&self, cmd: u8, x: f32, knob_w: f32) -> Option<i64> {
        let row = match cmd {
            17..=19 => (cmd - 17) as usize,
            HSE_VOLUME if self.hse => 3,
            _ => return None,
        };
        let t = self.volume.get(row)?;
        let span = (t[2] - t[0] - knob_w).max(1.0);
        Some((((x - t[0] - knob_w / 2.0) / span).clamp(0.0, 1.0) * 100.0).round() as i64)
    }
}
pub fn hit(x: f32, y: f32) -> Option<u8> {
    hit_for(false, x, y)
}
pub fn hit_for(hd: bool, x: f32, y: f32) -> Option<u8> {
    hit_layout(if hd { ConfigLayout::Hd } else { ConfigLayout::Standard }, x, y)
}
/// 演出脚本选项（36 初版、37 优化）。
pub fn is_edition_widget(cmd: u8) -> bool {
    matches!(cmd, 36 | 37)
}
pub fn hit_layout(layout: ConfigLayout, x: f32, y: f32) -> Option<u8> {
    let list = match layout {
        ConfigLayout::Standard => WIDGETS,
        ConfigLayout::Hd => WIDGETS_HD,
        ConfigLayout::Subdir => WIDGETS_SUBDIR,
        ConfigLayout::Classic => WIDGETS_CLASSIC,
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
        ConfigLayout::Classic => (SLIDERS_CLASSIC, 11.0, 200.0),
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
    fn voice_commands_cover_more_than_ten_roles_without_colliding_with_other_widgets() {
        // 其他控件的命令（演出脚本 36/37、H 场景音量 40..=42、OK/CANCEL 100/101）不得被角色语音占用。
        const RESERVED: [u8; 7] = [36, 37, 40, 41, 42, 100, 101];
        for i in 0..10 {
            let cmd = voice_cmd(i).unwrap();
            assert_eq!(cmd, 26 + i as u8, "0..10 沿用 26..=35");
            assert!(!RESERVED.contains(&cmd), "cmd {cmd} 与其它控件冲突");
            assert_eq!(voice_cmd_index(cmd), Some(i));
        }
        for i in 10..MAX_VOICE_TOGGLES {
            let cmd = voice_cmd(i).unwrap();
            assert!((50..=79).contains(&cmd), "第 {i} 项映射到 {cmd}");
            assert!(!RESERVED.contains(&cmd), "cmd {cmd} 与其它控件冲突");
            assert_eq!(voice_cmd_index(cmd), Some(i));
        }
        assert_eq!(voice_cmd(10), Some(50));
        assert_eq!(voice_cmd(MAX_VOICE_TOGGLES - 1), Some(79));
        assert_eq!(voice_cmd(MAX_VOICE_TOGGLES), None);
        assert_eq!(voice_cmd(MAX_VOICE_TOGGLES + 40), None);
        for cmd in [0u8, 1, 25, 36, 37, 40, 41, 42, 49, 80, 99, 100, 101, 255] {
            assert_eq!(voice_cmd_index(cmd), None, "cmd {cmd} 不是角色语音");
        }
    }

    #[test]
    fn flat_voice_rows_hit_each_of_twelve_rows_and_only_replace_voice_commands() {
        // 两列各 6 行：左列 x=570..590，右列 x=680..700，行距 36。
        let pos = |i: usize| -> (f32, f32) {
            if i < 6 {
                (570.0, 430.0 + 36.0 * i as f32)
            } else {
                (680.0, 430.0 + 36.0 * (i - 6) as f32)
            }
        };
        let mut rows = FlatVoiceRows::default();
        for i in 0..12 {
            let (bx, by) = pos(i);
            rows.hits.push([bx - 4.0, by - 6.0, bx + 20.0, by + 21.0]);
            rows.checks.push((bx - 1.0, by - 12.0));
        }
        assert_eq!(rows.hits.len(), 12);
        for i in [0usize, 5, 6, 10, 11] {
            let (bx, by) = pos(i);
            let want = voice_cmd(i);
            assert_eq!(rows.hit(bx + 7.0, by + 7.0), want, "第 {i} 项框内");
            assert_eq!(rows.hit(bx, by), want, "第 {i} 项左上角");
            assert_eq!(rows.hit(bx + 19.0, by + 20.0), want, "第 {i} 项右侧文字区");
        }
        assert_eq!(rows.hit(10.0, 10.0), None);
        assert_eq!(rows.hit(600.0, 600.0), None);
        // 推导出的热区只接管角色语音命令，音量/MUTE/TEST/OK/CANCEL 仍用坐标表。
        for i in 0..MAX_VOICE_TOGGLES {
            assert!(rows.table_cmd_replaced(voice_cmd(i).unwrap()), "第 {i} 项");
        }
        for cmd in [1u8, 2, 3, 4, 5, 6, 7, 17, 18, 19, 20, 21, 22, 23, 24, 25, 36, 37, 40, 41, 42, 100, 101] {
            assert!(!rows.table_cmd_replaced(cmd), "cmd {cmd} 不应被推导结果接管");
        }
        // 没推导出任何行时坐标表原样生效。
        let empty = FlatVoiceRows::default();
        assert!(!empty.table_cmd_replaced(26) && empty.hit(570.0, 430.0).is_none());
    }

    #[test]
    fn subdir_rows_map_the_fourth_volume_row_to_hse_only_when_present() {
        let track = |y: f32| [996.0, y, 1196.0, y + 12.0];
        let mute = |y: f32| Some([950.0, y - 10.0, 990.0, y + 22.0]);
        let mut rows = SubdirRows {
            volume: vec![track(78.0), track(115.0), track(153.0), track(188.0)],
            mutes: vec![mute(78.0), mute(115.0), mute(153.0), mute(188.0)],
            voices: Vec::new(),
            hse: true,
        };
        assert_eq!(rows.hit(1100.0, 194.0), Some(HSE_VOLUME));
        assert_eq!(rows.hit(970.0, 194.0), Some(HSE_MUTE));
        assert_eq!(rows.hit(920.0, 194.0), Some(HSE_TEST));
        assert_eq!(rows.hit(1100.0, 120.0), Some(18));
        assert_eq!(rows.slider_value(HSE_VOLUME, 996.0, 20.0), Some(0));
        assert_eq!(rows.slider_value(HSE_VOLUME, 1196.0, 20.0), Some(100));
        rows.hse = false;
        assert_eq!(rows.hit(1100.0, 194.0), None);
        assert_eq!(rows.hit(970.0, 194.0), None);
        assert_eq!(rows.slider_value(HSE_VOLUME, 1100.0, 20.0), None);
    }

    #[test]
    fn classic_config_widgets_fit_800x600_and_cancel_is_reachable() {
        for &(x0, y0, x1, y1, cmd) in WIDGETS_CLASSIC {
            assert!(x0 >= 0.0 && y0 >= 0.0 && x1 <= 800.0 && y1 <= 600.0, "cmd {cmd}");
        }
        // 底图上 OK、CANCEL 的文字中心。
        assert_eq!(hit_layout(ConfigLayout::Classic, 616.0, 570.0), Some(100));
        assert_eq!(hit_layout(ConfigLayout::Classic, 710.0, 570.0), Some(101));
        assert_eq!(slider_value_layout(ConfigLayout::Classic, 1, 39.0), 0);
        assert_eq!(slider_value_layout(ConfigLayout::Classic, 17, 775.0), 100);
        // 勾选标记落在底图方框内（方框左上角偏 (1, 12)）。
        for (cmd, x, y) in [(6, 32.0, 530.0), (13, 311.0, 320.0), (16, 311.0, 555.0), (36, 145.0, 530.0), (37, 145.0, 564.0)] {
            assert_eq!(hit_layout(ConfigLayout::Classic, x + 7.0, y + 7.0), Some(cmd));
        }
        for (i, &(x, y)) in VOICE_CHECKS_CLASSIC.iter().enumerate() {
            assert_eq!(hit_layout(ConfigLayout::Classic, x + 8.0, y + 19.0), Some(26 + i as u8));
        }
    }

    #[test]
    fn edition_checks_follow_mode_nnl() {
        let mut s = Settings::default();
        assert!(check_state(&s, 37) && !check_state(&s, 36), "原程序默认优化演出脚本");
        s.mode_nnl = 0;
        assert!(check_state(&s, 36) && !check_state(&s, 37));
        assert_eq!(Settings::from_bytes(&s.to_bytes()).mode_nnl, 0);
        assert_eq!(Settings::from_bytes(b"").mode_nnl, 1);
        assert!(is_edition_widget(36) && is_edition_widget(37) && !is_edition_widget(7));
    }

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

