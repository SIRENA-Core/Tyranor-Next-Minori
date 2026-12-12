//! Game-independent startup metadata. Known configurations are fallbacks, not an allow-list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameProfile {
    pub id: String,
    pub entry_script: String,
    pub canvas: [u32; 2],
    pub eden_ui: bool,
    /// 推导不出时才用的作品数据（见 `WorkFallback`）；没有时为 None。
    pub fallback_ui: Option<&'static WorkFallback>,
}
/// 子目录界面的按钮与脚本优先从素材和游戏目录里的 exe 推导（见 `ui_derive`）。
/// 只有游戏目录里没有 exe、读不到原程序的脚本表和布局表时，这两项对应关系无法从数据得出
/// （画面上的排列顺序与路线字母、回想脚本名都不一致），才用这里按作品记下的顺序。
#[derive(Debug, PartialEq, Eq)]
pub struct WorkFallback {
    pub id: &'static str,
    /// 路线选择页上的竖条从左到右各自开始的脚本。
    pub route_screen_order: &'static [&'static str],
    /// 回想版面各块按列（从左到右、列内从上到下）对应的脚本。
    pub recall_column_order: &'static [&'static str],
}
/// Trinoline Genesis：顺序取自 genesis.exe 的路线矩形表（.rdata 0x51b1a0）与回想脚本表（.data 0x547010）。
const GENESIS_FALLBACK: WorkFallback = WorkFallback {
    id: "genesis",
    route_screen_order: &["FDB00.sc", "FDD01.sc", "FDC00.sc", "FDE01.sc", "FDA00.sc", "FDF01.sc"],
    recall_column_order: &["memB.sc", "memD.sc", "memC.sc", "memE1.sc", "memE2.sc", "memA.sc", "memF1.sc", "memF2.sc"],
};
const WORK_FALLBACKS: &[&WorkFallback] = &[&GENESIS_FALLBACK];
struct Fallback {
    id: &'static str,
    entry: &'static str,
    canvas: [u32; 2],
    eden_ui: bool,
}
const FALLBACKS: &[Fallback] = &[
    Fallback { id: "eden", entry: "a001.sc", canvas: [1024, 640], eden_ui: true },
    Fallback { id: "perseus", entry: "test.sc", canvas: [1280, 720], eden_ui: false },
];
impl GameProfile {
    pub fn infer(prefix: &str, requested: &str, scripts: &[String]) -> anyhow::Result<Self> {
        let automatic = match prefix.to_ascii_lowercase().as_str() {
            "" => "paz-v0".to_owned(),
            "eden_main" | "eden_plusmosaic" => "eden".to_owned(),
            other => other.to_owned(),
        };
        let id = if requested.is_empty() || requested == "auto" { automatic } else { requested.to_owned() };
        let fallback = FALLBACKS.iter().find(|p| p.id == id);
        let find = |name: &str| scripts.iter().find(|s| s.eq_ignore_ascii_case(name)).cloned();
        let entry_script = if let Some(config) = fallback {
            find(config.entry)
        } else {
            ["test.sc", "start.sc", "main.sc", "a001.sc"].iter().find_map(|name| find(name))
                .or_else(|| (scripts.len() == 1).then(|| scripts[0].clone()))
        }.ok_or_else(|| anyhow::anyhow!("Minori profile {id:?} (PAZ {prefix:?}): cannot infer startup script from {} entries; an entry configuration is required", scripts.len()))?;
        let fallback_ui = WORK_FALLBACKS.iter().copied().find(|w| w.id == id);
        Ok(Self { id, entry_script, canvas: fallback.map_or([1024, 640], |p| p.canvas), eden_ui: fallback.is_some_and(|p| p.eden_ui), fallback_ui })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn names(v: &[&str]) -> Vec<String> { v.iter().map(|v| v.to_string()).collect() }
    #[test]
    fn existing_eden_and_unknown_profiles_do_not_need_a_whitelist() {
        let eden = GameProfile::infer("eden_main", "auto", &names(&["a001.sc", "b001.sc"])).unwrap();
        assert_eq!(eden.id, "eden"); assert!(eden.eden_ui);
        assert_eq!(GameProfile::infer("perseus", "auto", &names(&["TEST.sc", "K01.sc"])).unwrap().entry_script, "TEST.sc");
        let future = GameProfile::infer("future_minori", "auto", &names(&["main.sc", "chapter.sc"])).unwrap();
        assert_eq!(future.id, "future_minori"); assert!(!future.eden_ui);
        assert_eq!(GameProfile::infer("future_minori", "custom", &names(&["sole.sc"])).unwrap().id, "custom");
    }
    #[test]
    fn fallback_ui_data_is_attached_by_profile_id_only() {
        let g = GameProfile::infer("genesis", "auto", &names(&["test.sc", "FDA00.sc"])).unwrap();
        let ui = g.fallback_ui.expect("genesis 带兜底顺序");
        assert_eq!(ui.route_screen_order.len(), 6);
        assert_eq!(ui.recall_column_order.len(), 8);
        assert!(GameProfile::infer("perseus", "auto", &names(&["test.sc"])).unwrap().fallback_ui.is_none());
    }
    #[test]
    fn ambiguous_entry_and_mismatched_known_configuration_explain_failure() {
        let error = GameProfile::infer("future_minori", "auto", &names(&["one.sc", "two.sc"])).unwrap_err().to_string();
        assert!(error.contains("startup script")); assert!(error.contains("future_minori"));
        assert!(GameProfile::infer("perseus", "eden", &names(&["test.sc"])).is_err());
    }
}
