//! Game-independent startup metadata. Known configurations are fallbacks, not an allow-list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameProfile {
    pub id: String,
    pub entry_script: String,
    pub canvas: [u32; 2],
    pub eden_ui: bool,
}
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
        Ok(Self { id, entry_script, canvas: fallback.map_or([1024, 640], |p| p.canvas), eden_ui: fallback.is_some_and(|p| p.eden_ui) })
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
    fn ambiguous_entry_and_mismatched_known_configuration_explain_failure() {
        let error = GameProfile::infer("future_minori", "auto", &names(&["one.sc", "two.sc"])).unwrap_err().to_string();
        assert!(error.contains("startup script")); assert!(error.contains("future_minori"));
        assert!(GameProfile::infer("perseus", "eden", &names(&["test.sc"])).is_err());
    }
}
