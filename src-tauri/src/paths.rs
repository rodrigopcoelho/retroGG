//! The ~/Documents/retroGG folder: the one place everything lives.

use crate::consoles::{ConsoleDef, CONSOLES};
use crate::error::Result;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Paths {
    pub root: PathBuf,
    pub roms: PathBuf,
    pub saves: PathBuf,
    pub states: PathBuf,
    pub covers: PathBuf,
    pub metadata: PathBuf,
    pub backups: PathBuf,
}

impl Paths {
    /// `~/Documents/retroGG`, falling back to `~/retroGG` when the system has no Documents dir.
    /// `RETROGG_HOME` overrides it (used by tests and by people who keep it on an SD card).
    pub fn resolve() -> Self {
        let root = std::env::var_os("RETROGG_HOME")
            .map(PathBuf::from)
            .or_else(|| dirs::document_dir().map(|d| d.join("retroGG")))
            // No XDG user-dirs file (minimal installs): still use ~/Documents, as documented.
            .or_else(|| dirs::home_dir().map(|d| d.join("Documents").join("retroGG")))
            .unwrap_or_else(|| PathBuf::from("retroGG"));
        Self::at(root)
    }

    pub fn at(root: PathBuf) -> Self {
        Paths {
            roms: root.join("ROMs"),
            saves: root.join("Saves"),
            states: root.join("States"),
            covers: root.join("Covers"),
            metadata: root.join("Metadata"),
            backups: root.join("Backups"),
            root,
        }
    }

    pub fn db_file(&self) -> PathBuf {
        self.metadata.join("library.db")
    }
    pub fn settings_file(&self) -> PathBuf {
        self.metadata.join("settings.json")
    }

    /// Creates the whole tree. Only ever creates directories; never touches existing files.
    /// Returns true when the root did not exist before (first launch).
    pub fn ensure(&self) -> Result<bool> {
        let first_run = !self.root.exists();
        for d in [
            &self.roms,
            &self.saves,
            &self.states,
            &self.covers,
            &self.metadata,
            &self.backups,
        ] {
            fs::create_dir_all(d)?;
        }
        for c in CONSOLES.iter() {
            fs::create_dir_all(self.rom_dir(c))?;
            fs::create_dir_all(self.save_dir(c))?;
            fs::create_dir_all(self.state_dir(c))?;
        }
        fs::create_dir_all(self.metadata.join("ra"))?;
        Ok(first_run)
    }

    pub fn rom_dir(&self, c: &ConsoleDef) -> PathBuf {
        join_rel(&self.roms, c.folder)
    }
    pub fn save_dir(&self, c: &ConsoleDef) -> PathBuf {
        self.saves.join(c.short)
    }
    pub fn state_dir(&self, c: &ConsoleDef) -> PathBuf {
        self.states.join(c.short)
    }
    pub fn backup_dir(&self, c: &ConsoleDef, stem: &str) -> PathBuf {
        self.backups.join(c.short).join(sanitize(stem))
    }
    pub fn cover_dir(&self, c: &ConsoleDef) -> PathBuf {
        self.covers.join(c.short)
    }
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(base.to_path_buf(), |p, s| p.join(s))
}

/// Make a string safe as a single path component.
pub fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_tree_without_touching_files() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::at(tmp.path().join("retroGG"));
        assert!(p.ensure().unwrap());
        assert!(p.roms.join("Nintendo").join("SNES").is_dir());
        assert!(p.roms.join("Sony").join("PlayStation").is_dir());
        assert!(p.roms.join("Nintendo").join("Nintendo 3DS").is_dir());
        assert!(p.saves.join("SNES").is_dir());
        fs::write(p.roms.join("keep.txt"), b"x").unwrap();
        assert!(!p.ensure().unwrap());
        assert!(p.roms.join("keep.txt").exists());
    }
}
