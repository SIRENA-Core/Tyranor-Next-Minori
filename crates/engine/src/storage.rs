use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
pub trait StorageBackend {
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
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("create {}: {error}", parent.display()))?;
        }
        std::fs::write(&path, bytes)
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

