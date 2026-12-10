use eden_engine::vfs::Vfs;
use eden_formats::{script::NodeKind, sqz::Sqz};
use std::collections::BTreeMap;
fn main() -> anyhow::Result<()> {
    env_logger::init();
    let mut args = std::env::args().skip(1);
    let root = args.next().ok_or_else(|| anyhow::anyhow!("usage: minori-probe <game-dir> [--sqz <archive-group> <entry>]") )?;
    let vfs = Vfs::open(root)?;
    println!("profile={:?}", vfs.profile());
    let mut unknown = BTreeMap::<String, usize>::new();
    let scripts = vfs.script_names();
    for name in &scripts {
        let ir = vfs.script(name).ok_or_else(|| anyhow::anyhow!("script cannot be decoded or includes could not be resolved: {name}"))?;
        for node in &ir.nodes {
            if let NodeKind::Raw(raw) = &node.kind { *unknown.entry(raw.tag.clone()).or_default() += 1; }
        }
    }
    println!("scripts parsed with includes: {}", scripts.len());
    println!("unsupported syntax counts (including repeated includes): {unknown:?}");
    if let Some(option) = args.next() {
        if option == "--images" {
            let list = args.next().ok_or_else(|| anyhow::anyhow!("missing image name list"))?;
            anyhow::ensure!(std::fs::metadata(&list)?.len() <= 1024 * 1024, "image name list exceeds bound");
            let names = std::fs::read_to_string(list)?;
            let mut checked = 0;
            for name in names.lines() {
                let image = vfs.image(name).ok_or_else(|| anyhow::anyhow!("image decode/composition failed: {name}"))?;
                println!("image {name}: {}x{}, {} RGBA bytes", image.w, image.h, image.rgba.len());
                checked += 1;
            }
            anyhow::ensure!(vfs.localization_error().is_none(), "localized image read failed");
            println!("images checked={checked}");
            return Ok(());
        }
        anyhow::ensure!(option == "--sqz", "unknown probe option");
        let group = args.next().ok_or_else(|| anyhow::anyhow!("missing archive group"))?;
        let group = match group.as_str() { "bg" => "bg", "st" => "st", "sys" => "sys", _ => anyhow::bail!("SQZ group must be bg/st/sys") };
        let name = args.next().ok_or_else(|| anyhow::anyhow!("missing SQZ entry"))?;
        let bytes = vfs.read_entry_debug(group, &name).ok_or_else(|| anyhow::anyhow!("cannot read SQZ entry {name}"))?;
        let animation = Sqz::parse(bytes)?;
        let count = animation.frame_count();
        println!("SQZ {}x{} frames={count}", animation.width, animation.height);
        for i in [0, count - 1] { println!("SQZ frame {i}: {} RGBA bytes", animation.decode_frame(i)?.len()); }
    }
    Ok(())
}
