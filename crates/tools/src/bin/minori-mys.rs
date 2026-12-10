//! Read-only diagnostic for a user-provided legacy localization container.
use eden_formats::molebox::recover_package_key;
use std::{fs, path::PathBuf};
fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let loader = PathBuf::from(args.next().ok_or_else(|| anyhow::anyhow!("usage: minori-mys <metadata-container> <package.mys> [member ...]"))?);
    let package = PathBuf::from(args.next().ok_or_else(|| anyhow::anyhow!("missing package"))?);
    anyhow::ensure!(fs::metadata(&loader)?.len() <= 16 * 1024 * 1024, "metadata container exceeds bound");
    let name = package.file_name().and_then(|s| s.to_str()).ok_or_else(|| anyhow::anyhow!("invalid package basename"))?;
    let key = recover_package_key(&fs::read(loader)?, name)?;
    let archive = eden_formats::mys::MysArchive::open(&package, key.seed, key.substitution)?;
    println!("static metadata recovered; no executable code was run");
    println!("members={}", archive.len());
    let mut members = Vec::new();
    while let Some(argument) = args.next() {
        if argument == "--members" {
            let list = args.next().ok_or_else(|| anyhow::anyhow!("missing member list"))?;
            anyhow::ensure!(fs::metadata(&list)?.len() <= 1024 * 1024, "member list exceeds bound");
            members.extend(fs::read_to_string(list)?.lines().map(str::to_owned));
        } else { members.push(argument); }
    }
    let mut verified = 0;
    for member in members {
        let bytes = archive.read(&member)?.ok_or_else(|| anyhow::anyhow!("member missing: {member}"))?;
        println!("{member}: {} bytes, prefix={:02x?}", bytes.len(), &bytes[..bytes.len().min(8)]);
        verified += 1;
    }
    println!("verified={verified}");
    Ok(())
}
