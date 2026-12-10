use crate::script::{NodeKind, ScriptIr};
/// Expand source includes before VM label indexing. Game resources remain read-only.
pub fn expand_includes(
    name: &str,
    root: ScriptIr,
    mut load: impl FnMut(&str) -> anyhow::Result<ScriptIr>,
) -> anyhow::Result<ScriptIr> {
    fn expand(
        name: &str, ir: ScriptIr, stack: &mut Vec<String>, output: &mut ScriptIr,
        load: &mut impl FnMut(&str) -> anyhow::Result<ScriptIr>,
    ) -> anyhow::Result<()> {
        let key = name.to_ascii_lowercase();
        anyhow::ensure!(stack.len() < 32 && !stack.contains(&key), "recursive Minori #include: {stack:?} -> {name}");
        stack.push(key);
        for mut node in ir.nodes {
            let include = match &node.kind {
                NodeKind::Raw(raw) => raw.text.strip_prefix("#include").filter(|rest| rest.starts_with(char::is_whitespace)).map(str::trim),
                _ => None,
            };
            if let Some(target) = include {
                let target = target.trim_matches('"');
                anyhow::ensure!(!target.is_empty(), "empty #include in {name}");
                let next = load(target)?;
                expand(target, next, stack, output, load)?;
            } else {
                anyhow::ensure!(output.nodes.len() < 1_000_000, "expanded Minori script too large");
                node.line = output.nodes.len() as u32 + 1;
                output.nodes.push(node);
            }
        }
        stack.pop();
        Ok(())
    }
    let mut output = ScriptIr::default();
    expand(name, root, &mut Vec::new(), &mut output, &mut load)?;
    Ok(output)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn includes_keep_order_and_renumber_the_vm_program() {
        let root = ScriptIr::parse(".wait 1\n#include nested.sc\n.end");
        let output = expand_includes("main.sc", root, |name| {
            anyhow::ensure!(name == "nested.sc", "missing source");
            Ok(ScriptIr::parse(".label target\n.wait 2"))
        }).unwrap();
        assert_eq!(output.nodes.len(), 4);
        assert_eq!(output.nodes.iter().map(|n| n.line).collect::<Vec<_>>(), vec![1,2,3,4]);
        assert!(matches!(output.nodes[1].kind, NodeKind::Label(_)));
        assert!(matches!(output.nodes[3].kind, NodeKind::End));
    }
    #[test]
    fn cycles_and_missing_sources_report_errors() {
        assert!(expand_includes("loop.sc", ScriptIr::parse("#include LOOP.sc"), |_| Ok(ScriptIr::default())).unwrap_err().to_string().contains("recursive"));
        assert!(expand_includes("main.sc", ScriptIr::parse("#include absent.sc"), |_| anyhow::bail!("source missing")).unwrap_err().to_string().contains("missing"));
    }
}
