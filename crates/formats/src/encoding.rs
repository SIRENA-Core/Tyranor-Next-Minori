pub fn cp932_to_string(bytes: &[u8]) -> String {
    let (cow, had_errors) = encoding_rs::SHIFT_JIS.decode_without_bom_handling(bytes);
    if had_errors {
        log::warn!(
            "cp932 decode errors in {:02x?} (first 16 bytes)", & bytes.iter().take(16)
            .collect::< Vec < _ >> ()
        );
    }
    cow.into_owned()
}
/// Decode bytes as CP932 first; if CP932 reports invalid sequences, fall back
/// to strict GBK so Chinese translation filenames or full-width command tokens
/// saved in GBK decode cleanly without corrupting valid CP932 Japanese text.
pub fn cp932_or_gbk_to_string(bytes: &[u8]) -> String {
    let (cow, had_errors) = encoding_rs::SHIFT_JIS.decode_without_bom_handling(bytes);
    if !had_errors {
        return cow.into_owned();
    }
    let (gbk_cow, gbk_errors) = encoding_rs::GBK.decode_without_bom_handling(bytes);
    if !gbk_errors {
        return gbk_cow.into_owned();
    }
    log::warn!(
        "cp932/gbk decode errors in {:02x?} (first 16 bytes)",
        &bytes.iter().take(16).collect::<Vec<_>>()
    );
    cow.into_owned()
}
pub fn string_to_cp932(s: &str) -> Vec<u8> {
    let (cow, _, had_errors) = encoding_rs::SHIFT_JIS.encode(s);
    if had_errors {
        log::warn!("cp932 encode errors in {s:?}");
    }
    cow.into_owned()
}
pub fn string_to_cp932_strict(s: &str) -> Option<Vec<u8>> {
    let (cow, _, had_errors) = encoding_rs::SHIFT_JIS.encode(s);
    (!had_errors).then(|| cow.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cp932_or_gbk_preserves_valid_cp932_and_recovers_gbk() {
        let (jp, _, err) = encoding_rs::SHIFT_JIS.encode("日本語ファイル.png");
        assert!(!err);
        assert_eq!(cp932_or_gbk_to_string(&jp), "日本語ファイル.png");

        // GBK "模板.psd" (found in translated PAZ archives)
        let gbk_psd = [0xc4, 0xa3, 0xb0, 0xe5, b'.', b'p', b's', b'd'];
        assert_eq!(cp932_or_gbk_to_string(&gbk_psd), "模板.psd");

        // GBK full-width 'ｍ' (0xA3 0xED) in a stage command line
        let mut stage_line = b"@stage * sayo_bg0030".to_vec();
        stage_line.extend_from_slice(&[0xa3, 0xed]);
        stage_line.extend_from_slice(b"52_01.png 0 0");
        assert_eq!(
            cp932_or_gbk_to_string(&stage_line),
            "@stage * sayo_bg0030ｍ52_01.png 0 0"
        );
    }
}
