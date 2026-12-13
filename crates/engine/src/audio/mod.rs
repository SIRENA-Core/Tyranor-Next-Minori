#[cfg(not(target_arch = "wasm32"))]
pub mod cpal_backend;
pub mod mixer;
pub use mixer::MovieAudioStream;
/// SE channels are addressed by a zero based index; channel `n` is `SE_CHANNEL_NAMES[n]`.
pub use eden_formats::script::{MAX_SE_CHANNELS, SE_CHANNEL_NAMES};
pub type FadeTicks = Option<i64>;
#[derive(Clone, Copy, Debug)]
pub enum AuxChannel {
    Ui,
    TestBgm,
    TestVoice,
    TestSe,
}
pub fn parse_vol_pan(name: &str, base: i64) -> (String, i64, i32) {
    let (vol, pan) = (base, 0i32);
    let Some(lb) = name.rfind('[') else {
        return (name.to_string(), vol, pan);
    };
    let stripped = name[..lb].to_string();
    let Some(rel) = name[lb + 1..].find(']') else {
        return (stripped, vol, pan);
    };
    let inner = &name[lb + 1..lb + 1 + rel];
    let (v_str, p_str) = match inner.split_once(',') {
        Some((v, p)) => (v, Some(p)),
        None => (inner, None),
    };
    let v = scan_int_prefix(v_str).unwrap_or(100).clamp(0, 100);
    let p = p_str.and_then(scan_int_prefix).unwrap_or(0).clamp(-100, 100);
    (stripped, base * v / 100, p as i32)
}
fn scan_int_prefix(s: &str) -> Option<i64> {
    let s = s.trim_start();
    let bytes = s.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let digits_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits_start {
        return None;
    }
    s[..i].parse().ok()
}
pub trait AudioBackend {
    fn set_paused(&mut self, _paused: bool) {}
    fn tick(&mut self) {}
    fn play_bgm(
        &mut self,
        name: &str,
        volume: i64,
        pan: i32,
        looping: bool,
        fade_in: FadeTicks,
        fade_out: FadeTicks,
        muted: bool,
    );
    fn stop_bgm(&mut self, fade: FadeTicks);
    fn play_bgm2(
        &mut self, _name: &str, _volume: i64, _pan: i32,
        _fade_in: FadeTicks, _fade_out: FadeTicks, _muted: bool,
    ) {
        log::warn!("当前音频后端不支持第二路 BGM");
    }
    fn stop_bgm2(&mut self, _fade: FadeTicks) {}
    fn play_se(
        &mut self,
        name: &str,
        volume: i64,
        pan: i32,
        channel: usize,
        looping: bool,
        fade_in: FadeTicks,
        fade_out: FadeTicks,
        muted: bool,
    );
    fn stop_se(&mut self, channel: usize, fade: FadeTicks);
    fn play_voice(&mut self, name: &str, volume: i64, pan: i32);
    fn stop_voice(&mut self);
    fn play_aux(&mut self, name: &str, volume: i64, channel: AuxChannel);
    fn stop_all(&mut self);
    fn start_movie_audio(&mut self, stream: MovieAudioStream, volume: i64) -> bool;
    fn stop_movie_audio(&mut self);
    /// 播放 `.movie2` 的独立音轨（一次、不循环），返回是否已开始。
    fn play_movie_track(&mut self, name: &str, _volume: i64) -> bool {
        log::warn!("当前音频后端不支持影片独立音轨：{name}");
        false
    }
    fn stop_movie_track(&mut self) {}
    fn bgm_elapsed_secs(&self) -> Option<f32>;
    fn bgm_playing(&self) -> bool;
    fn voice_playing(&self) -> bool;
    fn voice_level(&self) -> f32;
    /// 返回最新语音分块序号与 16-bit PCM 平均绝对振幅（`0..=32768`），与原程序 `CSoundClip` 一致。
    /// 未提供分块统计的后端返回 `None`，由引擎回退到 `voice_level()` 定时采样。
    fn voice_lip_sample(&self) -> Option<(u64, u32)> {
        None
    }
    fn spectrum(&self, out: &mut [f32]);
}
#[derive(Default)]
pub struct NullAudio {
    pub last_bgm: Option<String>,
    pub last_bgm2: Option<String>,
    pub last_se: [Option<String>; MAX_SE_CHANNELS],
    pub last_voice: Option<String>,
    pub last_movie_track: Option<String>,
}
impl AudioBackend for NullAudio {
    fn play_bgm(
        &mut self,
        name: &str,
        _volume: i64,
        _pan: i32,
        _looping: bool,
        _fade_in: FadeTicks,
        _fade_out: FadeTicks,
        _muted: bool,
    ) {
        log::debug!("bgm(muted): {name}");
        self.last_bgm = Some(name.to_string());
    }
    fn stop_bgm(&mut self, _fade: FadeTicks) {
        self.last_bgm = None;
    }
    fn play_bgm2(
        &mut self, name: &str, _volume: i64, _pan: i32,
        _fade_in: FadeTicks, _fade_out: FadeTicks, _muted: bool,
    ) {
        self.last_bgm2 = Some(name.to_owned());
    }
    fn stop_bgm2(&mut self, _fade: FadeTicks) {
        self.last_bgm2 = None;
    }
    fn play_se(
        &mut self,
        name: &str,
        _volume: i64,
        _pan: i32,
        channel: usize,
        _looping: bool,
        _fade_in: FadeTicks,
        _fade_out: FadeTicks,
        _muted: bool,
    ) {
        let Some(slot) = self.last_se.get_mut(channel) else {
            log::warn!("SE 通道越界: {channel}（上限 {MAX_SE_CHANNELS}）");
            return;
        };
        log::debug!("se{}(muted): {name}", channel + 1);
        *slot = Some(name.to_string());
    }
    fn stop_se(&mut self, channel: usize, _fade: FadeTicks) {
        let Some(slot) = self.last_se.get_mut(channel) else {
            log::warn!("SE 通道越界: {channel}（上限 {MAX_SE_CHANNELS}）");
            return;
        };
        *slot = None;
    }
    fn play_voice(&mut self, name: &str, _volume: i64, _pan: i32) {
        log::debug!("voice(muted): {name}");
        self.last_voice = Some(name.to_string());
    }
    fn stop_voice(&mut self) {
        self.last_voice = None;
    }
    fn play_aux(&mut self, name: &str, _volume: i64, _channel: AuxChannel) {
        log::debug!("aux(muted): {name}");
    }
    fn stop_all(&mut self) {
        self.last_bgm = None;
        self.last_bgm2 = None;
        self.last_se = Default::default();
        self.last_voice = None;
        self.last_movie_track = None;
    }
    fn start_movie_audio(&mut self, stream: MovieAudioStream, _volume: i64) -> bool {
        stream.discard();
        false
    }
    fn stop_movie_audio(&mut self) {}
    fn play_movie_track(&mut self, name: &str, _volume: i64) -> bool {
        self.last_movie_track = Some(name.to_owned());
        true
    }
    fn stop_movie_track(&mut self) {
        self.last_movie_track = None;
    }
    fn bgm_elapsed_secs(&self) -> Option<f32> {
        None
    }
    fn bgm_playing(&self) -> bool {
        false
    }
    fn voice_playing(&self) -> bool {
        false
    }
    fn voice_level(&self) -> f32 {
        0.0
    }
    fn spectrum(&self, out: &mut [f32]) {
        out.fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(audio: &mut NullAudio, channel: usize, name: &str) {
        audio.play_se(name, 100, 0, channel, false, None, None, false);
    }
    #[test]
    fn null_audio_keeps_se_channels_independent() {
        let mut audio = NullAudio::default();
        play(&mut audio, 0, "synthetic_se_a.ogg");
        play(&mut audio, 1, "synthetic_se_b.ogg");
        play(&mut audio, 2, "synthetic_se_c.ogg");
        assert_eq!(audio.last_se[0].as_deref(), Some("synthetic_se_a.ogg"));
        assert_eq!(audio.last_se[1].as_deref(), Some("synthetic_se_b.ogg"));
        assert_eq!(audio.last_se[2].as_deref(), Some("synthetic_se_c.ogg"));
        assert!(audio.last_se[3..].iter().all(Option::is_none));
        audio.stop_se(1, None);
        assert!(audio.last_se[1].is_none());
        assert_eq!(audio.last_se[0].as_deref(), Some("synthetic_se_a.ogg"));
        assert_eq!(audio.last_se[2].as_deref(), Some("synthetic_se_c.ogg"));
        audio.stop_se(0, None);
        audio.stop_se(2, None);
        assert!(audio.last_se.iter().all(Option::is_none));
    }
    #[test]
    fn null_audio_ignores_channels_past_the_table() {
        let mut audio = NullAudio::default();
        play(&mut audio, 0, "synthetic_kept.ogg");
        play(&mut audio, MAX_SE_CHANNELS, "synthetic_out_of_range.ogg");
        play(&mut audio, usize::MAX, "synthetic_out_of_range.ogg");
        assert_eq!(audio.last_se[0].as_deref(), Some("synthetic_kept.ogg"));
        assert!(!audio
            .last_se
            .iter()
            .any(|slot| slot.as_deref() == Some("synthetic_out_of_range.ogg")));
        audio.stop_se(MAX_SE_CHANNELS, None);
        audio.stop_se(usize::MAX, None);
        assert_eq!(audio.last_se[0].as_deref(), Some("synthetic_kept.ogg"));
        audio.stop_all();
        assert!(audio.last_se.iter().all(Option::is_none));
    }
}

