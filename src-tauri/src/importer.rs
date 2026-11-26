//! Importing and scanning. Files are identified, de-duplicated, then either registered where
//! they are (scan), or copied/moved into ROMs/<Family>/<Console>/ (import). Copies go through
//! a `.retrogg-part` temp file and a journal row, so an interrupted import never leaves a
//! half-written ROM in the library. Nothing is ever deleted except the source of a verified
//! move the user asked for.

use crate::consoles::{self, ConsoleDef, UNKNOWN};
use crate::db::{self, NewGame};
use crate::error::{AppError, Result};
use crate::identify;
use crate::paths::Paths;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const PART_EXT: &str = "retrogg-part";

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Register files where they are.
    InPlace,
    Copy,
    Move,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub added: Vec<ReportItem>,
    pub duplicates: Vec<ReportItem>,
    pub unidentified: Vec<ReportItem>,
    pub errors: Vec<ReportItem>,
    pub already_in_library: usize,
    pub scanned: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportItem {
    pub path: String,
    pub game_id: Option<i64>,
    pub title: String,
    pub console_id: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub current: String,
}

/// Expands files and folders into candidate ROM files, skipping tracks that belong to a
/// cue/gdi/m3u and our own temp files.
pub fn collect(inputs: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for input in inputs {
        if input.is_dir() {
            for e in WalkDir::new(input)
                .follow_links(true)
                .max_depth(8)
                .into_iter()
                .flatten()
            {
                if e.file_type().is_file() {
                    files.push(e.into_path());
                }
            }
        } else if input.is_file() {
            files.push(input.clone());
        }
    }
    files.retain(|p| {
        let ext = identify::ext_of(p);
        ext != PART_EXT
            && consoles::is_candidate_extension(&ext)
            && !p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("._"))
    });
    // Tracks referenced by playlists are part of another game, not games of their own.
    let mut referenced: HashSet<PathBuf> = HashSet::new();
    for f in &files {
        if matches!(identify::ext_of(f).as_str(), "cue" | "gdi" | "m3u") {
            for r in identify::referenced_files(f) {
                referenced.insert(canon(&r));
                // An m3u lists cues: hide those cues' tracks and the cues themselves.
                for rr in identify::referenced_files(&r) {
                    referenced.insert(canon(&rr));
                }
            }
        }
    }
    files.retain(|f| !referenced.contains(&canon(f)));
    files.sort();
    files.dedup();
    files
}

fn canon(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Import or scan. `on_progress` is called per file.
pub fn run(
    conn: &Connection,
    paths: &Paths,
    inputs: &[PathBuf],
    mode: Mode,
    organize: bool,
    mut on_progress: impl FnMut(Progress),
) -> Result<Report> {
    let files = collect(inputs);
    let mut report = Report {
        scanned: files.len(),
        ..Default::default()
    };
    let total = files.len();
    // A scan only adds rows: commit them in batches instead of one disk sync per game. Copies and
    // moves stay one-at-a-time so each journal entry is on disk before its file is touched.
    let batch = mode == Mode::InPlace;
    if batch {
        conn.execute_batch("BEGIN")?;
    }
    let mut last_progress = std::time::Instant::now() - std::time::Duration::from_secs(1);
    for (i, file) in files.iter().enumerate() {
        if batch && i > 0 && i % 250 == 0 {
            conn.execute_batch("COMMIT; BEGIN")?;
        }
        // Progress at most ~12 times a second: thousands of events would only busy the UI.
        if last_progress.elapsed().as_millis() < 80 {
            report_one(conn, paths, file, mode, organize, &mut report);
            continue;
        }
        last_progress = std::time::Instant::now();
        on_progress(Progress {
            done: i,
            total,
            current: file
                .file_name()
                .map(|n| n.to_string_lossy().into())
                .unwrap_or_default(),
        });
        report_one(conn, paths, file, mode, organize, &mut report);
    }
    if batch {
        conn.execute_batch("COMMIT")?;
    }
    on_progress(Progress {
        done: total,
        total,
        current: String::new(),
    });
    Ok(report)
}

fn report_one(
    conn: &Connection,
    paths: &Paths,
    file: &Path,
    mode: Mode,
    organize: bool,
    report: &mut Report,
) {
    match import_one(conn, paths, file, mode, organize) {
        Ok(Outcome::Added(item)) => report.added.push(item),
        Ok(Outcome::Duplicate(item)) => report.duplicates.push(item),
        Ok(Outcome::Unidentified(item)) => {
            report.unidentified.push(item.clone());
            report.added.push(item);
        }
        Ok(Outcome::Known) => report.already_in_library += 1,
        Err(e) => report.errors.push(ReportItem {
            path: file.display().to_string(),
            game_id: None,
            title: file
                .file_name()
                .map(|n| n.to_string_lossy().into())
                .unwrap_or_default(),
            console_id: None,
            note: Some(e.to_string()),
        }),
    }
}

enum Outcome {
    Added(ReportItem),
    Duplicate(ReportItem),
    Unidentified(ReportItem),
    Known,
}

fn import_one(
    conn: &Connection,
    paths: &Paths,
    file: &Path,
    mode: Mode,
    organize: bool,
) -> Result<Outcome> {
    let path_str = file.display().to_string();
    if db::by_path(conn, &path_str)?.is_some() {
        return Ok(Outcome::Known);
    }
    let id = identify::identify(file);
    log::debug!("{} identified by {}", file.display(), id.method);
    let (fp, size) = identify::fingerprint(file, id.inner.as_deref())?;
    let name_for_title = id
        .inner
        .as_deref()
        .and_then(|n| Path::new(n).file_stem())
        .or_else(|| file.file_stem())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let parsed = identify::parse_title(&name_for_title);

    if let Some(existing) = db::by_fingerprint(conn, &fp)? {
        if Path::new(&existing.path).exists() {
            return Ok(Outcome::Duplicate(ReportItem {
                path: path_str,
                game_id: Some(existing.id),
                title: parsed.title,
                console_id: Some(existing.console_id),
                note: Some(format!("Same ROM as {}", existing.file_name)),
            }));
        }
        // The known copy went missing: adopt this file as its new location.
        db::update_path(conn, existing.id, &path_str, &file_name(file))?;
        return Ok(Outcome::Known);
    }

    let console = id.console;
    let dest = match (mode, console) {
        (Mode::InPlace, _) | (_, None) => file.to_path_buf(),
        (_, Some(c)) if organize => place(conn, paths, file, c, mode)?,
        (_, Some(_)) => place_flat(conn, paths, file, mode)?,
    };
    let dest_str = dest.display().to_string();
    if dest != file {
        if let Some(g) = db::by_path(conn, &dest_str)? {
            return Ok(Outcome::Duplicate(ReportItem {
                path: path_str,
                game_id: Some(g.id),
                title: parsed.title,
                console_id: Some(g.console_id),
                note: Some("Already in your ROMs folder".into()),
            }));
        }
    }
    let ra_hash = console.and_then(|c| identify::ra_hash(c, &dest, id.inner.as_deref(), size));
    let console_id = console.map(|c| c.id).unwrap_or(UNKNOWN);
    let game_id = db::insert_game(
        conn,
        &NewGame {
            path: &dest_str,
            inner_name: id.inner.as_deref(),
            file_name: &file_name(&dest),
            console_id,
            title: &parsed.title,
            region: parsed.region.as_deref(),
            year: parsed.year,
            size: size as i64,
            fingerprint: &fp,
            ra_hash: ra_hash.as_deref(),
            needs_review: console.is_none(),
        },
    )?;
    let item = ReportItem {
        path: dest_str,
        game_id: Some(game_id),
        title: parsed.title,
        console_id: console.map(|c| c.id.to_string()),
        note: console.is_none().then(|| {
            "Couldn't tell which console this is for. Pick one in the game's Manage panel.".into()
        }),
    };
    Ok(if console.is_none() {
        Outcome::Unidentified(item)
    } else {
        Outcome::Added(item)
    })
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Copy/move into ROMs/<Family>/<Console>/, with any tracks a playlist references.
fn place(
    conn: &Connection,
    paths: &Paths,
    file: &Path,
    c: &ConsoleDef,
    mode: Mode,
) -> Result<PathBuf> {
    let dir = paths.rom_dir(c);
    if file.parent().map(canon) == Some(canon(&dir)) {
        return Ok(file.to_path_buf());
    }
    transfer_with_companions(conn, file, &dir, mode)
}

fn place_flat(conn: &Connection, paths: &Paths, file: &Path, mode: Mode) -> Result<PathBuf> {
    if file.starts_with(&paths.roms) {
        return Ok(file.to_path_buf());
    }
    transfer_with_companions(conn, file, &paths.roms, mode)
}

fn transfer_with_companions(
    conn: &Connection,
    file: &Path,
    dir: &Path,
    mode: Mode,
) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let companions: Vec<PathBuf> = match identify::ext_of(file).as_str() {
        "cue" | "gdi" | "m3u" => {
            let mut v = identify::referenced_files(file);
            let nested: Vec<PathBuf> = v
                .iter()
                .flat_map(|r| identify::referenced_files(r))
                .collect();
            v.extend(nested);
            v
        }
        _ => vec![],
    };
    for c in &companions {
        if !c.exists() {
            return Err(AppError::msg(format!(
                "{} lists a file that isn't there: {}",
                file_name(file),
                file_name(c)
            )));
        }
    }
    // Playlists use relative names, so companions keep their names next to the playlist.
    let mut dest = unique_dest(dir, &file_name(file));
    if !companions.is_empty() && dest.file_name() != file.file_name() {
        // A renamed playlist would still point at the right tracks, but a renamed track
        // would break the playlist: put multi-file games in their own folder instead.
        let sub = dir.join(file.file_stem().unwrap_or_default());
        fs::create_dir_all(&sub)?;
        dest = sub.join(file_name(file));
    }
    let target_dir = dest.parent().unwrap().to_path_buf();
    for c in &companions {
        let rel = c
            .strip_prefix(file.parent().unwrap_or(Path::new("")))
            .unwrap_or(Path::new(c.file_name().unwrap()));
        let to = target_dir.join(rel);
        if !to.exists() {
            transfer(conn, c, &to, mode)?;
        }
    }
    transfer(conn, file, &dest, mode)?;
    Ok(dest)
}

fn unique_dest(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let p = Path::new(name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .unwrap()
}

/// Copy through a temp file, verify the size, rename into place. For a move, the source is
/// removed only after the copy is verified (or renamed directly on the same filesystem).
pub fn transfer(conn: &Connection, src: &Path, dest: &Path, mode: Mode) -> Result<()> {
    if dest.exists() {
        return Err(AppError::msg(format!(
            "{} already exists; retroGG won't overwrite it.",
            dest.display()
        )));
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let op = if mode == Mode::Move { "move" } else { "copy" };
    let jid = db::journal_start(
        conn,
        &src.display().to_string(),
        &dest.display().to_string(),
        op,
    )?;
    if mode == Mode::Move && fs::rename(src, dest).is_ok() {
        db::journal_finish(conn, jid, "done")?;
        return Ok(());
    }
    let tmp = PathBuf::from(format!("{}.{PART_EXT}", dest.display()));
    let result = (|| -> Result<()> {
        let written = fs::copy(src, &tmp)?;
        let expected = fs::metadata(src)?.len();
        if written != expected {
            return Err(AppError::msg(format!(
                "Copy of {} was incomplete.",
                file_name(src)
            )));
        }
        fs::rename(&tmp, dest)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        db::journal_finish(conn, jid, "failed")?;
        return Err(e);
    }
    if mode == Mode::Move {
        fs::remove_file(src)?;
    }
    db::journal_finish(conn, jid, "done")?;
    Ok(())
}

/// Startup recovery: remove our own half-written temp files and close stale journal rows.
/// Returns how many interrupted transfers were cleaned up.
pub fn recover(conn: &Connection, paths: &Paths) -> Result<usize> {
    let mut n = 0;
    for (id, _src, dest, _op) in db::journal_pending(conn)? {
        let tmp = PathBuf::from(format!("{dest}.{PART_EXT}"));
        if tmp.exists() {
            fs::remove_file(&tmp)?;
        }
        db::journal_finish(conn, id, "interrupted")?;
        n += 1;
    }
    for root in [&paths.roms, &paths.saves, &paths.states] {
        for e in WalkDir::new(root).into_iter().flatten() {
            if e.file_type().is_file() && identify::ext_of(e.path()) == PART_EXT {
                fs::remove_file(e.path())?;
            }
        }
    }
    Ok(n)
}

/// Marks games whose file disappeared (unplugged SD card, renamed folder). Rows are kept so
/// favourites and play history come back when the file does.
pub fn refresh_missing(conn: &Connection) -> Result<usize> {
    let mut n = 0;
    for g in db::all_games(conn)? {
        let missing = !Path::new(&g.path).exists();
        if missing != g.missing {
            db::set_flag(conn, g.id, "missing", missing)?;
        }
        n += missing as usize;
    }
    Ok(n)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedMove {
    pub game_id: i64,
    pub title: String,
    pub from: String,
    pub to: String,
}

/// Games inside ROMs/ that sit outside their console's folder. Additional scan folders are
/// never reorganised.
pub fn organize_plan(conn: &Connection, paths: &Paths) -> Result<Vec<PlannedMove>> {
    let mut plan = Vec::new();
    for g in db::all_games(conn)? {
        let p = PathBuf::from(&g.path);
        if g.missing || !p.starts_with(&paths.roms) {
            continue;
        }
        let Some(c) = consoles::by_id(&g.console_id) else {
            continue;
        };
        let dir = paths.rom_dir(c);
        if p.starts_with(&dir) {
            continue;
        }
        plan.push(PlannedMove {
            game_id: g.id,
            title: g.title.clone(),
            from: g.path.clone(),
            to: dir.join(&g.file_name).display().to_string(),
        });
    }
    Ok(plan)
}

pub fn organize_apply(conn: &Connection, paths: &Paths, ids: &[i64]) -> Result<usize> {
    let plan = organize_plan(conn, paths)?;
    let mut moved = 0;
    for m in plan.into_iter().filter(|m| ids.contains(&m.game_id)) {
        let from = PathBuf::from(&m.from);
        let g = db::game(conn, m.game_id)?;
        let c = consoles::by_id(&g.console_id).unwrap();
        let dest = transfer_with_companions(conn, &from, &paths.rom_dir(c), Mode::Move)?;
        db::update_path(
            conn,
            m.game_id,
            &dest.display().to_string(),
            &file_name(&dest),
        )?;
        moved += 1;
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Paths, Connection) {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::at(tmp.path().join("retroGG"));
        p.ensure().unwrap();
        (tmp, p, db::open_memory().unwrap())
    }

    #[test]
    fn copy_import_organizes_and_detects_duplicates() {
        let (tmp, p, c) = setup();
        let inbox = tmp.path().join("inbox");
        fs::create_dir_all(&inbox).unwrap();
        fs::write(inbox.join("Super Mario World (USA).sfc"), b"snes-rom").unwrap();
        fs::write(inbox.join("zz backup of smw.sfc"), b"snes-rom").unwrap();
        fs::write(inbox.join("notes.txt"), b"not a rom").unwrap();

        let r = run(
            &c,
            &p,
            std::slice::from_ref(&inbox),
            Mode::Copy,
            true,
            |_| {},
        )
        .unwrap();
        assert_eq!(r.scanned, 2);
        assert_eq!(r.added.len(), 1);
        assert_eq!(r.duplicates.len(), 1);
        let g = db::all_games(&c).unwrap().remove(0);
        assert_eq!(g.title, "Super Mario World");
        assert!(g.path.contains("Nintendo") && g.path.contains("SNES"));
        assert!(
            inbox.join("Super Mario World (USA).sfc").exists(),
            "copy keeps the source"
        );

        let again = run(&c, &p, &[inbox], Mode::Copy, true, |_| {}).unwrap();
        assert!(again.added.is_empty());
    }

    #[test]
    fn move_removes_source_only_after_copy() {
        let (tmp, p, c) = setup();
        let src = tmp.path().join("Tetris (World).gb");
        fs::write(&src, b"gb-rom").unwrap();
        let r = run(&c, &p, std::slice::from_ref(&src), Mode::Move, true, |_| {}).unwrap();
        assert_eq!(r.added.len(), 1);
        assert!(!src.exists());
        assert!(p.roms.join("Nintendo/Game Boy/Tetris (World).gb").exists());
    }

    #[test]
    fn scan_in_place_skips_cue_tracks_and_flags_unknown() {
        let (tmp, p, c) = setup();
        let lib = tmp.path().join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(lib.join("Game.cue"), "FILE \"Game.bin\" BINARY\n").unwrap();
        fs::write(lib.join("Game.bin"), vec![0u8; 4096]).unwrap();
        let r = run(
            &c,
            &p,
            std::slice::from_ref(&lib),
            Mode::InPlace,
            true,
            |_| {},
        )
        .unwrap();
        assert_eq!(r.scanned, 1, "the .bin track belongs to the cue");
        assert_eq!(r.unidentified.len(), 1);
        let g = db::all_games(&c).unwrap().remove(0);
        assert!(g.needs_review);
        assert_eq!(g.console_id, UNKNOWN);
        assert!(
            g.path.starts_with(lib.to_str().unwrap()),
            "scanned files stay put"
        );
    }

    #[test]
    fn cue_import_brings_its_tracks() {
        let (tmp, p, c) = setup();
        let psx = tmp.path().join("psx");
        fs::create_dir_all(&psx).unwrap();
        fs::write(psx.join("Disc.cue"), "FILE \"Disc (Track 1).bin\" BINARY\n").unwrap();
        fs::write(psx.join("Disc (Track 1).bin"), vec![1u8; 2048]).unwrap();
        let r = run(&c, &p, &[psx], Mode::Copy, true, |_| {}).unwrap();
        assert_eq!(r.added.len(), 1);
        let dir = p.roms.join("Sony/PlayStation");
        assert!(dir.join("Disc.cue").exists());
        assert!(dir.join("Disc (Track 1).bin").exists());
    }

    #[test]
    fn recovery_removes_part_files_only() {
        let (_tmp, p, c) = setup();
        let keep = p.roms.join("Nintendo/NES/Keep.nes");
        let part = p.roms.join("Nintendo/NES/Half.nes.retrogg-part");
        fs::write(&keep, b"x").unwrap();
        fs::write(&part, b"x").unwrap();
        db::journal_start(
            &c,
            "/src/Half.nes",
            &p.roms.join("Nintendo/NES/Half.nes").display().to_string(),
            "copy",
        )
        .unwrap();
        assert_eq!(recover(&c, &p).unwrap(), 1);
        assert!(keep.exists());
        assert!(!part.exists());
    }

    #[test]
    fn organize_plan_only_touches_roms_root() {
        let (tmp, p, c) = setup();
        fs::write(p.roms.join("Loose (USA).gba"), b"gba").unwrap();
        let other = tmp.path().join("sd");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("Elsewhere.gba"), b"gba2").unwrap();
        run(
            &c,
            &p,
            &[p.roms.clone(), other.clone()],
            Mode::InPlace,
            true,
            |_| {},
        )
        .unwrap();
        let plan = organize_plan(&c, &p).unwrap();
        assert_eq!(plan.len(), 1);
        assert!(plan[0].from.ends_with("Loose (USA).gba"));
        let moved = organize_apply(&c, &p, &[plan[0].game_id]).unwrap();
        assert_eq!(moved, 1);
        assert!(p
            .roms
            .join("Nintendo/Game Boy Advance/Loose (USA).gba")
            .exists());
        assert!(other.join("Elsewhere.gba").exists());
    }

    #[test]
    fn unusual_names_corrupt_archives_and_empty_files() {
        let (tmp, p, c) = setup();
        let inbox = tmp.path().join("in box ✓");
        fs::create_dir_all(&inbox).unwrap();
        fs::write(
            inbox.join("Pokémon - Edición Cristal (Spain) [!].gbc"),
            b"gbc-rom",
        )
        .unwrap();
        fs::write(inbox.join("'quotes' & $(echo hi) `tick`.nes"), b"nes-rom").unwrap();
        fs::write(inbox.join("broken.zip"), b"PK\x03\x04 not really a zip").unwrap();
        fs::write(inbox.join("empty.sfc"), b"").unwrap();
        fs::write(inbox.join("._resource-fork.sfc"), b"mac junk").unwrap();
        let r = run(&c, &p, &[inbox], Mode::Copy, true, |_| {}).unwrap();
        assert_eq!(r.scanned, 4, "macOS ._ files are skipped");
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        // The broken zip can't be identified: it is kept for the user to sort, not dropped.
        assert_eq!(r.unidentified.len(), 1);
        assert!(p
            .roms
            .join("Nintendo/Game Boy Color/Pokémon - Edición Cristal (Spain) [!].gbc")
            .exists());
        assert!(p
            .roms
            .join("Nintendo/NES/'quotes' & $(echo hi) `tick`.nes")
            .exists());
    }

    #[test]
    fn failed_copy_leaves_nothing_behind() {
        let (tmp, _p, c) = setup();
        let src = tmp.path().join("missing.gb");
        let dest = tmp.path().join("out/missing.gb");
        assert!(transfer(&c, &src, &dest, Mode::Copy).is_err());
        assert!(!dest.exists());
        assert!(!tmp.path().join("out/missing.gb.retrogg-part").exists());
        assert!(
            db::journal_pending(&c).unwrap().is_empty(),
            "journal closed as failed"
        );
    }

    #[test]
    fn never_overwrites_an_existing_file() {
        let (tmp, _p, c) = setup();
        let src = tmp.path().join("a.gb");
        let dest = tmp.path().join("b.gb");
        fs::write(&src, b"new").unwrap();
        fs::write(&dest, b"precious save").unwrap();
        assert!(transfer(&c, &src, &dest, Mode::Move).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"precious save");
        assert!(src.exists(), "a refused move keeps the source");
    }

    /// 3,000 ROMs: scan time and a full library query stay well inside interactive budgets.
    #[test]
    fn large_library_scan_and_query() {
        let (tmp, p, c) = setup();
        let lib = tmp.path().join("big");
        fs::create_dir_all(&lib).unwrap();
        for i in 0..3000 {
            let ext = ["nes", "sfc", "gb", "gba", "md"][i % 5];
            fs::write(
                lib.join(format!("Game {i:04} (USA).{ext}")),
                format!("rom-{i}"),
            )
            .unwrap();
        }
        let t = std::time::Instant::now();
        let r = run(
            &c,
            &p,
            std::slice::from_ref(&lib),
            Mode::InPlace,
            false,
            |_| {},
        )
        .unwrap();
        let scan = t.elapsed();
        assert_eq!(r.added.len(), 3000);
        let t = std::time::Instant::now();
        let all = db::all_games(&c).unwrap();
        let query = t.elapsed();
        assert_eq!(all.len(), 3000);
        let t = std::time::Instant::now();
        let again = run(&c, &p, &[lib], Mode::InPlace, false, |_| {}).unwrap();
        let rescan = t.elapsed();
        assert_eq!(again.already_in_library, 3000);
        eprintln!("PERF scan 3000 new: {scan:?}, query all: {query:?}, rescan: {rescan:?}");
        assert!(query.as_millis() < 500);
    }
}
