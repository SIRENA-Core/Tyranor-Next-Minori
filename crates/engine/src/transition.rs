//! 舞台过渡：100 Hz 时钟，P = floor(tick × speed / 10)。
pub(crate) fn duration(kind: i64, speed: u32, (w, h): (i32, i32)) -> u32 {
    if speed == 0 {
        return 0;
    }
    let steps = match kind {
        0 | 18 => 256,
        1 => 512,
        2 => 400, // 比例表缺失，只有时长与换图时点按原程序。
        3..=13 => {
            log::warn!("方块过渡 {kind} 暂用淡入淡出");
            256
        }
        14 | 15 | 17 => w as u64 + 1,
        16 => h as u64 + 1,
        _ => return 0,
    };
    (steps * 10).div_ceil(speed as u64).min(u32::MAX as u64) as u32
}

/// 顶点参数：类型、进度、目标矩形宽高占比。14/15 的高按整数除法截断。
pub(crate) fn params(kind: i64, p: u32, w: f32, h: f32) -> [f32; 4] {
    let step = p as f32;
    let (x, y) = match kind {
        14 | 15 => (step / w, (step * h / w).floor() / h),
        16 => (1.0, step / h),
        17 => (step / w, 1.0),
        _ => (1.0, 1.0),
    };
    [kind as f32, step, x, y]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_end_ticks() {
        for (w, h) in [(800, 600), (1024, 640), (1280, 720)] {
            for kind in [14, 15, 16, 17] {
                let limit = if kind == 16 { h } else { w } as u32;
                for speed in [10, 31, 40] {
                    let t = duration(kind, speed, (w, h));
                    assert!((t - 1) * speed / 10 <= limit && t * speed / 10 > limit);
                }
            }
            assert_eq!(duration(2, 10, (w, h)), 400);
            assert_eq!(duration(18, 10, (w, h)), 256);
            assert_eq!(duration(22, 10, (w, h)), 0);
        }
    }
}
