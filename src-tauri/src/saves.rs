//! Save files and save states. RetroArch names them after the ROM file (`<stem>.srm`,
//! `<stem>.state1`), so a game's saves are the files in its console's Saves/States folders
//! whose names start with the ROM's stem. Backups are plain copies in Backups/.

use crate::consoles::ConsoleDef;
use crate::error::{AppError, Result};
use crate::paths::Paths;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFile {
    /// "save" or "state".
    pub kind: String,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub modified: i64,
    /// State slot: 0 for the default slot, -1 for the auto state.
    pub slot: Option<i32>,
    /// RetroArch's screenshot for a state, when present.
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: String,
    pub path: String,
    pub created: i64,
    pub files: usize,
    pub size: u64,
    pub label: String,
}

pub fn rom_stem(file_name: &str) -> String {
    Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name)
        .to_string()
}

fn mtime(p: &Path) -> i64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Files in `dir` that belong to `stem`: `<stem>.<ext>` or `<stem>_<n>.<ext>` (memory cards).
fn matching(dir: &Path, stem: &str) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            n.strip_prefix(stem)
                .is_some_and(|rest| rest.starts_with('.') || rest.starts_with('_'))
                && !n.ends_with(".retrogg-part")
        })
        .collect();
    v.sort();
    v
}

fn state_slot(name: &str) -> Option<i32> {
    let ext = name.rsplit('.').next()?;
    if ext == "auto" {
        return Some(-1);
    }
    if ext == "state" {
        return Some(0);
    }
    ext.strip_prefix("state").and_then(|n| n.parse().ok())
}

pub fn list(paths: &Paths, console: &ConsoleDef, file_name: &str) -> Vec<SaveFile> {
    let stem = rom_stem(file_name);
    let mut out = Vec::new();
    for p in matching(&paths.save_dir(console), &stem) {
        out.push(entry("save", &p, None, None));
    }
    let states = matching(&paths.state_dir(console), &stem);
    for p in &states {
        let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if n.ends_with(".png") {
            continue;
        }
        let thumb = PathBuf::from(format!("{}.png", p.display()));
        out.push(entry(
            "state",
            p,
            state_slot(n),
            thumb.exists().then(|| thumb.display().to_string()),
        ));
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.modified));
    out
}

fn entry(kind: &str, p: &Path, slot: Option<i32>, thumbnail: Option<String>) -> SaveFile {
    SaveFile {
        kind: kind.into(),
        name: p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string(),
        path: p.display().to_string(),
        size: fs::metadata(p).map(|m| m.len()).unwrap_or(0),
        modified: mtime(p),
        slot,
        thumbnail,
    }
}

/// Copies every save and state for a game into Backups/<console>/<stem>/<timestamp>/.
pub fn backup(
    paths: &Paths,
    console: &ConsoleDef,
    file_name: &str,
    label: &str,
) -> Result<Option<Backup>> {
    let files = list(paths, console, file_name);
    if files.is_empty() {
        return Ok(None);
    }
    let stem = rom_stem(file_name);
    let id = crate::db::stamp(crate::db::now());
    let mut dir = paths.backup_dir(console, &stem).join(&id);
    let mut n = 1;
    while dir.exists() {
        n += 1;
        dir = paths.backup_dir(console, &stem).join(format!("{id}-{n}"));
    }
    fs::create_dir_all(dir.join("saves"))?;
    fs::create_dir_all(dir.join("states"))?;
    let mut size = 0;
    for f in &files {
        let sub = if f.kind == "save" { "saves" } else { "states" };
        let src = PathBuf::from(&f.path);
        fs::copy(&src, dir.join(sub).join(&f.name))?;
        size += f.size;
        if let Some(t) = &f.thumbnail {
            let t = PathBuf::from(t);
            if let Some(n) = t.file_name() {
                let _ = fs::copy(&t, dir.join(sub).join(n));
            }
        }
    }
    fs::write(dir.join("label.txt"), label)?;
    Ok(Some(Backup {
        id: dir.file_name().unwrap().to_string_lossy().into(),
        path: dir.display().to_string(),
        created: mtime(&dir),
        files: files.len(),
        size,
        label: label.to_string(),
    }))
}

pub fn list_backups(paths: &Paths, console: &ConsoleDef, file_name: &str) -> Vec<Backup> {
    let base = paths.backup_dir(console, &rom_stem(file_name));
    let Ok(rd) = fs::read_dir(&base) else {
        return vec![];
    };
    let mut v: Vec<Backup> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let p = e.path();
            let files: Vec<PathBuf> = ["saves", "states"]
                .iter()
                .filter_map(|s| fs::read_dir(p.join(s)).ok())
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|f| f.extension().map_or(true, |x| x != "png"))
                .collect();
            Backup {
                id: e.file_name().to_string_lossy().into(),
                path: p.display().to_string(),
                created: mtime(&p),
                files: files.len(),
                size: files
                    .iter()
                    .filter_map(|f| fs::metadata(f).ok())
                    .map(|m| m.len())
                    .sum(),
                label: fs::read_to_string(p.join("label.txt"))
                    .unwrap_or_else(|_| "Manual backup".into()),
            }
        })
        .collect();
    v.sort_by(|a, b| b.id.cmp(&a.id));
    v
}

/// Restores a backup. The current saves are backed up first ("Before restore"), so a restore
/// can always be undone.
pub fn restore(
    paths: &Paths,
    console: &ConsoleDef,
    file_name: &str,
    backup_id: &str,
) -> Result<Option<Backup>> {
    if backup_id.contains('/') || backup_id.contains('\\') || backup_id.contains("..") {
        return Err(AppError::msg("Invalid backup."));
    }
    let src = paths
        .backup_dir(console, &rom_stem(file_name))
        .join(backup_id);
    if !src.is_dir() {
        return Err(AppError::msg("That backup no longer exists."));
    }
    let safety = backup(paths, console, file_name, "Before restore")?;
    for (sub, dest) in [
        ("saves", paths.save_dir(console)),
        ("states", paths.state_dir(console)),
    ] {
        fs::create_dir_all(&dest)?;
        if let Ok(rd) = fs::read_dir(src.join(sub)) {
            for e in rd.flatten() {
                let to = dest.join(e.file_name());
                let tmp = dest.join(format!("{}.retrogg-part", e.file_name().to_string_lossy()));
                fs::copy(e.path(), &tmp)?;
                fs::rename(&tmp, &to)?;
            }
        }
    }
    Ok(safety)
}

/// Saves made before retroGG managed RetroArch's folders: copy them (never move) into
/// retroGG/Saves the first time the game is launched, if retroGG has none yet.
pub fn adopt_legacy(
    legacy_dirs: &[PathBuf],
    paths: &Paths,
    console: &ConsoleDef,
    file_name: &str,
) -> Result<usize> {
    let stem = rom_stem(file_name);
    if !list(paths, console, file_name).is_empty() {
        return Ok(0);
    }
    let mut copied = 0;
    for dir in legacy_dirs {
        // RetroArch may sort saves into per-core or per-content subfolders.
        let mut dirs = vec![dir.clone()];
        if let Ok(rd) = fs::read_dir(dir) {
            dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
        }
        for d in dirs {
            for p in matching(&d, &stem) {
                let name = p.file_name().unwrap();
                let is_state = name.to_string_lossy().contains(".state");
                let dest_dir = if is_state {
                    paths.state_dir(console)
                } else {
                    paths.save_dir(console)
                };
                let dest = dest_dir.join(name);
                if !dest.exists() {
                    fs::create_dir_all(&dest_dir)?;
                    fs::copy(&p, &dest)?;
                    copied += 1;
                }
            }
        }
    }
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consoles;

    #[test]
    fn list_backup_restore_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::at(tmp.path().to_path_buf());
        p.ensure().unwrap();
        let snes = consoles::by_id("snes").unwrap();
        let file = "Super Game (USA).sfc";
        fs::write(p.save_dir(snes).join("Super Game (USA).srm"), b"v1").unwrap();
        fs::write(p.state_dir(snes).join("Super Game (USA).state1"), b"s1").unwrap();
        fs::write(p.save_dir(snes).join("Super Game 2 (USA).srm"), b"other").unwrap();

        let l = list(&p, snes, file);
        assert_eq!(l.len(), 2, "must not pick up another game's save");
        assert_eq!(l.iter().find(|f| f.kind == "state").unwrap().slot, Some(1));

        let b = backup(&p, snes, file, "Manual backup").unwrap().unwrap();
        fs::write(p.save_dir(snes).join("Super Game (USA).srm"), b"v2").unwrap();
        let safety = restore(&p, snes, file, &b.id).unwrap();
        assert!(safety.is_some(), "restore makes a safety backup first");
        assert_eq!(
            fs::read(p.save_dir(snes).join("Super Game (USA).srm")).unwrap(),
            b"v1"
        );
        assert!(list_backups(&p, snes, file).len() >= 2);
        assert!(restore(&p, snes, file, "../../etc").is_err());
    }

    #[test]
    fn adopts_old_saves_by_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::at(tmp.path().join("r"));
        p.ensure().unwrap();
        let legacy = tmp.path().join("ra/saves/Snes9x");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("Game.srm"), b"old").unwrap();
        let snes = consoles::by_id("snes").unwrap();
        let n = adopt_legacy(&[tmp.path().join("ra/saves")], &p, snes, "Game.sfc").unwrap();
        assert_eq!(n, 1);
        assert!(legacy.join("Game.srm").exists(), "original stays");
        assert!(p.save_dir(snes).join("Game.srm").exists());
    }
}
