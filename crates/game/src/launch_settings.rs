use serde_json::{Map, Value};
use std::fs;
use std::io;
use std::path::Path;

struct LaunchSettings<'a> {
    values: Map<String, Value>,
    legacy_language: &'a str,
}

/// Writes the supplied settings before the engine loads them and returns the game language.
/// Settings never block a launch: bad input and write failures are only logged.
pub(crate) fn apply(save_dir: &Path, json: &str, legacy_language: &str) -> String {
    let values = match serde_json::from_str::<Map<String, Value>>(json) {
        Ok(values) => values,
        Err(error) => {
            log::warn!("Ignoring invalid or missing SETTINGS_JSON: {error}");
            Map::new()
        }
    };
    let settings = LaunchSettings {
        values,
        legacy_language,
    };
    let language = settings.language().to_owned();
    write(&save_dir.join("settings.tsv"), &settings.engine_updates());
    if let Some(enabled) = settings.field("quickBar", Value::as_bool) {
        write(
            &save_dir.join("quickbar.tsv"),
            &[("enabled", i64::from(enabled))],
        );
    }
    language
}

fn write(path: &Path, updates: &[(&str, i64)]) {
    if let Err(error) = update_file(path, updates) {
        log::warn!("Keeping current settings: {error:#}");
    }
}

impl LaunchSettings<'_> {
    fn language(&self) -> &str {
        if !self.legacy_language.is_empty() {
            // The legacy entry already delegates language validation to the VFS.
            return self.legacy_language;
        }
        self.field("gameLanguage", |value| {
            value
                .as_str()
                .filter(|tag| matches!(*tag, "auto" | "ja" | "zh-CN"))
        })
        .unwrap_or("auto")
    }

    fn field<'a, T>(&'a self, key: &str, parse: impl FnOnce(&'a Value) -> Option<T>) -> Option<T> {
        let value = self.values.get(key)?;
        let result = parse(value);
        if result.is_none() {
            log::warn!("Ignoring invalid SETTINGS_JSON field {key}");
        }
        result
    }

    // Out-of-range integers are clamped, as the launch protocol requires; other types are ignored.
    fn percent(&self, key: &str) -> Option<i64> {
        self.field(key, |value| match value.as_i64() {
            Some(n) => Some(n.clamp(0, 100)),
            None => value.is_u64().then_some(100),
        })
    }

    fn engine_updates(&self) -> Vec<(&'static str, i64)> {
        let mut updates = Vec::new();
        for (key, setting) in [
            ("textSpeed", "messageSpeedTBR"),
            ("readTextSpeed", "messageSpeedRead"),
            ("autoSpeed", "messageSpeedAutoPlay"),
        ] {
            if let Some(speed) = self.percent(key) {
                updates.push((setting, 100 - speed));
            }
        }
        for (key, volume, mute) in [
            ("bgmVolume", "volumeBGM", "muteBGM"),
            ("voiceVolume", "volumeVoice", "muteVoice"),
            ("seVolume", "volumeSE", "muteSE"),
        ] {
            if let Some(value) = self.percent(key) {
                updates.extend([(volume, value), (mute, 0)]);
            }
        }
        for (key, setting) in [
            ("stopVoiceOnAdvance", "stopVoiceAtNext"),
            ("screenEffects", "screenEffect"),
            ("spriteAnimation", "animation"),
        ] {
            if let Some(enabled) = self.field(key, Value::as_bool) {
                updates.push((setting, i64::from(enabled)));
            }
        }
        updates
    }
}

// Only the supplied keys change. Preserve other lines, including keys from newer engine versions.
fn update_file(path: &Path, updates: &[(&str, i64)]) -> anyhow::Result<()> {
    use anyhow::Context;
    use std::fmt::Write;

    if updates.is_empty() {
        return Ok(());
    }
    let old = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    let mut new = String::new();
    for line in old.split_inclusive('\n') {
        let replaced = line
            .split_once('=')
            .is_some_and(|(key, _)| updates.iter().any(|(setting, _)| *setting == key.trim()));
        if !replaced {
            new.push_str(line);
        }
    }
    if !new.is_empty() && !new.ends_with('\n') {
        new.push('\n');
    }
    for (key, value) in updates {
        writeln!(&mut new, "{key}={value}")?;
    }
    if new != old {
        // The native game process applies the patch before constructing its engine or quick bar.
        let temporary = path.with_extension("tsv.tmp");
        let result = fs::write(&temporary, new).and_then(|()| fs::rename(&temporary, path));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result.with_context(|| format!("update {}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eden_engine::settings::Settings;
    use std::path::PathBuf;

    struct SaveDir(PathBuf);

    impl SaveDir {
        fn new(name: &str) -> Self {
            let directory =
                std::env::temp_dir().join(format!("minori-settings-{}-{name}", std::process::id()));
            fs::create_dir(&directory).unwrap();
            Self(directory)
        }
    }

    impl Drop for SaveDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn complete_settings_use_engine_units() {
        let dir = SaveDir::new("complete");
        let language = apply(
            &dir.0,
            r#"{
            "gameLanguage":"zh-CN","textSpeed":78,"readTextSpeed":19,"autoSpeed":100,
            "bgmVolume":25,"voiceVolume":62,"seVolume":0,"stopVoiceOnAdvance":true,
            "screenEffects":false,"spriteAnimation":false,"quickBar":false
        }"#,
            "",
        );
        assert_eq!(language, "zh-CN");
        let actual = Settings::load(&dir.0.join("settings.tsv"));
        assert_eq!(
            (
                actual.message_speed_tbr,
                actual.message_speed_read,
                actual.message_speed_autoplay
            ),
            (22, 81, 0)
        );
        assert_eq!(
            (actual.volume_bgm, actual.volume_voice, actual.volume_se),
            (25, 62, 0)
        );
        assert_eq!(
            (
                actual.stop_voice_at_next,
                actual.screen_effect,
                actual.animation
            ),
            (1, 0, 0)
        );
        assert_eq!(
            fs::read_to_string(dir.0.join("quickbar.tsv")).unwrap(),
            "enabled=0\n"
        );
    }

    #[test]
    fn partial_settings_preserve_local_values_and_unmute_only_the_supplied_channel() {
        let dir = SaveDir::new("partial");
        let engine = dir.0.join("settings.tsv");
        let bar = dir.0.join("quickbar.tsv");
        fs::write(
            &engine,
            "volumeBGM=3\n muteBGM =1\nvolumeBGM=7\nmuteSE=1\nmessageSpeedRead=23\nfutureOption=99",
        )
        .unwrap();
        fs::write(&bar, "side=left\ny=0.37\nenabled=0\n").unwrap();
        let json = r#"{"bgmVolume":42,"quickBar":true,"futureField":"ignore"}"#;
        assert_eq!(apply(&dir.0, json, ""), "auto");
        assert_eq!(apply(&dir.0, json, ""), "auto");
        assert_eq!(
            fs::read_to_string(engine).unwrap(),
            "muteSE=1\nmessageSpeedRead=23\nfutureOption=99\nvolumeBGM=42\nmuteBGM=0\n"
        );
        assert_eq!(
            fs::read_to_string(bar).unwrap(),
            "side=left\ny=0.37\nenabled=1\n"
        );
    }

    #[test]
    fn invalid_settings_are_ignored_individually() {
        let dir = SaveDir::new("invalid");
        let engine = dir.0.join("settings.tsv");
        let json = r#"{"gameLanguage":"fr","textSpeed":50.5,"readTextSpeed":false,"autoSpeed":1.0,
            "bgmVolume":"17","voiceVolume":1e30,"seVolume":50,"stopVoiceOnAdvance":1,
            "screenEffects":null,"spriteAnimation":"true","quickBar":[]}"#;
        assert_eq!(apply(&dir.0, json, ""), "auto");
        assert_eq!(
            fs::read_to_string(&engine).unwrap(),
            "volumeSE=50\nmuteSE=0\n"
        );
        for malformed in ["", "[]", "null", "{", "{\"quickBar\":false} trailing"] {
            assert_eq!(apply(&dir.0, malformed, ""), "auto");
            assert_eq!(
                fs::read_to_string(&engine).unwrap(),
                "volumeSE=50\nmuteSE=0\n"
            );
        }
        assert!(!dir.0.join("quickbar.tsv").exists());
    }

    #[test]
    fn out_of_range_integers_are_clamped() {
        let dir = SaveDir::new("clamped");
        let json = r#"{"textSpeed":101,"readTextSpeed":-1,"autoSpeed":-9223372036854775808,
            "bgmVolume":18446744073709551615,"voiceVolume":-5,"seVolume":1000}"#;
        apply(&dir.0, json, "");
        let actual = Settings::load(&dir.0.join("settings.tsv"));
        assert_eq!(
            (
                actual.message_speed_tbr,
                actual.message_speed_read,
                actual.message_speed_autoplay
            ),
            (0, 100, 100)
        );
        assert_eq!(
            (actual.volume_bgm, actual.volume_voice, actual.volume_se),
            (100, 0, 100)
        );
    }

    #[test]
    fn unwritable_settings_do_not_block_the_launch() {
        let dir = SaveDir::new("unwritable");
        fs::create_dir(dir.0.join("settings.tsv")).unwrap();
        let json = r#"{"gameLanguage":"ja","textSpeed":10,"quickBar":false}"#;
        assert_eq!(apply(&dir.0, json, ""), "ja");
        assert_eq!(
            fs::read_to_string(dir.0.join("quickbar.tsv")).unwrap(),
            "enabled=0\n"
        );
    }

    #[test]
    fn legacy_language_does_not_write_settings() {
        let dir = SaveDir::new("legacy");
        assert_eq!(apply(&dir.0, "{}", "ja"), "ja");
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
    }
}
