use eden_engine::vfs::Vfs;
use eden_formats::{script::NodeKind, sqz::Sqz};
use eden_tools::coverage::CoverageReport;
use std::collections::BTreeMap;

fn main() -> anyhow::Result<()> {
    env_logger::init();
    let mut args = std::env::args().skip(1);
    let first = args.next().ok_or_else(|| {
        anyhow::anyhow!(
            "usage: minori-probe <game-dir> [--coverage [--ron <out>]] [--lang auto|ja|zh-CN] [--images <list>] [--sqz <archive-group> <entry>]"
        )
    })?;
    let (coverage_mode, root) = if first == "coverage" {
        let root = args
            .next()
            .ok_or_else(|| anyhow::anyhow!("usage: minori-probe coverage <game-dir> [--ron <out>] [--lang auto|ja|zh-CN]"))?;
        (true, root)
    } else {
        (false, first)
    };
    let mut coverage = coverage_mode;
    let mut ron_out: Option<String> = None;
    let mut extra_option: Option<String> = None;
    let mut rest = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--coverage" => coverage = true,
            "--ron" => {
                ron_out = Some(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("missing path after --ron"))?,
                );
            }
            "--lang" => {
                let lang = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing language after --lang"))?;
                std::env::set_var("MINORI_LANGUAGE", lang);
            }
            _ => {
                if extra_option.is_none() {
                    extra_option = Some(arg);
                } else {
                    rest.push(arg);
                }
            }
        }
    }

    let vfs = Vfs::open(root)?;
    let lang = if vfs.is_chinese() { "zh-CN" } else { "ja" };
    if coverage {
        let mut report = CoverageReport::new(&vfs.profile().id, lang);
        let scripts = vfs.script_names();
        for name in &scripts {
            let ir = vfs.script(name).ok_or_else(|| {
                anyhow::anyhow!("script cannot be decoded or includes could not be resolved: {name}")
            })?;
            report.analyze_script(name, &ir);
        }
        print!("{}", report.format_text());
        if let Some(path) = ron_out {
            let text = ron::ser::to_string_pretty(&report, ron::ser::PrettyConfig::default())?;
            std::fs::write(path, text)?;
        }
        return Ok(());
    }

    println!("profile={:?}", vfs.profile());
    let mut unknown = BTreeMap::<String, usize>::new();
    let scripts = vfs.script_names();
    for name in &scripts {
        let ir = vfs.script(name).ok_or_else(|| {
            anyhow::anyhow!("script cannot be decoded or includes could not be resolved: {name}")
        })?;
        for node in &ir.nodes {
            if let NodeKind::Raw(raw) = &node.kind {
                *unknown.entry(raw.tag.clone()).or_default() += 1;
            }
        }
    }
    println!("scripts parsed with includes: {}", scripts.len());
    println!("unsupported syntax counts (including repeated includes): {unknown:?}");
    if let Some(option) = extra_option {
        if option == "--images" {
            let list = rest
                .into_iter()
                .next()
                .ok_or_else(|| anyhow::anyhow!("missing image name list"))?;
            anyhow::ensure!(
                std::fs::metadata(&list)?.len() <= 1024 * 1024,
                "image name list exceeds bound"
            );
            let names = std::fs::read_to_string(list)?;
            let mut checked = 0;
            for name in names.lines() {
                let image = vfs
                    .image(name)
                    .ok_or_else(|| anyhow::anyhow!("image decode/composition failed: {name}"))?;
                println!(
                    "image {name}: {}x{}, {} RGBA bytes",
                    image.w,
                    image.h,
                    image.rgba.len()
                );
                checked += 1;
            }
            anyhow::ensure!(vfs.localization_error().is_none(), "localized image read failed");
            println!("images checked={checked}");
            return Ok(());
        }
        anyhow::ensure!(option == "--sqz", "unknown probe option");
        let mut it = rest.into_iter();
        let group = it
            .next()
            .ok_or_else(|| anyhow::anyhow!("missing archive group"))?;
        let group = match group.as_str() {
            "bg" => "bg",
            "st" => "st",
            "sys" => "sys",
            _ => anyhow::bail!("SQZ group must be bg/st/sys"),
        };
        let name = it
            .next()
            .ok_or_else(|| anyhow::anyhow!("missing SQZ entry"))?;
        let bytes = vfs
            .read_entry_debug(group, &name)
            .ok_or_else(|| anyhow::anyhow!("cannot read SQZ entry {name}"))?;
        let animation = Sqz::parse(bytes)?;
        let count = animation.frame_count();
        println!("SQZ {}x{} frames={count}", animation.width, animation.height);
        for i in [0, count - 1] {
            println!("SQZ frame {i}: {} RGBA bytes", animation.decode_frame(i)?.len());
        }
    }
    Ok(())
}
