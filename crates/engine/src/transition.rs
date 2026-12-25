//! 舞台过渡：100 Hz 时钟，P = floor(tick × speed / 10)。
pub(crate) fn duration(kind: i64, speed: u32, (w, h): (i32, i32)) -> u32 {
    if speed == 0 {
        return 0;
    }
    let steps = match kind {
        0 | 18 => 256,
        1 => 512,
        2 => 400,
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

// 先行篇 0x42fa15：200 个值均等于此二次曲线取 10 位有效数字。
// 用公式计算而不带入游戏数据；后半程倒序查表。跨版本同表尚未证实。
fn zoom(p: u32) -> f64 {
    let i = p.min(399u32.saturating_sub(p)) as f64;
    1.0 + 99.0 * i * i / (199.0 * 199.0)
}

/// 顶点参数：类型、进度、目标矩形宽高占比。14/15 的高按整数除法截断。
pub(crate) fn params(kind: i64, p: u32, w: f32, h: f32) -> [f32; 4] {
    let step = p as f32;
    let (x, y) = match kind {
        2 => {
            let ratio = zoom(p);
            let crop = |length: f32| (f64::from(length) / ratio).floor().max(1.0) as f32 / length;
            (crop(w), crop(h))
        }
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
    fn quadratic_zoom_reverses_at_the_switch() {
        assert_eq!(zoom(0), 1.0);
        assert_eq!(zoom(199), 100.0);
        assert!((zoom(100) - 25.9993687).abs() < 5e-9);
        for i in 0..200 {
            assert_eq!(zoom(i), zoom(399 - i));
            if i > 0 {
                assert!(zoom(i) > zoom(i - 1));
            }
        }
        assert_eq!(params(2, 200, 800.0, 600.0)[2..], [0.01, 0.01]);
    }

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
