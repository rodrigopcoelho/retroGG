//! Credentials. The RetroAchievements password is never stored: it is exchanged once for a
//! RetroArch token. The web API key and token go to the system keyring (Secret Service /
//! KWallet on SteamOS, Keychain on macOS). If no keyring is running (Steam Deck Gaming Mode
//! often has none), they fall back to a file only the user can read, and the UI says so.

use crate::error::Result;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const SERVICE: &str = "gg.retro.app";

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Storage {
    Keyring,
    UserFile,
}

pub struct Secrets {
    fallback: PathBuf,
    /// Each secret is looked up in the keyring at most once per run: on SteamOS a keyring call is
    /// a D-Bus round trip that can stall for seconds when no keyring service is running.
    cache: Mutex<HashMap<String, Option<(String, Storage)>>>,
}

impl Secrets {
    pub fn new(metadata_dir: &Path) -> Self {
        Secrets {
            fallback: metadata_dir.join(".credentials"),
            cache: Mutex::new(HashMap::new()),
        }
    }

    pub fn set(&self, key: &str, value: &str) -> Result<Storage> {
        let mut storage = Storage::UserFile;
        if let Ok(entry) = keyring::Entry::new(SERVICE, key) {
            if entry.set_password(value).is_ok()
                && entry.get_password().ok().as_deref() == Some(value)
            {
                self.remove_fallback(key)?;
                storage = Storage::Keyring;
            }
        }
        if storage == Storage::UserFile {
            let mut map = self.read_fallback();
            map.insert(key.to_string(), value.to_string());
            self.write_fallback(&map)?;
        }
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.to_string(), Some((value.to_string(), storage)));
        Ok(storage)
    }

    fn lookup(&self, key: &str) -> Option<(String, Storage)> {
        if let Some(hit) = self
            .cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(key)
        {
            return hit.clone();
        }
        let found = keyring::Entry::new(SERVICE, key)
            .ok()
            .and_then(|e| e.get_password().ok())
            .map(|v| (v, Storage::Keyring))
            .or_else(|| {
                self.read_fallback()
                    .get(key)
                    .map(|v| (v.clone(), Storage::UserFile))
            });
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.to_string(), found.clone());
        found
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.lookup(key).map(|(v, _)| v)
    }

    pub fn storage_of(&self, key: &str) -> Option<Storage> {
        self.lookup(key).map(|(_, s)| s)
    }

    pub fn delete(&self, key: &str) -> Result<()> {
        if let Ok(entry) = keyring::Entry::new(SERVICE, key) {
            let _ = entry.delete_credential();
        }
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.to_string(), None);
        self.remove_fallback(key)
    }

    fn read_fallback(&self) -> HashMap<String, String> {
        std::fs::read_to_string(&self.fallback)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn remove_fallback(&self, key: &str) -> Result<()> {
        let mut map = self.read_fallback();
        if map.remove(key).is_some() {
            if map.is_empty() {
                let _ = std::fs::remove_file(&self.fallback);
            } else {
                self.write_fallback(&map)?;
            }
        }
        Ok(())
    }

    fn write_fallback(&self, map: &HashMap<String, String>) -> Result<()> {
        let data = serde_json::to_vec(map)?;
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .mode(0o600)
                .open(&self.fallback)?;
            f.write_all(&data)?;
        }
        #[cfg(not(unix))]
        std::fs::write(&self.fallback, data)?;
        Ok(())
    }
}
