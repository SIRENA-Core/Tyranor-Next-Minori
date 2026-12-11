//! 非 eden 作品的“已通关”判断：标题换成带 Memories 的底图、CG 鉴赏全开都以此为准。
//!
//! 原程序在标题画面查的是脚本写下的全局标记，名字因作品而异：有的叫 `XXX_CLEAR`，
//! ef - the latter tale 则是结局剧本 `800_01.sc` 末尾写的 `ef_800_01`。宿主不按作品名写死，
//! 而是认两类标记：
//! 1. 名字以 `_CLEAR` 结尾的全局（`OP_CLEAR` 只代表看过片头，不算）；
//! 2. 结局标记：这个全局每一处非零写入都在“结局剧本”里。结局剧本指不再 `.chain`
//!    到下一个脚本、并且放片尾（`.movie` / `.movie2` / `.endScroll`）的脚本。
//!    bad end 剧本只停音乐就 `.end`，不会被当成通关；章节里也会写的变量（如
//!    `EYE_SEQ_DEFAULT`）因为在普通章节里出现过，同样被排除。

use std::collections::{BTreeMap, BTreeSet};

use eden_formats::script::{Arg, AssignValue, NodeKind, ScriptIr};

/// 一个脚本里与通关判断有关的事实。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ScriptFacts {
    /// 不再 `.chain` 且放片尾的结局剧本。
    pub ending: bool,
    /// 写成非零（或非字面量）的全局变量名，已转小写。
    pub set_globals: Vec<String>,
}

pub fn script_facts(ir: &ScriptIr) -> ScriptFacts {
    let mut chains = false;
    let mut credits = false;
    let mut set_globals = Vec::new();
    for node in &ir.nodes {
        match &node.kind {
            NodeKind::Chain(_) => chains = true,
            NodeKind::Movie(_) | NodeKind::EndScroll(_) => credits = true,
            NodeKind::SetGlobal(assign) => {
                let zero = matches!(assign.value, AssignValue::Simple(Arg::Int(0)));
                if !zero {
                    set_globals.push(assign.var.to_ascii_lowercase());
                }
            }
            _ => {}
        }
    }
    ScriptFacts { ending: credits && !chains, set_globals }
}

/// 汇总出结局标记（小写）。
pub fn ending_flags<'a>(scripts: impl IntoIterator<Item = &'a ScriptFacts>) -> BTreeSet<String> {
    let mut in_ending = BTreeSet::new();
    let mut elsewhere = BTreeSet::new();
    for facts in scripts {
        let target = if facts.ending { &mut in_ending } else { &mut elsewhere };
        target.extend(facts.set_globals.iter().cloned());
    }
    in_ending.difference(&elsewhere).cloned().collect()
}

fn nonzero(value: &str) -> bool {
    value.trim().parse::<i64>().map_or(false, |n| n != 0)
}

/// 进度里有没有 `XXX_CLEAR`（不含 `OP_CLEAR`）。
pub fn has_route_clear(progress: &BTreeMap<String, String>) -> bool {
    progress.iter().any(|(k, v)| {
        let up = k.to_ascii_uppercase();
        up.ends_with("_CLEAR") && up != "OP_CLEAR" && nonzero(v)
    })
}

/// 进度里有没有任何非零全局；没有就不必扫脚本。
pub fn has_any_flag(progress: &BTreeMap<String, String>) -> bool {
    progress.values().any(|v| nonzero(v))
}

/// 进度里有没有已写下的结局标记。
pub fn has_ending_flag(progress: &BTreeMap<String, String>, flags: &BTreeSet<String>) -> bool {
    progress
        .iter()
        .any(|(k, v)| nonzero(v) && flags.contains(&k.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(src: &str) -> ScriptFacts {
        script_facts(&ScriptIr::parse(src))
    }

    fn progress(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn ending_script_needs_credits_and_no_chain() {
        let ed = facts(".movie2\ted.avi\t800\t600\ted.ogg\t44100\t2\tf\n.setGlobal\tgame_end\t=\t1\n.end\n");
        assert!(ed.ending);
        assert_eq!(ed.set_globals, vec!["game_end"]);
        let scroll = facts(".endScroll\tf\n.setGlobal\tALL_CLEAR\t=\t1\n.end\n");
        assert!(scroll.ending);
        let bad_end = facts(".playBGM\t*\n.setGlobal\tBADEND1\t=\t1\n.end\n");
        assert!(!bad_end.ending);
        let chapter = facts(".movie\t1\top.avi\t800\t600\tt\n.setGlobal\tch1\t=\t1\n.chain\tnext.sc\n");
        assert!(!chapter.ending);
    }

    #[test]
    fn zero_writes_are_ignored() {
        let f = facts(".setGlobal\tflag\t=\t0\n.setGlobal\tother\t=\t2\n");
        assert_eq!(f.set_globals, vec!["other"]);
    }

    #[test]
    fn flags_also_written_in_chapters_are_not_endings() {
        let ending = facts(".setGlobal\tEYE\t=\t2\n.movie\t1\ted.avi\t800\t600\tf\n.setGlobal\tfin\t=\t1\n.end\n");
        let chapter = facts(".setGlobal\tEYE\t=\t2\n.setGlobal\tch1\t=\t1\n.chain\tnext.sc\n");
        let bad_end = facts(".setGlobal\tbad\t=\t1\n.end\n");
        let flags = ending_flags([&ending, &chapter, &bad_end]);
        assert_eq!(flags.into_iter().collect::<Vec<_>>(), vec!["fin".to_string()]);
    }

    #[test]
    fn progress_checks() {
        let flags: BTreeSet<String> = ["ef_800_01".to_string()].into();
        assert!(has_ending_flag(&progress(&[("EF_800_01", "1")]), &flags));
        assert!(!has_ending_flag(&progress(&[("ef_800_01", "0"), ("ef_609_01", "1")]), &flags));
        assert!(has_route_clear(&progress(&[("ef_clear", "1")])));
        assert!(!has_route_clear(&progress(&[("OP_CLEAR", "1")])));
        assert!(!has_any_flag(&progress(&[("a", "0"), ("b", "x")])));
        assert!(has_any_flag(&progress(&[("pre001", "1")])));
    }
}
