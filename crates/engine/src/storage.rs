use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
pub trait StorageBackend {
    /// 嵌入模式由宿主存储判断是否存在存档，不在工作目录查找。
    fn has_saves(&self) -> bool { false }
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, String>;
    fn write(&self, key: &str, bytes: &[u8]) -> Result<(), String>;
    fn remove(&self, key: &str) -> Result<(), String>;
}
#[derive(Default)]
pub struct MemoryStorage {
    values: RefCell<HashMap<String, Vec<u8>>>,
}
impl MemoryStorage {
    pub fn shared() -> Rc<Self> {
        Rc::new(Self::default())
    }
}
impl StorageBackend for MemoryStorage {
    fn has_saves(&self) -> bool {
        self.values.borrow().keys().any(|key| key.starts_with("saves/eden") && key.ends_with(".sav"))
    }
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.values.borrow().get(key).cloned())
    }
    fn write(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.values.borrow_mut().insert(key.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn remove(&self, key: &str) -> Result<(), String> {
        self.values.borrow_mut().remove(key);
        Ok(())
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    replace_file(path, |file| file.write_all(bytes))
}

#[cfg(not(target_arch = "wasm32"))]
fn replace_file(path: &std::path::Path, write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>) -> std::io::Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
    let temp = path.with_file_name(format!(".minori-{}-{}-{}.tmp",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default().as_nanos(), NEXT.fetch_add(1,Ordering::Relaxed)));
    let mut out = std::fs::File::create_new(&temp)?;
    let result = write(&mut out).and_then(|_| out.sync_all());
    drop(out);
    let result = result.and_then(|_| std::fs::rename(&temp,path));
    if result.is_err() { let _ = std::fs::remove_file(&temp); }
    result
}

/// 写档途中被强制结束会留下 `.minori-*.tmp`；启动时清掉，正式存档不受影响。
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn remove_stale_temps(dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(".minori-") && name.ends_with(".tmp")
            && entry.file_type().is_ok_and(|kind| kind.is_file())
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn stale_temps_are_removed_without_touching_saves() {
    let dir = std::env::temp_dir().join(format!("minori-stale-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in [".minori-1-2-3.tmp", "eden0001.sav", ".minori-note", "other.tmp"] {
        std::fs::write(dir.join(name), b"x").unwrap();
    }
    remove_stale_temps(&dir);
    let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(left, [".minori-note", "eden0001.sav", "other.tmp"]);
}

#[cfg(not(target_arch = "wasm32"))]
pub struct FileStorage {
    root: std::path::PathBuf,
}
#[cfg(not(target_arch = "wasm32"))]
impl FileStorage {
    pub fn new(root: impl Into<std::path::PathBuf>) -> Self {
        Self { root: root.into() }
    }
    fn path(&self, key: &str) -> Result<std::path::PathBuf, String> {
        let path = std::path::Path::new(key);
        if key.is_empty() || path.is_absolute()
            || path
                .components()
                .any(|component| !matches!(component, std::path::Component::Normal(_)))
        {
            return Err(format!("invalid storage key {key:?}"));
        }
        Ok(self.root.join(path))
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl StorageBackend for FileStorage {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        let path = self.path(key)?;
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("read {}: {error}", path.display())),
        }
    }
    fn write(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.path(key)?;
        atomic_write(&path, bytes)
            .map_err(|error| format!("write {}: {error}", path.display()))
    }
    fn remove(&self, key: &str) -> Result<(), String> {
        let path = self.path(key)?;
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("remove {}: {error}", path.display())),
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    struct TestRoot(std::path::PathBuf);
    impl TestRoot {
        fn new() -> Self {
            let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            let root = std::env::temp_dir().join(format!("minori-storage-{}-{nonce}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for TestRoot {
        fn drop(&mut self) {
            assert!(self.0.starts_with(std::env::temp_dir()));
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn partial_write_does_not_destroy_previous_bitmap() {
        use std::io::Write;
        let root = TestRoot::new();
        let path = root.0.join("read.tbr");
        atomic_write(&path, &[128;8192]).unwrap();
        assert!(replace_file(&path, |file| {
            file.write_all(&[0])?;
            Err(std::io::Error::other("interrupted"))
        }).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), vec![128;8192]);
        assert_eq!(std::fs::read_dir(&root.0).unwrap().count(),1);
        atomic_write(&path,&[255;8192]).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), vec![255;8192]);
    }
    #[test]
    fn persisted_data_survives_storage_recreation() {
        let root = TestRoot::new();
        FileStorage::new(&root.0).write("saves/slot01.sav", b"synthetic save").unwrap();
        let reopened = FileStorage::new(&root.0);
        assert_eq!(reopened.read("saves/slot01.sav").unwrap().as_deref(), Some(b"synthetic save".as_slice()));
        reopened.remove("saves/slot01.sav").unwrap();
        assert_eq!(reopened.read("saves/slot01.sav").unwrap(), None);
    }
    #[test]
    fn separate_game_roots_do_not_share_saves() {
        let root = TestRoot::new();
        let first = FileStorage::new(root.0.join("game-one"));
        let second = FileStorage::new(root.0.join("game-two"));
        first.write("settings.ron", b"first game").unwrap();
        assert_eq!(second.read("settings.ron").unwrap(), None);
        second.write("settings.ron", b"second game").unwrap();
        assert_eq!(first.read("settings.ron").unwrap().unwrap(), b"first game");
    }
    #[test]
    fn storage_rejects_paths_outside_its_root() {
        let root = TestRoot::new();
        let store = FileStorage::new(&root.0);
        for key in ["", "../outside", "saves/../../outside"] {
            assert!(store.write(key, b"invalid").is_err(), "accepted {key:?}");
        }
        let absolute = root.0.join("outside");
        assert!(store.write(absolute.to_str().unwrap(), b"invalid").is_err());
    }
}


#[test]
fn embedded_saves_are_private_to_the_store() {
    let first = MemoryStorage::default();
    let second = MemoryStorage::default();
    first.write("saves/eden0001.png", &[1]).unwrap();
    assert!(!first.has_saves());
    first.write("saves/eden0001.sav", &[1]).unwrap();
    assert!(first.has_saves());
    assert!(!second.has_saves());
    first.remove("saves/eden0001.sav").unwrap();
    assert!(!first.has_saves());
}
