use crate::audio::AudioBackend;
use crate::vfs::{MovieSource, Vfs};
use crate::video::{
    create_layer_video_backend, MovieFrame, MovieStatus, MovieTarget, VideoBackend,
    VideoPlayOptions,
};
use std::collections::{BTreeMap, BTreeSet};

/// Cap simultaneous active layer-embedded video decoders so multi-layer scenes
/// never exhaust CPU or RAM on mobile devices. Extra layers fall back to their
/// paired static `@load` image.
pub const MAX_LAYER_VIDEOS: usize = 2;

pub const LAYER_MOVIE_PREFIX: &str = "~layer-movie:";

pub fn layer_movie_key(file: &str) -> String {
    file.trim().to_ascii_lowercase()
}

pub fn layer_movie_sprite_name(key: &str) -> String {
    format!("{LAYER_MOVIE_PREFIX}{key}")
}

type BackendFactory = Box<dyn Fn() -> Option<Box<dyn VideoBackend>>>;

struct LayerVideoSlot {
    file: String,
    source: MovieSource,
    backend: Box<dyn VideoBackend>,
}

pub struct LayerVideoManager {
    max_active: usize,
    paused: bool,
    slots: BTreeMap<String, LayerVideoSlot>,
    failed: BTreeSet<String>,
    throttled_warned: BTreeSet<String>,
    factory: BackendFactory,
}

impl Default for LayerVideoManager {
    fn default() -> Self {
        Self::new()
    }
}

impl LayerVideoManager {
    pub fn new() -> Self {
        Self::with_factory(MAX_LAYER_VIDEOS, Box::new(create_layer_video_backend))
    }

    pub fn with_factory(max_active: usize, factory: BackendFactory) -> Self {
        Self {
            max_active: max_active.max(1),
            paused: false,
            slots: BTreeMap::new(),
            failed: BTreeSet::new(),
            throttled_warned: BTreeSet::new(),
            factory,
        }
    }

    pub fn sync(
        &mut self,
        desired: &[String],
        vfs: Option<&Vfs>,
        audio: &mut dyn AudioBackend,
    ) {
        self.sync_with_resolver(
            desired,
            |file| {
                vfs.map(|v| v.movie_source(file))
                    .unwrap_or_else(|| MovieSource::Unavailable(file.to_string()))
            },
            audio,
        );
    }

    pub fn sync_with_resolver<F>(
        &mut self,
        desired: &[String],
        mut resolve_source: F,
        audio: &mut dyn AudioBackend,
    ) where
        F: FnMut(&str) -> MovieSource,
    {
        let mut desired_order: Vec<(String, String)> = Vec::new();
        let mut desired_keys: BTreeSet<String> = BTreeSet::new();
        for file in desired {
            let key = layer_movie_key(file);
            if key.is_empty() || !desired_keys.insert(key.clone()) {
                continue;
            }
            desired_order.push((key, file.clone()));
        }

        let stale: Vec<String> = self
            .slots
            .keys()
            .filter(|k| !desired_keys.contains(*k))
            .cloned()
            .collect();
        for key in stale {
            if let Some(mut slot) = self.slots.remove(&key) {
                slot.backend.cleanup(audio);
            }
        }
        self.throttled_warned.retain(|k| desired_keys.contains(k));

        let opts = VideoPlayOptions {
            looping: true,
            muted: true,
        };
        let target = MovieTarget {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
        for (key, file) in desired_order {
            if self.slots.contains_key(&key) || self.failed.contains(&key) {
                continue;
            }
            if self.slots.len() >= self.max_active {
                if self.throttled_warned.insert(key) {
                    log::warn!(
                        "图层内嵌视频达到并发上限（{} 路），{} 降级为静态图",
                        self.max_active,
                        file
                    );
                }
                continue;
            }
            let Some(mut backend) = (self.factory)() else {
                self.failed.insert(key);
                continue;
            };
            let source = resolve_source(&file);
            if matches!(source, MovieSource::Unavailable(_)) {
                log::warn!("图层内嵌视频不可用（降级静态图）：{file}");
                self.failed.insert(key);
                continue;
            }
            backend.play_with_options(source.clone(), target, audio, opts);
            if self.paused {
                backend.set_paused(true);
            }
            log::info!("启动图层内嵌视频循环播放：{file}");
            self.slots.insert(
                key,
                LayerVideoSlot {
                    file,
                    source,
                    backend,
                },
            );
        }
    }

    pub fn poll(&mut self, audio: &mut dyn AudioBackend) {
        if self.slots.is_empty() || self.paused {
            return;
        }
        let opts = VideoPlayOptions {
            looping: true,
            muted: true,
        };
        let target = MovieTarget {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
        let mut to_remove = Vec::new();
        for (key, slot) in &mut self.slots {
            match slot.backend.poll(audio, 0) {
                MovieStatus::Playing | MovieStatus::Idle => {}
                MovieStatus::Finished => {
                    // Fallback restart if a backend exits instead of looping seamlessly.
                    slot.backend
                        .play_with_options(slot.source.clone(), target, audio, opts);
                }
                MovieStatus::Failed => {
                    let detail = slot
                        .backend
                        .take_error()
                        .unwrap_or_else(|| "未知解码错误".into());
                    log::warn!(
                        "图层内嵌视频 {} 解码失败（回退静态图）：{detail}",
                        slot.file
                    );
                    to_remove.push(key.clone());
                }
            }
        }
        for key in to_remove {
            if let Some(mut slot) = self.slots.remove(&key) {
                slot.backend.cleanup(audio);
            }
            self.failed.insert(key);
        }
    }

    pub fn frame(&self, file: &str) -> Option<MovieFrame> {
        let key = layer_movie_key(file);
        self.slots.get(&key)?.backend.current_frame()
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        for slot in self.slots.values_mut() {
            slot.backend.set_paused(paused);
        }
    }

    pub fn clear(&mut self, audio: &mut dyn AudioBackend) {
        for (_, mut slot) in std::mem::take(&mut self.slots) {
            slot.backend.cleanup(audio);
        }
        self.throttled_warned.clear();
    }

    pub fn active_count(&self) -> usize {
        self.slots.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::NullAudio;
    use crate::video::{MovieColorMatrix, MoviePixels};
    use std::path::PathBuf;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    };

    struct FakeVideoBackend {
        playing: bool,
        paused: bool,
        fail_on_poll: bool,
        frame: Option<MovieFrame>,
        last_options: Arc<Mutex<Option<VideoPlayOptions>>>,
        cleanups: Arc<AtomicUsize>,
    }

    impl VideoBackend for FakeVideoBackend {
        fn set_paused(&mut self, paused: bool) {
            self.paused = paused;
        }
        fn take_error(&mut self) -> Option<String> {
            self.fail_on_poll.then(|| "synthetic decode error".into())
        }
        fn play(&mut self, _s: MovieSource, _t: MovieTarget, _a: &mut dyn AudioBackend) {
            self.playing = true;
        }
        fn play_with_options(
            &mut self,
            _source: MovieSource,
            _target: MovieTarget,
            _audio: &mut dyn AudioBackend,
            options: VideoPlayOptions,
        ) {
            self.playing = true;
            *self.last_options.lock().unwrap() = Some(options);
            self.frame = Some(MovieFrame {
                revision: 1,
                width: 4,
                height: 4,
                pixels: MoviePixels::Rgba8(Arc::new(vec![255; 64])),
                matrix: MovieColorMatrix::Bt709Limited,
                rect: [0.0, 0.0, 4.0, 4.0],
            });
        }
        fn poll(&mut self, _audio: &mut dyn AudioBackend, _volume: i64) -> MovieStatus {
            if self.fail_on_poll {
                MovieStatus::Failed
            } else if self.playing {
                MovieStatus::Playing
            } else {
                MovieStatus::Idle
            }
        }
        fn current_frame(&self) -> Option<MovieFrame> {
            self.frame.clone()
        }
        fn cleanup(&mut self, _audio: &mut dyn AudioBackend) {
            self.playing = false;
            self.cleanups.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn enforces_concurrency_cap_looping_muted_and_cleans_up_stale_layers() {
        let last_opts = Arc::new(Mutex::new(None));
        let cleanups = Arc::new(AtomicUsize::new(0));
        let opts_clone = last_opts.clone();
        let cleanups_clone = cleanups.clone();
        let mut mgr = LayerVideoManager::with_factory(
            2,
            Box::new(move || {
                Some(Box::new(FakeVideoBackend {
                    playing: false,
                    paused: false,
                    fail_on_poll: false,
                    frame: None,
                    last_options: opts_clone.clone(),
                    cleanups: cleanups_clone.clone(),
                }))
            }),
        );
        let mut audio = NullAudio::default();
        let desired = vec![
            "a.avi".to_string(),
            "b.avi".to_string(),
            "c.avi".to_string(),
        ];
        mgr.sync_with_resolver(&desired, |f| MovieSource::File(PathBuf::from(f)), &mut audio);
        assert_eq!(mgr.active_count(), 2);
        assert_eq!(
            *last_opts.lock().unwrap(),
            Some(VideoPlayOptions {
                looping: true,
                muted: true
            })
        );
        assert!(mgr.frame("a.avi").is_some());
        assert!(mgr.frame("b.avi").is_some());
        assert!(mgr.frame("c.avi").is_none());

        // Removing a.avi frees a slot for c.avi.
        let desired2 = vec!["b.avi".to_string(), "c.avi".to_string()];
        mgr.sync_with_resolver(&desired2, |f| MovieSource::File(PathBuf::from(f)), &mut audio);
        assert_eq!(mgr.active_count(), 2);
        assert_eq!(cleanups.load(Ordering::Relaxed), 1);
        assert!(mgr.frame("a.avi").is_none());
        assert!(mgr.frame("c.avi").is_some());

        mgr.clear(&mut audio);
        assert_eq!(mgr.active_count(), 0);
        assert_eq!(cleanups.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn failed_layer_video_falls_back_and_does_not_respawn() {
        let spawns = Arc::new(AtomicUsize::new(0));
        let spawns_clone = spawns.clone();
        let mut mgr = LayerVideoManager::with_factory(
            2,
            Box::new(move || {
                spawns_clone.fetch_add(1, Ordering::Relaxed);
                Some(Box::new(FakeVideoBackend {
                    playing: false,
                    paused: false,
                    fail_on_poll: true,
                    frame: None,
                    last_options: Arc::new(Mutex::new(None)),
                    cleanups: Arc::new(AtomicUsize::new(0)),
                }))
            }),
        );
        let mut audio = NullAudio::default();
        let desired = vec!["broken.avi".to_string()];
        mgr.sync_with_resolver(&desired, |f| MovieSource::File(PathBuf::from(f)), &mut audio);
        assert_eq!(mgr.active_count(), 1);
        mgr.poll(&mut audio);
        assert_eq!(mgr.active_count(), 0);
        assert!(mgr.frame("broken.avi").is_none());

        // Subsequent sync must remember the failure and avoid respawning.
        mgr.sync_with_resolver(&desired, |f| MovieSource::File(PathBuf::from(f)), &mut audio);
        assert_eq!(mgr.active_count(), 0);
        assert_eq!(spawns.load(Ordering::Relaxed), 1);
    }
}
