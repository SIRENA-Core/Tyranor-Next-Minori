//! LibVLC 3.x software decoding with seekable PAZ input and bounded frame/audio
//! buffers. No movie is extracted to storage. Java loads VLC first (JNI_OnLoad).
use crate::{
    audio::{AudioBackend, MovieAudioStream},
    vfs::MovieSource,
    video::{
        MovieColorMatrix, MovieFrame, MoviePixels, MovieStatus, MovieTarget, VideoBackend,
        VideoPlayOptions,
    },
};
use eden_formats::PazArchive;
use libloading::Library;
use std::{
    ffi::{c_char, c_void, CString},
    io::{Read, Seek, SeekFrom},
    ptr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
};
type P = *mut c_void;
type Open = unsafe extern "C" fn(P, *mut P, *mut u64) -> i32;
type ReadCb = unsafe extern "C" fn(P, *mut u8, usize) -> isize;
type SeekCb = unsafe extern "C" fn(P, u64) -> i32;
type Close = unsafe extern "C" fn(P);
type Lock = unsafe extern "C" fn(P, *mut P) -> P;
type Unlock = unsafe extern "C" fn(P, P, *const P);
type Display = unsafe extern "C" fn(P, P);
type Format =
    unsafe extern "C" fn(*mut P, *mut c_char, *mut u32, *mut u32, *mut u32, *mut u32) -> u32;
type AudioPlay = unsafe extern "C" fn(P, *const c_void, u32, i64);
type AudioEvent = unsafe extern "C" fn(P, i64);
struct Api {
    new: unsafe extern "C" fn(i32, *const *const c_char) -> P,
    release: unsafe extern "C" fn(P),
    media: unsafe extern "C" fn(P, Option<Open>, ReadCb, Option<SeekCb>, Option<Close>, P) -> P,
    media_release: unsafe extern "C" fn(P),
    player: unsafe extern "C" fn(P) -> P,
    player_release: unsafe extern "C" fn(P),
    play: unsafe extern "C" fn(P) -> i32,
    stop: unsafe extern "C" fn(P),
    pause: unsafe extern "C" fn(P, i32),
    state: unsafe extern "C" fn(P) -> i32,
    get_time: Option<unsafe extern "C" fn(P) -> i64>,
    video: unsafe extern "C" fn(P, Lock, Option<Unlock>, Option<Display>, P),
    format: unsafe extern "C" fn(P, Format, Option<Close>),
    audio: unsafe extern "C" fn(
        P,
        AudioPlay,
        Option<AudioEvent>,
        Option<AudioEvent>,
        Option<AudioEvent>,
        Option<Close>,
        P,
    ),
    audio_format: unsafe extern "C" fn(P, *const c_char, u32, u32),
}
impl Api {
    unsafe fn load(lib: &Library) -> Result<Self, String> {
        unsafe fn get<T: Copy>(lib: &Library, name: &[u8]) -> Result<T, String> {
            lib.get::<T>(name).map(|s| *s).map_err(|e| e.to_string())
        }
        Ok(Self {
            new: get(lib, b"libvlc_new\0")?,
            release: get(lib, b"libvlc_release\0")?,
            media: get(lib, b"libvlc_media_new_callbacks\0")?,
            media_release: get(lib, b"libvlc_media_release\0")?,
            player: get(lib, b"libvlc_media_player_new_from_media\0")?,
            player_release: get(lib, b"libvlc_media_player_release\0")?,
            play: get(lib, b"libvlc_media_player_play\0")?,
            stop: get(lib, b"libvlc_media_player_stop\0")?,
            pause: get(lib, b"libvlc_media_player_set_pause\0")?,
            state: get(lib, b"libvlc_media_player_get_state\0")?,
            get_time: get(lib, b"libvlc_media_player_get_time\0").ok(),
            video: get(lib, b"libvlc_video_set_callbacks\0")?,
            format: get(lib, b"libvlc_video_set_format_callbacks\0")?,
            audio: get(lib, b"libvlc_audio_set_callbacks\0")?,
            audio_format: get(lib, b"libvlc_audio_set_format\0")?,
        })
    }
}
trait ReadSeek: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeek for T {}
struct Stream(Box<dyn ReadSeek>);
#[derive(Default)]
struct Picture {
    width: u32,
    height: u32,
    pitch: usize,
    start: usize,
    bytes: Vec<u8>,
}
struct Context {
    source: MovieSource,
    target: MovieTarget,
    picture: Mutex<Picture>,
    current: Mutex<Option<MovieFrame>>,
    revision: AtomicU64,
    audio: MovieAudioStream,
    cancel: AtomicBool,
}
unsafe extern "C" fn open(opaque: P, data: *mut P, size: *mut u64) -> i32 {
    let ctx = &*(opaque as *const Context);
    let result = (|| -> Result<(Box<dyn ReadSeek>, u64), String> {
        match &ctx.source {
            MovieSource::File(path) => {
                let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
                let len = f.metadata().map_err(|e| e.to_string())?.len();
                Ok((Box::new(f), len))
            }
            MovieSource::Archive { archive, name, .. } => {
                let reader = PazArchive::open_auto(archive, 9, true)
                    .and_then(|a| a.into_movie_reader(name))
                    .map_err(|e| e.to_string())?;
                let len = reader.len();
                Ok((Box::new(reader), len))
            }
            MovieSource::Unavailable(name) => Err(format!("视频不可用：{name}")),
        }
    })();
    match result {
        Ok((reader, len)) => {
            *data = Box::into_raw(Box::new(Stream(reader))).cast();
            *size = len;
            0
        }
        Err(e) => {
            log::error!("打开视频失败：{e}");
            -1
        }
    }
}
unsafe extern "C" fn read(data: P, buffer: *mut u8, length: usize) -> isize {
    if buffer.is_null() || length == 0 {
        return 0;
    }
    let stream = &mut *(data as *mut Stream);
    stream
        .0
        .read(std::slice::from_raw_parts_mut(buffer, length))
        .map(|n| n as isize)
        .unwrap_or(-1)
}
unsafe extern "C" fn seek(data: P, offset: u64) -> i32 {
    if (&mut *(data as *mut Stream))
        .0
        .seek(SeekFrom::Start(offset))
        .is_ok()
    {
        0
    } else {
        -1
    }
}
unsafe extern "C" fn close(data: P) {
    drop(Box::from_raw(data as *mut Stream));
}
unsafe extern "C" fn setup(
    data: *mut P,
    chroma: *mut c_char,
    w: *mut u32,
    h: *mut u32,
    pitch: *mut u32,
    lines: *mut u32,
) -> u32 {
    let ctx = &*(*data as *const Context);
    if *w == 0 || *h == 0 || *w > 8192 || *h > 8192 {
        return 0;
    }
    let stride = (*w as usize * 4 + 31) & !31;
    let rows = (*h as usize + 31) & !31;
    let Some(length) = stride.checked_mul(rows).filter(|n| *n <= 64 * 1024 * 1024) else {
        return 0;
    };
    let Ok(mut pic) = ctx.picture.lock() else {
        return 0;
    };
    pic.width = *w;
    pic.height = *h;
    pic.pitch = stride;
    pic.bytes.resize(length + 31, 0);
    pic.start = (32 - pic.bytes.as_ptr() as usize % 32) % 32;
    ptr::copy_nonoverlapping(b"RGBA".as_ptr(), chroma.cast(), 4);
    *pitch = stride as u32;
    *lines = rows as u32;
    1
}
unsafe extern "C" fn lock(data: P, planes: *mut P) -> P {
    let ctx = &*(data as *const Context);
    if let Ok(mut pic) = ctx.picture.lock() {
        *planes = pic.bytes.as_mut_ptr().add(pic.start).cast();
    }
    ptr::null_mut()
}
unsafe extern "C" fn display(data: P, _picture: P) {
    let ctx = &*(data as *const Context);
    // setup returns ONE picture buffer. VLC owns it from lock until display;
    // rendering only reads the separate published Arc, never this native buffer.
    let Ok(pic) = ctx.picture.lock() else {
        return;
    };
    let mut pixels = Vec::with_capacity(pic.width as usize * pic.height as usize * 4);
    for row in 0..pic.height as usize {
        let start = pic.start + row * pic.pitch;
        pixels.extend_from_slice(&pic.bytes[start..start + pic.width as usize * 4]);
    }
    for pixel in pixels.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    let t = ctx.target;
    let revision = ctx.revision.fetch_add(1, Ordering::Relaxed);
    if revision == 1 {
        log::info!("影片首帧：{}x{}", pic.width, pic.height);
    }
    let frame = MovieFrame {
        revision,
        width: pic.width,
        height: pic.height,
        pixels: MoviePixels::Rgba8(Arc::new(pixels)),
        matrix: MovieColorMatrix::Bt601Limited,
        rect: [
            t.x as f32,
            t.y as f32,
            if t.width > 0 {
                t.width as f32
            } else {
                pic.width as f32
            },
            if t.height > 0 {
                t.height as f32
            } else {
                pic.height as f32
            },
        ],
    };
    if let Ok(mut current) = ctx.current.lock() {
        *current = Some(frame);
    }
}
unsafe extern "C" fn audio_play(data: P, samples: *const c_void, count: u32, _pts: i64) {
    let ctx = &*(data as *const Context);
    if samples.is_null() || count == 0 {
        return;
    }
    // The bundled LibVLC amem module delivers native-endian signed 16-bit PCM.
    let samples = std::slice::from_raw_parts(samples.cast::<i16>(), count as usize * 2);
    let mut converted = [0.0; 2048];
    for chunk in samples.chunks(converted.len()) {
        for (out, &sample) in converted.iter_mut().zip(chunk) {
            *out = f32::from(sample) / 32768.0;
        }
        ctx.audio.push_stereo(&converted[..chunk.len()], &ctx.cancel);
    }
}
unsafe extern "C" fn audio_drain(data: P) {
    (&*(data as *const Context)).audio.finish();
}
struct Session {
    api: Api,
    instance: P,
    player: P,
    ctx: Box<Context>,
    started: bool,
    options: VideoPlayOptions,
    _lib: Library,
}
impl Session {
    unsafe fn new(
        source: MovieSource,
        target: MovieTarget,
        options: VideoPlayOptions,
    ) -> Result<Self, String> {
        let lib = Library::new("libvlc.so").map_err(|e| e.to_string())?;
        let api = Api::load(&lib)?;
        let mut args = vec![
            CString::new("--no-video-title-show").unwrap(),
            CString::new(if options.muted {
                "--avcodec-threads=1"
            } else {
                "--avcodec-threads=2"
            })
            .unwrap(),
        ];
        if options.muted {
            args.push(CString::new("--no-audio").unwrap());
        }
        if options.looping {
            args.push(CString::new("--input-repeat=65535").unwrap());
        }
        let pointers: Vec<_> = args.iter().map(|s| s.as_ptr()).collect();
        let instance = (api.new)(pointers.len() as i32, pointers.as_ptr());
        if instance.is_null() {
            return Err("libvlc_new failed".into());
        }
        let mut ctx = Box::new(Context {
            source,
            target,
            picture: Mutex::default(),
            current: Mutex::new(None),
            revision: AtomicU64::new(1),
            audio: MovieAudioStream::new(),
            cancel: AtomicBool::new(false),
        });
        ctx.audio.configure(44100);
        let opaque = (&mut *ctx as *mut Context).cast();
        let media = (api.media)(instance, Some(open), read, Some(seek), Some(close), opaque);
        if media.is_null() {
            (api.release)(instance);
            return Err("libvlc_media_new_callbacks failed".into());
        }
        let player = (api.player)(media);
        (api.media_release)(media);
        if player.is_null() {
            (api.release)(instance);
            return Err("libvlc_media_player_new failed".into());
        }
        (api.video)(player, lock, None, Some(display), opaque);
        (api.format)(player, setup, None);
        if !options.muted {
            (api.audio)(
                player,
                audio_play,
                None,
                None,
                None,
                Some(audio_drain),
                opaque,
            );
            (api.audio_format)(player, b"S16N\0".as_ptr().cast(), 44100, 2);
        }
        let session = Self {
            api,
            instance,
            player,
            ctx,
            started: false,
            options,
            _lib: lib,
        };
        if (session.api.play)(player) < 0 {
            return Err("libvlc_media_player_play failed".into());
        }
        Ok(session)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.ctx.cancel.store(true, Ordering::Release);
        self.ctx.audio.discard();
        unsafe {
            (self.api.stop)(self.player);
            (self.api.player_release)(self.player);
            (self.api.release)(self.instance);
        }
    }
}
pub struct AndroidVideoBackend {
    session: Option<Session>,
    muted: bool,
    failed: bool,
    error: Option<String>,
}
impl AndroidVideoBackend {
    pub fn new() -> Self {
        Self {
            session: None,
            muted: false,
            failed: false,
            error: None,
        }
    }
}
impl VideoBackend for AndroidVideoBackend {
    fn play(&mut self, source: MovieSource, target: MovieTarget, audio: &mut dyn AudioBackend) {
        self.play_with_options(source, target, audio, VideoPlayOptions::default());
    }
    fn play_with_options(
        &mut self,
        source: MovieSource,
        target: MovieTarget,
        audio: &mut dyn AudioBackend,
        options: VideoPlayOptions,
    ) {
        self.cleanup(audio);
        self.muted = options.muted;
        match unsafe { Session::new(source, target, options) } {
            Ok(session) => self.session = Some(session),
            Err(e) => {
                log::error!("视频解码失败：{e}");
                self.error = Some(format!("视频解码失败：{e}"));
                self.failed = true;
            }
        }
    }
    fn poll(&mut self, audio: &mut dyn AudioBackend, volume: i64) -> MovieStatus {
        if self.failed {
            return MovieStatus::Failed;
        }
        let Some(s) = &mut self.session else {
            return MovieStatus::Idle;
        };
        if !s.started {
            if !s.options.muted {
                if !audio.start_movie_audio(s.ctx.audio.clone(), volume) {
                    s.ctx.audio.discard();
                }
            } else {
                s.ctx.audio.discard();
            }
            s.started = true;
        }
        match unsafe { (s.api.state)(s.player) } {
            6 => {
                if s.options.looping {
                    unsafe {
                        (s.api.stop)(s.player);
                        let _ = (s.api.play)(s.player);
                    }
                    MovieStatus::Playing
                } else {
                    s.ctx.audio.finish();
                    if s.options.muted || s.ctx.audio.is_drained() {
                        MovieStatus::Finished
                    } else {
                        MovieStatus::Playing
                    }
                }
            }
            7 => {
                self.error = Some("视频解码失败，请检查游戏归档及编解码支持。".into());
                MovieStatus::Failed
            }
            _ => MovieStatus::Playing,
        }
    }
    fn current_frame(&self) -> Option<MovieFrame> {
        self.session.as_ref()?.ctx.current.lock().ok()?.clone()
    }
    fn position(&self) -> Option<std::time::Duration> {
        let s = self.session.as_ref()?;
        if let Some(get_time) = s.api.get_time {
            let ms = unsafe { get_time(s.player) };
            if ms >= 0 {
                return Some(std::time::Duration::from_millis(ms as u64));
            }
        }
        Some(s.ctx.audio.position())
    }
    fn cleanup(&mut self, audio: &mut dyn AudioBackend) {
        self.session = None;
        if !self.muted {
            audio.stop_movie_audio();
        }
        self.muted = false;
        self.failed = false;
    }
    fn set_paused(&mut self, paused: bool) {
        if let Some(s) = &self.session {
            unsafe {
                (s.api.pause)(s.player, paused as i32);
            }
        }
    }
    fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }
}
