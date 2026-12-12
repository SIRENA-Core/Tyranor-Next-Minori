//! Operand parser for the native `.stage` command (Musica runtime).
//!
//! Algorithm reference: Project-Shinkirou/ShinkiEMU, commit 94f5a10,
//! `Source/Families/shinki-emu-musica/src/runtime/stage.rs` (`execute_stage` operand
//! parsing, `parse_foreground_spec`, `scan_int`), MIT licensed. Only the parser is
//! ported: no runtime state, no transition, no scene validation beyond the operand
//! grammar, and no game-specific names, coordinates or title rules.
//!
//! The operand list is
//! `foreground [reference-x reference-y] background-x-token background-y background-x
//! (stand-resource stand-spec)*`, where the background triple starts at `bg`, the
//! optional reference pair is recognised exactly as the native code does, and each
//! stand spec is `pos[,offs]`. Resource names stay plain file names here: the native
//! `musica:/bg/...` URI is built by the consumer, not by this parser.
use serde::{Deserialize, Serialize};

/// A resource name longer than this is refused instead of being carried around.
const MAX_RESOURCE_LEN: usize = 255;
/// The native parser accepts 4..=26 operands after the optional trailing empty field.
const MIN_TOKENS: usize = 4;
const MAX_TOKENS: usize = 26;
/// The native stage state rejects more stands than this.
const MAX_STANDS: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NativeStage {
    pub foreground: ForegroundLayers,
    pub reference_position: Option<[i32; 2]>,
    pub background: Option<StageLayer>,
    pub stands: Vec<StandLayer>,
}

/// Composite foreground: `prefix:main,second,third+plus`, each `*` or empty hidden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForegroundLayers {
    pub main: Option<String>,
    pub second: Option<String>,
    pub third: Option<String>,
    pub plus: Option<String>,
    pub prefix: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StageLayer {
    pub resource: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StandLayer {
    pub resource: String,
    pub position: i32,
    pub resource_parameter: i32,
    /// 立绘名后缀 `:[H,S,V]overlay.png` 给这一张立绘单独指定的 HSV 与覆盖图。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<StandFilter>,
}

/// 单张立绘的滤镜覆盖值（ef - the latter tale 0x423820 附近）。原程序用最后一个 `:` 拆开
/// 文件名和后缀：后缀为空保持全局值；以 `[` 开头时 `[H,S,V]` 覆盖全局 HSV，`]` 之后是
/// 覆盖图名（为空就不套覆盖图）；不以 `[` 开头时只清掉覆盖图。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StandFilter {
    /// `None` 沿用 `.HSVfilter` 的立绘值。
    pub hsv: Option<[i32; 3]>,
    /// `None` 沿用 `.overlay` 的立绘值，`Some("")` 表示不套覆盖图。
    pub overlay: Option<String>,
}

/// Parses the operands of one native stage command.
///
/// Native scripts may end the operand list with one empty field; it is removed before
/// the length check, and a second empty field or an empty first field is an error.
pub fn parse(tokens: &[String]) -> anyhow::Result<NativeStage> {
    let tokens = if tokens.last().is_some_and(String::is_empty) {
        &tokens[..tokens.len() - 1]
    } else {
        tokens
    };
    if !(MIN_TOKENS..=MAX_TOKENS).contains(&tokens.len())
        || tokens.last().is_some_and(String::is_empty)
    {
        anyhow::bail!("stage 参数个数 {} 非法（应为 4..=26）", tokens.len());
    }
    let foreground = parse_foreground(&tokens[0])?;
    let mut cursor = 1;
    // Native reference coordinates: both tokens must be dot-free and carry a leading
    // decimal integer (`sscanf("%d")` semantics); otherwise the pair is background.
    let reference_position = if tokens.len() >= 6
        && !tokens[1].contains('.')
        && !tokens[2].contains('.')
    {
        match (scan_int(&tokens[1]), scan_int(&tokens[2])) {
            (Some(x), Some(y)) => {
                cursor = 3;
                Some([x, y])
            }
            _ => None,
        }
    } else {
        None
    };
    if cursor + 3 > tokens.len() || (tokens.len() - cursor - 3) % 2 != 0 {
        anyhow::bail!("stage 参数不是背景三字段加站位数对的布局");
    }
    let x = scan_int(&tokens[cursor + 1]).unwrap_or(0);
    let y = scan_int(&tokens[cursor + 2]).unwrap_or(0);
    let background = resource(&tokens[cursor])?.map(|resource| StageLayer { resource, x, y });
    cursor += 3;
    let mut stands = Vec::new();
    while cursor < tokens.len() {
        if tokens[cursor] == "*" && tokens.get(cursor + 1).is_some_and(|spec| spec == "0") {
            cursor += 2;
            continue;
        }
        let (stand_name, filter) = split_stand_filter(&tokens[cursor])?;
        let resource = resource(stand_name)?
            .ok_or_else(|| anyhow::anyhow!("stage 站位 {cursor} 缺少资源名"))?;
        let spec = tokens
            .get(cursor + 1)
            .ok_or_else(|| anyhow::anyhow!("stage 站位 {cursor} 缺少位置参数"))?;
        // Native stand spec is `pos[,offs]`, each half a leading-integer scan.
        let mut parts = spec.split(',');
        let position = scan_int(parts.next().unwrap_or_default()).unwrap_or(0);
        let resource_parameter = parts
            .next()
            .map(|value| scan_int(value).unwrap_or(0))
            .unwrap_or(0);
        if parts.next().is_some() {
            anyhow::bail!("stage 站位 {cursor} 的位置参数超过两段");
        }
        stands.push(StandLayer {
            resource,
            position,
            resource_parameter,
            filter,
        });
        cursor += 2;
    }
    if stands.len() > MAX_STANDS {
        anyhow::bail!("stage 站位数 {} 超过 {MAX_STANDS}", stands.len());
    }
    Ok(NativeStage {
        foreground,
        reference_position,
        background,
        stands,
    })
}

/// Native composite foreground grammar: the operand splits on `:` into the prefix
/// layer and a slot list; the slot list splits on `+` (the tail becomes `plus`) and
/// then on up to two `,` (main, second, third). `*` and empty fragments hide a layer.
fn parse_foreground(spec: &str) -> anyhow::Result<ForegroundLayers> {
    let (prefix, rest) = match spec.split_once(':') {
        Some((head, tail)) => (Some(head), tail),
        None => (None, spec),
    };
    let (main_part, plus) = match rest.split_once('+') {
        Some((head, tail)) => (head, Some(tail)),
        None => (rest, None),
    };
    let mut commas = main_part.splitn(3, ',');
    let main = commas.next();
    let second = commas.next();
    let third = commas.next();
    Ok(ForegroundLayers {
        main: resource(main.unwrap_or(""))?,
        second: resource(second.unwrap_or(""))?,
        third: resource(third.unwrap_or(""))?,
        plus: resource(plus.unwrap_or(""))?,
        prefix: resource(prefix.unwrap_or(""))?,
    })
}

/// Splits `name.png:[H,S,V]overlay.png` at the last `:`; names without `:` carry no filter.
fn split_stand_filter(token: &str) -> anyhow::Result<(&str, Option<StandFilter>)> {
    let Some((name, suffix)) = token.rsplit_once(':') else {
        return Ok((token, None));
    };
    if suffix.is_empty() {
        return Ok((name, None));
    }
    let Some(inner) = suffix.strip_prefix('[') else {
        return Ok((name, Some(StandFilter { hsv: None, overlay: Some(String::new()) })));
    };
    let (values, overlay) = inner
        .split_once(']')
        .ok_or_else(|| anyhow::anyhow!("stage 立绘滤镜缺少 `]`：{token:?}"))?;
    let mut hsv = [0i32; 3];
    for (slot, part) in hsv.iter_mut().zip(values.split(',')) {
        *slot = scan_int(part.trim()).unwrap_or(0);
    }
    let overlay = resource(overlay)?.unwrap_or_default();
    Ok((name, Some(StandFilter { hsv: Some(hsv), overlay: Some(overlay) })))
}

/// Native numeric scan (`sscanf("%d")`): optional sign then decimal digits from the
/// start of the token; anything else fails.
fn scan_int(value: &str) -> Option<i32> {
    let bytes = value.as_bytes();
    let mut index = 0;
    if index < bytes.len() && (bytes[index] == b'-' || bytes[index] == b'+') {
        index += 1;
    }
    let digits = bytes[index..]
        .iter()
        .position(|byte| !byte.is_ascii_digit())
        .unwrap_or(bytes.len() - index);
    if digits == 0 {
        return None;
    }
    value[..index + digits].parse().ok()
}

/// `*` and the empty field hide a layer; anything else must be a safe relative
/// resource path (flat file name or relative subdirectory such as `scroll\bg_f.png`).
fn resource(name: &str) -> anyhow::Result<Option<String>> {
    if name.is_empty() || name == "*" {
        return Ok(None);
    }
    if name.len() > MAX_RESOURCE_LEN {
        anyhow::bail!("stage 资源名过长（{} 字节，上限 {MAX_RESOURCE_LEN}）", name.len());
    }
    if name.contains(':')
        || name.contains('\0')
        || name.starts_with(['/', '\\'])
        || name.ends_with(['/', '\\'])
    {
        anyhow::bail!("stage 资源名不是安全的相对路径：{name:?}");
    }
    for segment in name.split(['/', '\\']) {
        if segment.is_empty() || segment == "." || segment == ".." {
            anyhow::bail!("stage 资源名包含非法路径段：{name:?}");
        }
    }
    Ok(Some(name.to_owned()))
}

#[cfg(test)]
mod tests {
    //! Synthetic operands only: no game resource name, position or title is used.
    use super::*;

    fn tokens(list: &[&str]) -> Vec<String> {
        list.iter().map(|token| (*token).to_owned()).collect()
    }

    fn parsed(list: &[&str]) -> NativeStage {
        parse(&tokens(list)).expect("operands should parse")
    }

    #[test]
    fn parses_a_minimal_four_token_command() {
        let stage = parsed(&["synthetic_fg.png", "synthetic_bg.png", "12", "34"]);
        assert_eq!(stage.foreground.main.as_deref(), Some("synthetic_fg.png"));
        assert_eq!(stage.foreground.second, None);
        assert_eq!(stage.foreground.third, None);
        assert_eq!(stage.foreground.plus, None);
        assert_eq!(stage.foreground.prefix, None);
        assert_eq!(stage.reference_position, None);
        assert_eq!(
            stage.background,
            Some(StageLayer {
                resource: "synthetic_bg.png".to_owned(),
                x: 12,
                y: 34
            })
        );
        assert!(stage.stands.is_empty());
    }

    #[test]
    fn parses_six_eight_and_ten_token_commands() {
        let one = parsed(&[
            "synthetic_fg.png", "synthetic_bg.png", "0", "0", "synthetic_st_a.png", "3",
        ]);
        assert_eq!(one.stands.len(), 1);
        assert_eq!(
            one.stands[0],
            StandLayer {
                resource: "synthetic_st_a.png".to_owned(),
                position: 3,
                resource_parameter: 0,
                filter: None,
            }
        );
        let two = parsed(&[
            "synthetic_fg.png", "synthetic_bg.png", "0", "0", "synthetic_st_a.png", "3",
            "synthetic_st_b.png", "5,2",
        ]);
        assert_eq!(two.stands.len(), 2);
        assert_eq!(two.stands[1].position, 5);
        assert_eq!(two.stands[1].resource_parameter, 2);
        let three = parsed(&[
            "synthetic_fg.png", "synthetic_bg.png", "0", "0", "synthetic_st_a.png", "-1",
            "synthetic_st_b.png", "2", "synthetic_st_c.png", "7,9",
        ]);
        assert_eq!(three.stands.len(), 3);
        assert_eq!(three.stands[0].position, -1);
        assert_eq!(three.stands[2].position, 7);
        assert_eq!(three.stands[2].resource_parameter, 9);
    }

    #[test]
    fn parses_composite_foreground_layers() {
        let stage = parsed(&[
            "synthetic_prefix:synthetic_main,synthetic_second,synthetic_third+synthetic_plus",
            "synthetic_bg.png",
            "0",
            "0",
        ]);
        assert_eq!(stage.foreground.prefix.as_deref(), Some("synthetic_prefix"));
        assert_eq!(stage.foreground.main.as_deref(), Some("synthetic_main"));
        assert_eq!(stage.foreground.second.as_deref(), Some("synthetic_second"));
        assert_eq!(stage.foreground.third.as_deref(), Some("synthetic_third"));
        assert_eq!(stage.foreground.plus.as_deref(), Some("synthetic_plus"));
        let hidden = parsed(&["*:synthetic_main,+synthetic_plus", "synthetic_bg.png", "0", "0"]);
        assert_eq!(hidden.foreground.prefix, None);
        assert_eq!(hidden.foreground.main.as_deref(), Some("synthetic_main"));
        assert_eq!(hidden.foreground.second, None);
        assert_eq!(hidden.foreground.third, None);
        assert_eq!(hidden.foreground.plus.as_deref(), Some("synthetic_plus"));
    }

    #[test]
    fn parses_the_optional_reference_pair_like_the_native_code() {
        let stage = parsed(&[
            "synthetic_fg.png", "10", "20", "synthetic_bg.png", "1", "2",
        ]);
        assert_eq!(stage.reference_position, Some([10, 20]));
        let background = stage.background.as_ref().expect("background");
        assert_eq!(background.resource, "synthetic_bg.png");
        assert_eq!(background.x, 1);
        assert!(stage.stands.is_empty());
        // A dot in either candidate token keeps the pair out of the reference slot, so
        // the counts stay on the background fields.
        let dotted = parsed(&[
            "synthetic_fg.png", "10.5", "20", "synthetic_bg.png", "1", "2",
        ]);
        assert_eq!(dotted.reference_position, None);
        assert_eq!(dotted.background.as_ref().expect("background").resource, "10.5");
        // A token without a leading integer also disables the reference pair.
        let text = parsed(&["synthetic_fg.png", "10", "x", "synthetic_bg.png", "1", "2"]);
        assert_eq!(text.reference_position, None);
        assert_eq!(text.background.as_ref().expect("background").resource, "10");
        // Negative and signed reference coordinates are native integers.
        let signed = parsed(&["synthetic_fg.png", "-7", "+8", "synthetic_bg.png", "0", "0"]);
        assert_eq!(signed.reference_position, Some([-7, 8]));
    }

    #[test]
    fn reads_leading_integers_and_defaults_them_to_zero() {
        assert_eq!(scan_int("12"), Some(12));
        assert_eq!(scan_int("-3"), Some(-3));
        assert_eq!(scan_int("+7"), Some(7));
        assert_eq!(scan_int("12tail"), Some(12));
        assert_eq!(scan_int("12.5"), Some(12));
        assert_eq!(scan_int(""), None);
        assert_eq!(scan_int("-"), None);
        assert_eq!(scan_int("abc"), None);
        assert_eq!(scan_int(" 12"), None);
        assert_eq!(scan_int("99999999999999"), None);
        let stage = parsed(&["synthetic_fg.png", "synthetic_bg.png", "x", "3tail"]);
        let background = stage.background.expect("background");
        assert_eq!(background.x, 0);
        assert_eq!(background.y, 3);
        let stand = parsed(&[
            "synthetic_fg.png", "synthetic_bg.png", "0", "0", "synthetic_st.png", "x,4tail",
        ]);
        assert_eq!(stand.stands[0].position, 0);
        assert_eq!(stand.stands[0].resource_parameter, 4);
    }

    #[test]
    fn strips_one_trailing_empty_field_and_rejects_the_rest() {
        assert!(parse(&tokens(&["synthetic_fg.png", "synthetic_bg.png", "0", "0", ""])).is_ok());
        assert!(parse(&tokens(&[
            "synthetic_fg.png",
            "synthetic_bg.png",
            "0",
            "0",
            "synthetic_st.png",
            "1",
            ""
        ]))
        .is_ok());
        assert!(parse(&tokens(&["synthetic_fg.png", "synthetic_bg.png", "0", ""])).is_err());
        assert!(parse(&tokens(&["", "synthetic_bg.png", "0", "0"])).is_ok());
    }

    #[test]
    fn rejects_truncated_and_misaligned_operands() {
        assert!(parse(&tokens(&[])).is_err());
        assert!(parse(&tokens(&["synthetic_fg.png", "synthetic_bg.png", "0"])).is_err());
        assert!(parse(&tokens(&[
            "synthetic_fg.png",
            "synthetic_bg.png",
            "0",
            "0",
            "synthetic_st.png"
        ]))
        .is_err());
        assert!(parse(&tokens(&[
            "synthetic_fg.png",
            "synthetic_bg.png",
            "0",
            "0",
            "synthetic_st.png",
            "1",
            "synthetic_st_b.png"
        ]))
        .is_err());
        assert!(parse(&tokens(&[
            "synthetic_fg.png",
            "synthetic_bg.png",
            "0",
            "0",
            "synthetic_st.png",
            "1,2,3"
        ]))
        .is_err());
        let mut many = vec!["synthetic_fg.png", "synthetic_bg.png", "0", "0"];
        for _ in 0..12 {
            many.push("synthetic_st.png");
            many.push("1");
        }
        assert!(parse(&tokens(&many)).is_err());
        let mut longest = vec!["synthetic_fg.png", "synthetic_bg.png", "0", "0"];
        for _ in 0..11 {
            longest.push("synthetic_st.png");
            longest.push("1");
        }
        assert_eq!(longest.len(), 26);
        assert!(parse(&tokens(&longest)).is_err());
    }

    #[test]
    fn parses_per_stand_hsv_and_overlay_suffix() {
        let stage = parsed(&[
            "*", "synthetic_bg.png", "0", "0",
            "synthetic_st_a.png:[1,-2,3]synthetic_or.png", "2",
            "synthetic_st_b.png:[0,0,0]", "4",
            "synthetic_st_c.png:x", "6",
            "synthetic_st_d.png:", "8",
        ]);
        assert_eq!(stage.stands[0].resource, "synthetic_st_a.png");
        assert_eq!(
            stage.stands[0].filter,
            Some(StandFilter { hsv: Some([1, -2, 3]), overlay: Some("synthetic_or.png".into()) })
        );
        assert_eq!(stage.stands[1].filter, Some(StandFilter { hsv: Some([0, 0, 0]), overlay: Some(String::new()) }));
        assert_eq!(stage.stands[2].filter, Some(StandFilter { hsv: None, overlay: Some(String::new()) }));
        assert_eq!(stage.stands[3].resource, "synthetic_st_d.png");
        assert_eq!(stage.stands[3].filter, None);
        // 覆盖图名同样只能是平面文件名。
        assert!(parse(&tokens(&["*", "synthetic_bg.png", "0", "0", "st.png:[0,0,0]../x.png", "1"])).is_err());
    }

    #[test]
    fn hides_hidden_layers_and_rejects_unsafe_resource_names() {
        let hidden = parsed(&["*", "*", "0", "0"]);
        assert_eq!(hidden.foreground.main, None);
        assert_eq!(hidden.background, None);
        // A stand always needs a real resource.
        assert!(parse(&tokens(&[
            "synthetic_fg.png",
            "synthetic_bg.png",
            "0",
            "0",
            "*",
            "1"
        ]))
        .is_err());
        // 相对子目录路径允许（如 scroll\bg_f.png），绝对路径和穿越仍拒绝。
        let sub = parsed(&[
            "*",
            "scroll\\synthetic_f.png",
            "0",
            "0",
            "scroll\\synthetic_n.png",
            "0",
        ]);
        assert_eq!(sub.background.as_ref().unwrap().resource, "scroll\\synthetic_f.png");
        assert_eq!(sub.stands.len(), 1);
        assert_eq!(sub.stands[0].resource, "scroll\\synthetic_n.png");
        assert_eq!(sub.stands[0].position, 0);
        for unsafe_name in [
            "../synthetic.png",
            "a\\..\\synthetic.png",
            "/synthetic/name.png",
            "\\synthetic\\name.png",
            "synthetic\\name.png\\",
            "synthetic//name.png",
            "c:synthetic.png",
            "synthetic\0.png",
            "..",
            ".",
        ] {
            let operands = vec![
                "synthetic_fg.png".to_owned(),
                unsafe_name.to_owned(),
                "0".to_owned(),
                "0".to_owned(),
            ];
            assert!(parse(&operands).is_err(), "{unsafe_name:?} must be rejected");
        }
        let long = "a".repeat(MAX_RESOURCE_LEN + 1);
        assert!(parse(&tokens(&["synthetic_fg.png", long.as_str(), "0", "0"])).is_err());
        let longest = "a".repeat(MAX_RESOURCE_LEN);
        assert!(parse(&tokens(&["synthetic_fg.png", longest.as_str(), "0", "0"])).is_ok());
    }
}
