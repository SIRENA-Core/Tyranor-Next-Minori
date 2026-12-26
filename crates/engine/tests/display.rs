#![cfg(not(feature = "player"))]
use eden_engine::{engine::DisplayText, *};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

// 使用实际资源和字体，分支脚本独立于游戏剧情。
#[test]
#[ignore = "需要 MINORI_ROOT 和 MINORI_FONT_FILE"]
fn translated_choices_keep_vm_targets() -> anyhow::Result<()> {
    let root = PathBuf::from(std::env::var_os("MINORI_ROOT").unwrap());
    let font = std::fs::read(std::env::var_os("MINORI_FONT_FILE").unwrap())?;
    let vfs = Rc::new(Vfs::open(&root)?);
    let mut core = Engine::assemble(EngineServices {
        resources: Rc::new(NativeResourceStore::new(vfs.clone())),
        native_vfs: Some(vfs),
        font: FontSource::bytes(font, "Host"),
        audio: Rc::new(RefCell::new(NullAudio::default())),
        video: Rc::new(RefCell::new(NullVideoBackend::default())),
        storage: MemoryStorage::shared(),
        settings: Default::default(),
        cg_seen: Default::default(),
        read_history: Default::default(),
        progress: Default::default(),
    })?;
    core.start_new_game();
    let vm = core.vm.as_mut().unwrap();
    let ir = eden_formats::ScriptIr::parse(
        ".select A:l1 B:l2\n.label l1\n.end\n.label l2\n.set chosen = 2\n.end\n",
    );
    let state = vm.save();
    vm.restore(ir, "choices.sc", state);
    assert_eq!(vm.step(), eden_vm::Step::AwaitSelect);
    let original = core.compose_frame().0.glyphs2;
    assert!(!original.is_empty());
    core.set_display_text(DisplayText {
        choices: vec![None, Some("第二项".into())],
        ..Default::default()
    });
    let translated = core.redraw_frame().0.glyphs2;
    assert_ne!(translated, original);
    assert_eq!(core.compose_frame().0.glyphs2, translated);
    core.set_display_text(DisplayText::default());
    assert_eq!(core.redraw_frame().0.glyphs2, original);
    core.set_display_text(DisplayText {
        choices: vec![Some("第一项".into()), Some("第二项".into())],
        ..Default::default()
    });
    assert!(core.choose_item(1));
    let vm = core.vm.as_mut().unwrap();
    for _ in 0..3 {
        vm.step();
    }
    assert_eq!(vm.locals().get("chosen").map(String::as_str), Some("2"));
    Ok(())
}
