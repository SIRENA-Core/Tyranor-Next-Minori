use super::mixer::{
    self, LoaderCmd, MixerShared, ResampBank, SlotKind, AUX_RESERVED, AUX_TEST_BGM,
    AUX_TEST_SE, AUX_TEST_VOICE, AUX_UI, SLOTS,
};
use super::{AudioBackend, AuxChannel, FadeTicks, MovieAudioStream, MAX_SE_CHANNELS};
use crate::vfs::Vfs;
#[cfg(feature = "player")]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::sync::Arc;
const ACTIVE_BGM: usize = 0;
const ACTIVE_VOICE: usize = 1;
/// SE channels start after BGM and the voice line: SE channel `n` is `SE_BASE + n`.
const SE_BASE: usize = 2;
const ACTIVE_BGM2: usize = SE_BASE + MAX_SE_CHANNELS;
/// `.movie2` 的独立音轨。
const ACTIVE_MOVIE_TRACK: usize = ACTIVE_BGM2 + 1;
const ACTIVE_CHANNELS: usize = ACTIVE_MOVIE_TRACK + 1;
pub struct CpalAudio {
    shared: Arc<MixerShared>,
    tx: Sender<LoaderCmd>,
    #[cfg(feature = "player")]
    _stream: cpal::Stream,
    #[cfg(not(feature = "player"))]
    bank: ResampBank,
    paused: bool,
    vfs: Rc<Vfs>,
    names: RefCell<[Option<String>; SLOTS]>,
    active: RefCell<[Option<usize>; ACTIVE_CHANNELS]>,
    cursor: usize,
}
impl CpalAudio {
    /// 复用原有声道及加载器，由嵌入方拉取 48 kHz 交错双声道 PCM。
    #[cfg(not(feature = "player"))]
    pub fn pull_backend(vfs: Rc<Vfs>) -> std::io::Result<Self> {
        let shared = Arc::new(MixerShared::new(48000));
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = Arc::clone(&shared);
        std::thread::Builder::new().name("eden-audio-loader".into())
            .spawn(move || mixer::loader_loop(rx, worker))?;
        Ok(Self {
            shared, tx, vfs, bank: ResampBank::new(), paused: false,
            names: RefCell::new(std::array::from_fn(|_| None)),
            active: RefCell::new([None; ACTIVE_CHANNELS]),
            cursor: mixer::STREAM_SLOTS - 1,
        })
    }
    #[cfg(not(feature = "player"))]
    pub fn pull(&mut self, frames: &mut [[f32; 2]]) {
        if self.paused { frames.fill([0.0; 2]); }
        else { self.shared.mix(&mut self.bank, frames.as_flattened_mut()); }
    }
    #[cfg(feature = "player")]
    pub fn new(vfs: Rc<Vfs>) -> Option<Self> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported = device
            .supported_output_configs()
            .ok()?
            .filter(|c| c.channels() == 2 && matches!(c.sample_format(), cpal::SampleFormat::F32 | cpal::SampleFormat::I16))
            .max_by_key(|c| (
                c.sample_format() == cpal::SampleFormat::F32,
                c.min_sample_rate().0 <= 48000 && c.max_sample_rate().0 >= 48000,
                c.max_sample_rate().0.min(48000),
            ))?;
        let sample_format = supported.sample_format();
        let config = output_config(supported)?.config();
        let shared = Arc::new(MixerShared::new(config.sample_rate.0));
        let (tx, rx) = std::sync::mpsc::channel::<LoaderCmd>();
        {
            let shared = Arc::clone(&shared);
            std::thread::Builder::new()
                .name("eden-audio-loader".into())
                .spawn(move || mixer::loader_loop(rx, shared))
                .ok()?;
        }
        let err = |e| log::warn!("音频设备错误: {e}");
        let stream = match sample_format {
            cpal::SampleFormat::F32 => {
                let mut bank = ResampBank::new();
                let sh = Arc::clone(&shared);
                device
                    .build_output_stream(
                        &config,
                        move |data: &mut [f32], _| sh.mix(&mut bank, data),
                        err,
                        None,
                    )
                    .ok()?
            }
            cpal::SampleFormat::I16 => {
                let mut bank = ResampBank::new();
                let sh = Arc::clone(&shared);
                device
                    .build_output_stream(
                        &config,
                        move |data: &mut [i16], _| {
                            let mut tmp = vec![0f32; data.len()];
                            sh.mix(&mut bank, &mut tmp);
                            for (d, s) in data.iter_mut().zip(tmp) {
                                *d = (s * 32767.0).clamp(-32768.0, 32767.0) as i16;
                            }
                        },
                        err,
                        None,
                    )
                    .ok()?
            }
            fmt => {
                log::warn!("不支持的输出采样格式 {fmt:?}");
                return None;
            }
        };
        stream.play().ok()?;
        log::info!(
            "音频输出: default @ {}Hz {:?}", config.sample_rate.0, sample_format
        );
        Some(CpalAudio {
            shared,
            tx,
            _stream: stream,
            paused: false,
            vfs,
            names: RefCell::new(std::array::from_fn(|_| None)),
            active: RefCell::new([None; ACTIVE_CHANNELS]),
            cursor: mixer::STREAM_SLOTS - 1,
        })
    }
    fn fetch(&self, group: &'static str, name: &str) -> Option<Vec<u8>> {
        let key = name.to_ascii_lowercase();
        self.vfs
            .read_entry_debug(group, &key)
            .or_else(|| {
                if group == "sys" || key.contains('.') {
                    None
                } else {
                    self.vfs.read_entry_debug(group, &format!("{key}.ogg"))
                }
            })
    }
    fn active_slot(&self, channel: usize) -> Option<usize> {
        self.active.borrow()[channel]
    }
    fn same_active_name(&self, channel: usize, name: &str) -> Option<usize> {
        let slot = self.active_slot(channel)?;
        (self.shared.slot_alive(slot)
            && self.names.borrow()[slot].as_deref() == Some(name))
            .then_some(slot)
    }
    fn stop_active(&mut self, channel: usize, fade: FadeTicks) {
        let Some(slot) = self.active.borrow_mut()[channel].take() else {
            return;
        };
        self.shared.stop_fade(&self.tx, slot, fade);
    }
    fn start_stream(
        &mut self,
        group: &'static str,
        name: &str,
        volume: i64,
        pan: i32,
        looping: bool,
        fade_in: FadeTicks,
        kind: SlotKind,
    ) -> Option<usize> {
        let Some(bytes) = self.fetch(group, name) else {
            log::warn!("音频资源缺失 ({group}): {name}");
            return None;
        };
        let Some(slot) = self.shared.alloc_stream(&mut self.cursor) else {
            log::warn!("音频动态流槽已满: {name}");
            return None;
        };
        self.shared.start(&self.tx, slot, bytes, looping, volume, pan, fade_in, kind);
        self.names.borrow_mut()[slot] = Some(name.to_string());
        Some(slot)
    }
}
#[cfg(feature = "player")]
fn output_config(range: cpal::SupportedStreamConfigRange) -> Option<cpal::SupportedStreamConfig> {
    let rate = 48000u32.clamp(range.min_sample_rate().0, range.max_sample_rate().0);
    range.try_with_sample_rate(cpal::SampleRate(rate))
}

#[cfg(all(test, feature = "player"))]
mod tests {
    #[test]
    fn accepts_fixed_rate_android_devices() {
        for rate in [8000, 44100, 48000] {
            let range = cpal::SupportedStreamConfigRange::new(2, cpal::SampleRate(rate), cpal::SampleRate(rate), cpal::SupportedBufferSize::Unknown, cpal::SampleFormat::F32);
            assert_eq!(super::output_config(range).unwrap().sample_rate().0, rate);
        }
    }
}
impl CpalAudio {
    fn play_bgm_channel(
        &mut self, channel: usize, name: &str, volume: i64, pan: i32, looping: bool,
        fade_in: FadeTicks, fade_out: FadeTicks, muted: bool,
    ) {
        let volume = if muted { 0 } else { volume };
        let fade_in_ms = fade_in.unwrap_or(0);
        if let Some(slot) = self.same_active_name(channel, name) {
            self.shared.ramp_millis(slot, volume, fade_in_ms, false);
            self.shared.set_pan(slot, pan);
            return;
        }
        self.stop_bgm_channel(channel, fade_out);
        if muted {
            return;
        }
        let initial_volume = if fade_in_ms > 0 { 0 } else { volume };
        if let Some(slot) = self.start_stream("bgm", name, initial_volume, pan, looping, None, SlotKind::Bgm) {
            self.shared.ramp_millis(slot, volume, fade_in_ms, false);
            self.active.borrow_mut()[channel] = Some(slot);
        }
    }

    fn stop_bgm_channel(&mut self, channel: usize, fade_ms: FadeTicks) {
        let Some(slot) = self.active.borrow_mut()[channel].take() else { return };
        if let Some(millis) = fade_ms.filter(|n| *n > 0) {
            self.shared.ramp_millis(slot, 0, millis, true);
        } else {
            self.shared.stop(&self.tx, slot);
        }
    }
}
impl AudioBackend for CpalAudio {
    fn set_paused(&mut self, paused: bool) {
        if paused == self.paused { return; }
        #[cfg(not(feature = "player"))]
        { self.paused = paused; }
        #[cfg(feature = "player")]
        {
            let result = if paused {
                self._stream.pause().map_err(|error| error.to_string())
            } else {
                self._stream.play().map_err(|error| error.to_string())
            };
            if let Err(error) = result {
                log::warn!("音频流暂停/恢复失败: {error}");
            } else {
                self.paused = paused;
            }
        }
    }
    fn play_bgm(
        &mut self,
        name: &str,
        volume: i64,
        pan: i32,
        looping: bool,
        fade_in: FadeTicks,
        fade_out: FadeTicks,
        muted: bool,
    ) {
        self.play_bgm_channel(ACTIVE_BGM, name, volume, pan, looping, fade_in, fade_out, muted);
    }
    fn stop_bgm(&mut self, fade: FadeTicks) {
        self.stop_bgm_channel(ACTIVE_BGM, fade);
    }
    fn play_bgm2(
        &mut self, name: &str, volume: i64, pan: i32,
        fade_in: FadeTicks, fade_out: FadeTicks, muted: bool,
    ) {
        self.play_bgm_channel(ACTIVE_BGM2, name, volume, pan, true, fade_in, fade_out, muted);
    }
    fn stop_bgm2(&mut self, fade: FadeTicks) {
        self.stop_bgm_channel(ACTIVE_BGM2, fade);
    }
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
    ) {
        if channel >= MAX_SE_CHANNELS {
            log::warn!("SE 通道越界: {channel}（上限 {MAX_SE_CHANNELS}）");
            return;
        }
        let channel = SE_BASE + channel;
        if looping {
            if let Some(slot) = self.same_active_name(channel, name) {
                self.shared.set_volume(slot, volume);
                self.shared.set_pan(slot, pan);
                return;
            }
        }
        self.stop_active(channel, fade_out);
        if muted {
            return;
        }
        if let Some(slot) = self
            .start_stream("se", name, volume, pan, looping, fade_in, SlotKind::Other)
        {
            self.active.borrow_mut()[channel] = Some(slot);
        }
    }
    fn stop_se(&mut self, channel: usize, fade: FadeTicks) {
        if channel >= MAX_SE_CHANNELS {
            log::warn!("SE 通道越界: {channel}（上限 {MAX_SE_CHANNELS}）");
            return;
        }
        self.stop_active(SE_BASE + channel, fade);
    }
    fn play_voice(&mut self, name: &str, volume: i64, pan: i32) {
        self.stop_active(ACTIVE_VOICE, None);
        if let Some(slot) = self
            .start_stream("voice", name, volume, pan, false, None, SlotKind::Voice)
        {
            self.active.borrow_mut()[ACTIVE_VOICE] = Some(slot);
        }
    }
    fn stop_voice(&mut self) {
        self.stop_active(ACTIVE_VOICE, None);
    }
    fn play_aux(&mut self, name: &str, volume: i64, channel: AuxChannel) {
        let slot = match channel {
            AuxChannel::Ui => AUX_UI,
            AuxChannel::TestBgm => AUX_TEST_BGM,
            AuxChannel::TestVoice => AUX_TEST_VOICE,
            AuxChannel::TestSe => AUX_TEST_SE,
        };
        let Some(bytes) = self.fetch("sys", name) else {
            log::warn!("系统 WAV 缺失: {name}");
            return;
        };
        self.shared.stop(&self.tx, slot);
        self.shared.start(&self.tx, slot, bytes, false, volume, 0, None, SlotKind::Aux);
        self.names.borrow_mut()[slot] = Some(name.to_string());
    }
    fn stop_all(&mut self) {
        self.shared.stop_all(&self.tx);
        *self.names.borrow_mut() = std::array::from_fn(|_| None);
        *self.active.borrow_mut() = [None; ACTIVE_CHANNELS];
    }
    fn start_movie_audio(&mut self, stream: MovieAudioStream, volume: i64) -> bool {
        self.shared.stop(&self.tx, AUX_RESERVED);
        self.shared.attach_external(AUX_RESERVED, &stream, volume);
        true
    }
    fn stop_movie_audio(&mut self) {
        self.shared.stop(&self.tx, AUX_RESERVED);
    }
    fn play_movie_track(&mut self, name: &str, volume: i64) -> bool {
        self.stop_active(ACTIVE_MOVIE_TRACK, None);
        // 样本（ef - the latter tale）的音轨放在 bgm 封包里；找不到再看 se。
        let Some(bytes) = ["bgm", "se"].into_iter().find_map(|group| self.fetch(group, name)) else {
            log::warn!("影片音轨缺失：{name}");
            return false;
        };
        let Some(slot) = self.shared.alloc_stream(&mut self.cursor) else {
            log::warn!("音频动态流槽已满: {name}");
            return false;
        };
        self.shared.start(&self.tx, slot, bytes, false, volume, 0, None, SlotKind::Other);
        self.names.borrow_mut()[slot] = Some(name.to_string());
        self.active.borrow_mut()[ACTIVE_MOVIE_TRACK] = Some(slot);
        true
    }
    fn stop_movie_track(&mut self) {
        self.stop_active(ACTIVE_MOVIE_TRACK, None);
    }
    fn bgm_elapsed_secs(&self) -> Option<f32> {
        let slot = self.active_slot(ACTIVE_BGM)?;
        self.shared.slot_alive(slot).then(|| self.shared.elapsed_secs(slot)).flatten()
    }
    fn bgm_playing(&self) -> bool {
        self.active_slot(ACTIVE_BGM).is_some_and(|slot| self.shared.slot_alive(slot))
    }
    fn voice_playing(&self) -> bool {
        self.active_slot(ACTIVE_VOICE).is_some_and(|slot| self.shared.slot_alive(slot))
    }
    fn voice_level(&self) -> f32 {
        self.shared.voice_level()
    }
    fn voice_lip_sample(&self) -> Option<(u64, u32)> {
        Some(self.shared.voice_lip_sample())
    }
    fn spectrum(&self, out: &mut [f32]) {
        self.shared.spectrum(out)
    }
}
const _: () = assert!(SLOTS == mixer::STREAM_SLOTS + mixer::AUX_SLOTS);
