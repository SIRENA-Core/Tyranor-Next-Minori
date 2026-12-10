use super::*;

fn font() -> GlyphAtlas {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../android/app/src/main/assets/fonts/NotoSansSC-Regular.ttf");
    GlyphAtlas::from_bytes(std::fs::read(path).unwrap()).unwrap()
}
fn status() -> QuickStatus {
    QuickStatus {
        available: true,
        can_save: true,
        can_backlog: true,
        ..Default::default()
    }
}
/// 常见横屏：(宽, 高, 密度, 逻辑宽, 逻辑高)
const SCREENS: [(f32, f32, f32, f32, f32); 6] = [
    (1920.0, 1080.0, 2.625, 1024.0, 640.0),
    (1920.0, 1080.0, 2.625, 1280.0, 720.0),
    (1280.0, 720.0, 1.5, 1024.0, 640.0),
    (2400.0, 1080.0, 2.75, 1024.0, 640.0),
    (2400.0, 1080.0, 2.75, 1280.0, 720.0),
    (2560.0, 1600.0, 2.0, 1024.0, 640.0),
];
fn screen((width, height, density, lw, lh): (f32, f32, f32, f32, f32)) -> Screen {
    let bar = eden_engine::Viewport::with_logical(width as u32, height as u32, lw, lh).origin_x;
    Screen {
        width,
        height,
        density,
        bar,
    }
}
fn bar(now: Instant) -> QuickBar {
    let mut bar = QuickBar::new(font(), None, now);
    bar.set_screen(screen(SCREENS[0]));
    bar
}
fn centre(rect: [f32; 4]) -> (f32, f32) {
    (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5)
}
fn tap(bar: &mut QuickBar, at: (f32, f32), status: &QuickStatus, now: Instant) -> Reply {
    let down = bar.touch(Touch::Down, 1, at.0, at.1, status, now);
    if !down.consumed {
        return down;
    }
    bar.touch(Touch::Up, 1, at.0, at.1, status, now)
}
/// 展开并返回动效结束后的时刻。
fn open(bar: &mut QuickBar, status: &QuickStatus, now: Instant) -> Instant {
    let at = centre(bar.handle_rect(0.0));
    assert!(tap(bar, at, status, now).consumed);
    assert!(bar.open);
    now + Duration::from_secs(1)
}
fn cell(bar: &QuickBar, item: Item) -> (f32, f32) {
    centre(
        bar.panel()
            .cell_rect(ITEMS.iter().position(|&i| i == item).unwrap()),
    )
}

#[test]
fn bundled_font_covers_every_string() {
    let font = font();
    for text in ZH.all().into_iter().chain(JA.all()) {
        for c in text.chars() {
            assert!(font.covers(c), "内置字体缺字 {c}（{text}）");
        }
    }
}

#[test]
fn layout_stays_on_screen_and_prefers_letterbox() {
    let now = Instant::now();
    let mut bar = bar(now);
    for spec in SCREENS {
        for left in [false, true] {
            bar.set_screen(screen(spec));
            bar.prefs.left = left;
            for y in [0.0, 0.22, 1.0] {
                bar.prefs.y = y;
                let panel = bar.panel();
                let on_screen = |r: [f32; 4]| {
                    r[0] >= -0.5
                        && r[1] >= -0.5
                        && r[0] + r[2] <= spec.0 + 0.5
                        && r[1] + r[3] <= spec.1 + 0.5
                };
                assert!(on_screen(panel.rect), "{spec:?} {:?}", panel.rect);
                assert!(on_screen(bar.handle_rect(0.0)), "{spec:?}");
                assert!(on_screen(bar.handle_rect(1.0)), "{spec:?}");
                let black = bar.screen.bar;
                if black >= bar.dp(34.0) {
                    assert!(
                        panel.rect[2] <= black + 0.5,
                        "{spec:?} 面板应整个落在黑边内"
                    );
                }
            }
        }
    }
}

#[test]
fn taps_outside_collapsed_bar_reach_the_game() {
    let now = Instant::now();
    let mut bar = bar(now);
    assert!(!tap(&mut bar, (960.0, 900.0), &status(), now).consumed);
}

#[test]
fn blank_tap_collapses_without_reaching_the_game() {
    let now = Instant::now();
    let mut bar = bar(now);
    let later = open(&mut bar, &status(), now);
    let reply = tap(&mut bar, (960.0, 900.0), &status(), later);
    assert!(reply.consumed && reply.action.is_none() && !bar.open);
}

#[test]
fn toggles_keep_panel_open_and_one_shots_close_it() {
    let now = Instant::now();
    let mut bar = bar(now);
    let later = open(&mut bar, &status(), now);
    let at = cell(&bar, Item::Auto);
    assert_eq!(
        tap(&mut bar, at, &status(), later).action,
        Some(Action::ToggleAuto)
    );
    assert!(bar.open);
    let at = cell(&bar, Item::QuickSave);
    assert_eq!(
        tap(&mut bar, at, &status(), later).action,
        Some(Action::QuickSave)
    );
    assert!(!bar.open);
}

#[test]
fn title_and_quick_load_need_confirmation() {
    let now = Instant::now();
    let mut quick = status();
    quick.quick_slot = Some(std::time::SystemTime::UNIX_EPOCH);
    for (item, action) in [
        (Item::Title, Action::Title),
        (Item::QuickLoad, Action::QuickLoad),
    ] {
        let mut bar = bar(now);
        let later = open(&mut bar, &quick, now);
        let at = cell(&bar, item);
        assert_eq!(
            tap(&mut bar, at, &quick, later).action,
            Some(Action::StopAdvance)
        );
        let (_, cancel, confirm) = bar.dialog_rects();
        assert_eq!(tap(&mut bar, centre(cancel), &quick, later).action, None);
        assert!(!bar.dialog_open());
        let later = open(&mut bar, &quick, later + Duration::from_secs(1));
        let at = cell(&bar, item);
        tap(&mut bar, at, &quick, later);
        assert_eq!(
            tap(&mut bar, centre(confirm), &quick, later).action,
            Some(action)
        );
    }
}

#[test]
fn unavailable_items_do_nothing() {
    let now = Instant::now();
    let mut bar = bar(now);
    let later = open(&mut bar, &status(), now);
    let at = cell(&bar, Item::QuickLoad);
    assert_eq!(tap(&mut bar, at, &status(), later).action, None);
    assert!(bar.open && !bar.dialog_open());
    let backlog = QuickStatus {
        backlog: true,
        ..status()
    };
    let at = cell(&bar, Item::Save);
    assert_eq!(tap(&mut bar, at, &backlog, later).action, None);
    let at = cell(&bar, Item::Backlog);
    assert_eq!(
        tap(&mut bar, at, &backlog, later).action,
        Some(Action::Backlog)
    );
}

#[test]
fn long_press_holds_skip_until_release() {
    let now = Instant::now();
    let mut bar = bar(now);
    let later = open(&mut bar, &status(), now);
    let (x, y) = cell(&bar, Item::Skip);
    bar.touch(Touch::Down, 7, x, y, &status(), later);
    assert_eq!(
        bar.tick(&status(), later + LONG_PRESS),
        Some(Action::HoldSkip(true))
    );
    let reply = bar.touch(Touch::Up, 7, x, y, &status(), later + LONG_PRESS * 2);
    assert_eq!(reply.action, Some(Action::HoldSkip(false)));
}

#[test]
fn leaving_the_story_releases_hold_and_hides_the_bar() {
    let now = Instant::now();
    let mut bar = bar(now);
    let later = open(&mut bar, &status(), now);
    let (x, y) = cell(&bar, Item::Skip);
    bar.touch(Touch::Down, 7, x, y, &status(), later);
    bar.tick(&status(), later + LONG_PRESS);
    let movie = QuickStatus::default();
    assert_eq!(
        bar.tick(&movie, later + LONG_PRESS),
        Some(Action::HoldSkip(false))
    );
    assert!(bar.layers(&movie, later).is_empty());
    bar.touch(Touch::Up, 7, x, y, &movie, later);
    assert!(
        !bar.touch(Touch::Down, 8, 1900.0, 300.0, &movie, later)
            .consumed
    );
}

#[test]
fn panel_collapses_after_idling_and_back_closes_it() {
    let now = Instant::now();
    let mut bar = bar(now);
    let later = open(&mut bar, &status(), now);
    bar.tick(&status(), later + AUTO_COLLAPSE);
    assert!(!bar.open);
    let later = open(&mut bar, &status(), later + AUTO_COLLAPSE * 2);
    assert!(bar.back(later));
    assert!(!bar.back(later));
}

#[test]
fn dragged_position_is_remembered() {
    let dir = std::env::temp_dir().join(format!("quickbar-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("quickbar.tsv");
    let now = Instant::now();
    let mut first = QuickBar::new(font(), Some(path.clone()), now);
    first.set_screen(screen(SCREENS[0]));
    let (x, y) = centre(first.handle_rect(0.0));
    first.touch(Touch::Down, 1, x, y, &status(), now);
    first.touch(Touch::Move, 1, 40.0, 800.0, &status(), now);
    first.touch(Touch::Up, 1, 40.0, 800.0, &status(), now);
    assert!(!first.open);
    let second = QuickBar::new(font(), Some(path), now);
    assert!(second.prefs.left && second.prefs.y > 0.6);
    std::fs::remove_dir_all(dir).unwrap();
}

/// 设置 `QUICKBAR_PREVIEW=<目录>` 时输出各状态的合成预览，用来检查观感。
#[test]
fn preview() {
    let Some(dir) = std::env::var_os("QUICKBAR_PREVIEW") else {
        return;
    };
    let now = Instant::now();
    for (index, spec, chinese) in [
        (0, SCREENS[0], true),
        (1, SCREENS[1], false),
        (2, SCREENS[2], false),
    ] {
        let mut bar = bar(now);
        bar.set_screen(screen(spec));
        let status = QuickStatus {
            chinese,
            auto: true,
            ..status()
        };
        let mut later = open(&mut bar, &status, now);
        for (name, dialog) in [("open", None), ("ask", Some(Ask::Title))] {
            bar.dialog = dialog;
            bar.notify(Notice::Saved, later);
            later += Duration::from_millis(200);
            let (w, h) = (spec.0 as usize, spec.1 as usize);
            let mut out = vec![0.0f32; w * h * 3];
            for (i, p) in out.chunks_exact_mut(3).enumerate() {
                let x = (i % w) as f32;
                let inside = x >= bar.screen.bar && x < spec.0 - bar.screen.bar;
                p.copy_from_slice(if inside {
                    &[0.55, 0.62, 0.7]
                } else {
                    &[0.0, 0.0, 0.0]
                });
            }
            for layer in bar.layers(&status, later) {
                let [lx, ly, lw, lh] = layer.rect;
                for y in ly.max(0.0) as usize..((ly + lh) as usize).min(h) {
                    for x in lx.max(0.0) as usize..((lx + lw) as usize).min(w) {
                        let u = (((x as f32 - lx) / lw) * layer.bitmap.width as f32) as usize;
                        let v = (((y as f32 - ly) / lh) * layer.bitmap.height as f32) as usize;
                        let u = u.min(layer.bitmap.width as usize - 1);
                        let v = v.min(layer.bitmap.height as usize - 1);
                        let s = &layer.bitmap.rgba[(v * layer.bitmap.width as usize + u) * 4..];
                        let a = s[3] as f32 / 255.0 * layer.alpha;
                        for c in 0..3 {
                            let d = &mut out[(y * w + x) * 3 + c];
                            *d = s[c] as f32 / 255.0 * layer.alpha + *d * (1.0 - a);
                        }
                    }
                }
            }
            let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
            ppm.extend(out.iter().map(|v| (v * 255.0) as u8));
            std::fs::write(
                std::path::Path::new(&dir).join(format!("{index}-{name}.ppm")),
                ppm,
            )
            .unwrap();
        }
    }
}
