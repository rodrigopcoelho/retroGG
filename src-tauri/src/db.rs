//! SQLite library database: games, play sessions and the import journal.

use crate::error::Result;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::Path;

const SCHEMA_VERSION: i64 = 1;

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    migrate(&conn)?;
    Ok(conn)
}

/// Opens the library and keeps it recoverable. A healthy database gets a daily snapshot in
/// `snapshots` (newest 5 kept). A damaged one is set aside (never deleted) and replaced by the
/// newest snapshot, or by an empty library that the next scan refills from the ROM folders.
/// Returns a message for the user when a recovery happened.
pub fn open_safely(path: &Path, snapshots: &Path) -> Result<(Connection, Option<String>)> {
    let healthy = open(path).and_then(|c| {
        let r: String = c.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if r == "ok" {
            Ok(c)
        } else {
            Err(crate::error::AppError::msg(r))
        }
    });
    match healthy {
        Ok(c) => {
            if let Err(e) = snapshot(&c, snapshots) {
                log::warn!("library snapshot failed: {e}");
            }
            Ok((c, None))
        }
        Err(e) => {
            log::error!("library database damaged: {e}");
            let kept = path.with_extension(format!("db.damaged-{}", stamp(now())));
            std::fs::rename(path, &kept)?;
            for ext in ["db-wal", "db-shm"] {
                let _ = std::fs::rename(path.with_extension(ext), kept.with_extension(ext));
            }
            let newest = newest_snapshot(snapshots);
            if let Some(snap) = &newest {
                std::fs::copy(snap, path)?;
            }
            let c = open(path)?;
            let msg = match newest {
                Some(s) => format!(
                    "Your library file was damaged, so retroGG restored the copy from {}. The damaged file is kept as {}.",
                    s.file_stem().map(|n| n.to_string_lossy().replace("library-", "")).unwrap_or_default(),
                    kept.display()
                ),
                None => format!(
                    "Your library file was damaged and has been set aside as {}. retroGG will rebuild the library from your ROM folders.",
                    kept.display()
                ),
            };
            Ok((c, Some(msg)))
        }
    }
}

fn snapshot(c: &Connection, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let today = dir.join(format!("library-{}.db", &stamp(now())[..8]));
    if today.exists() {
        return Ok(());
    }
    c.execute("VACUUM INTO ?1", [today.to_string_lossy().as_ref()])?;
    let mut all: Vec<_> = std::fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("library-"))
        })
        .collect();
    all.sort();
    while all.len() > 5 {
        let _ = std::fs::remove_file(all.remove(0));
    }
    Ok(())
}

fn newest_snapshot(dir: &Path) -> Option<std::path::PathBuf> {
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("library-"))
        })
        .filter(|p| {
            open(p)
                .and_then(|c| Ok(c.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))?))
                .is_ok_and(|r| r == "ok")
        })
        .collect();
    all.sort();
    all.pop()
}

#[cfg(test)]
pub fn open_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<()> {
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v < 1 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS games (
                id              INTEGER PRIMARY KEY,
                path            TEXT NOT NULL UNIQUE,
                inner_name      TEXT,
                file_name       TEXT NOT NULL,
                console_id      TEXT NOT NULL,
                title           TEXT NOT NULL,
                sort_title      TEXT NOT NULL,
                region          TEXT,
                year            INTEGER,
                developer       TEXT,
                publisher       TEXT,
                genre           TEXT,
                description     TEXT,
                cover_path      TEXT,
                size            INTEGER NOT NULL DEFAULT 0,
                fingerprint     TEXT NOT NULL,
                ra_hash         TEXT,
                ra_game_id      INTEGER,
                ra_total        INTEGER,
                ra_unlocked     INTEGER,
                ra_unlocked_hc  INTEGER,
                ra_points       INTEGER,
                ra_cache        TEXT,
                ra_synced_at    INTEGER,
                favorite        INTEGER NOT NULL DEFAULT 0,
                completed       INTEGER NOT NULL DEFAULT 0,
                core_override   TEXT,
                needs_review    INTEGER NOT NULL DEFAULT 0,
                missing         INTEGER NOT NULL DEFAULT 0,
                metadata_state  INTEGER NOT NULL DEFAULT 0,
                user_edited     INTEGER NOT NULL DEFAULT 0,
                added_at        INTEGER NOT NULL,
                last_played     INTEGER,
                play_count      INTEGER NOT NULL DEFAULT 0,
                playtime        INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_games_fp ON games(fingerprint);
            CREATE INDEX IF NOT EXISTS idx_games_console ON games(console_id);

            CREATE TABLE IF NOT EXISTS sessions (
                id          INTEGER PRIMARY KEY,
                game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                started_at  INTEGER NOT NULL,
                seconds     INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS import_journal (
                id          INTEGER PRIMARY KEY,
                src         TEXT NOT NULL,
                dest        TEXT NOT NULL,
                op          TEXT NOT NULL,
                state       TEXT NOT NULL,
                created_at  INTEGER NOT NULL
            );
            "#,
        )?;
    }
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    Ok(())
}

/// "20261125-203015" (UTC) for folder names that sort by time.
pub fn stamp(ts: i64) -> String {
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let days = ts.div_euclid(86_400);
    let secs = ts.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: i64,
    pub path: String,
    pub inner_name: Option<String>,
    pub file_name: String,
    pub console_id: String,
    pub title: String,
    pub region: Option<String>,
    pub year: Option<i64>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub description: Option<String>,
    pub cover_path: Option<String>,
    pub size: i64,
    pub fingerprint: String,
    pub ra_hash: Option<String>,
    pub ra_game_id: Option<i64>,
    pub ra_total: Option<i64>,
    pub ra_unlocked: Option<i64>,
    pub ra_unlocked_hc: Option<i64>,
    pub ra_points: Option<i64>,
    pub ra_synced_at: Option<i64>,
    pub favorite: bool,
    pub completed: bool,
    pub core_override: Option<String>,
    pub needs_review: bool,
    pub missing: bool,
    pub metadata_state: i64,
    pub added_at: i64,
    pub last_played: Option<i64>,
    pub play_count: i64,
    pub playtime: i64,
}

const COLS: &str = "id, path, inner_name, file_name, console_id, title, region, year, developer, publisher, genre, \
    description, cover_path, size, fingerprint, ra_hash, ra_game_id, ra_total, ra_unlocked, ra_unlocked_hc, ra_points, \
    ra_synced_at, favorite, completed, core_override, needs_review, missing, metadata_state, added_at, last_played, \
    play_count, playtime";

fn row_to_game(r: &Row) -> rusqlite::Result<Game> {
    Ok(Game {
        id: r.get(0)?,
        path: r.get(1)?,
        inner_name: r.get(2)?,
        file_name: r.get(3)?,
        console_id: r.get(4)?,
        title: r.get(5)?,
        region: r.get(6)?,
        year: r.get(7)?,
        developer: r.get(8)?,
        publisher: r.get(9)?,
        genre: r.get(10)?,
        description: r.get(11)?,
        cover_path: r.get(12)?,
        size: r.get(13)?,
        fingerprint: r.get(14)?,
        ra_hash: r.get(15)?,
        ra_game_id: r.get(16)?,
        ra_total: r.get(17)?,
        ra_unlocked: r.get(18)?,
        ra_unlocked_hc: r.get(19)?,
        ra_points: r.get(20)?,
        ra_synced_at: r.get(21)?,
        favorite: r.get::<_, i64>(22)? != 0,
        completed: r.get::<_, i64>(23)? != 0,
        core_override: r.get(24)?,
        needs_review: r.get::<_, i64>(25)? != 0,
        missing: r.get::<_, i64>(26)? != 0,
        metadata_state: r.get(27)?,
        added_at: r.get(28)?,
        last_played: r.get(29)?,
        play_count: r.get(30)?,
        playtime: r.get(31)?,
    })
}

pub fn sort_title(title: &str) -> String {
    let t = title.trim().to_lowercase();
    for art in ["the ", "a ", "an "] {
        if let Some(rest) = t.strip_prefix(art) {
            return rest.to_string();
        }
    }
    t
}

pub struct NewGame<'a> {
    pub path: &'a str,
    pub inner_name: Option<&'a str>,
    pub file_name: &'a str,
    pub console_id: &'a str,
    pub title: &'a str,
    pub region: Option<&'a str>,
    pub year: Option<i64>,
    pub size: i64,
    pub fingerprint: &'a str,
    pub ra_hash: Option<&'a str>,
    pub needs_review: bool,
}

pub fn insert_game(conn: &Connection, g: &NewGame) -> Result<i64> {
    conn.execute(
        "INSERT INTO games (path, inner_name, file_name, console_id, title, sort_title, region, year, size, fingerprint, ra_hash, needs_review, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            g.path, g.inner_name, g.file_name, g.console_id, g.title, sort_title(g.title), g.region, g.year, g.size,
            g.fingerprint, g.ra_hash, g.needs_review as i64, now()
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn all_games(conn: &Connection) -> Result<Vec<Game>> {
    let mut st = conn.prepare(&format!("SELECT {COLS} FROM games ORDER BY sort_title"))?;
    let rows = st.query_map([], row_to_game)?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn game(conn: &Connection, id: i64) -> Result<Game> {
    conn.query_row(
        &format!("SELECT {COLS} FROM games WHERE id = ?1"),
        [id],
        row_to_game,
    )
    .optional()?
    .ok_or_else(|| crate::error::AppError::msg("That game is no longer in your library."))
}

pub fn by_path(conn: &Connection, path: &str) -> Result<Option<Game>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLS} FROM games WHERE path = ?1"),
            [path],
            row_to_game,
        )
        .optional()?)
}

pub fn by_fingerprint(conn: &Connection, fp: &str) -> Result<Option<Game>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLS} FROM games WHERE fingerprint = ?1 LIMIT 1"),
            [fp],
            row_to_game,
        )
        .optional()?)
}

pub fn set_flag(conn: &Connection, id: i64, col: &str, value: bool) -> Result<()> {
    let col = match col {
        "favorite" => "favorite",
        "completed" => "completed",
        "missing" => "missing",
        "needs_review" => "needs_review",
        _ => return Err(crate::error::AppError::msg("Unknown flag")),
    };
    conn.execute(
        &format!("UPDATE games SET {col} = ?1 WHERE id = ?2"),
        params![value as i64, id],
    )?;
    Ok(())
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaPatch {
    pub title: Option<String>,
    pub year: Option<Option<i64>>,
    pub developer: Option<Option<String>>,
    pub publisher: Option<Option<String>>,
    pub genre: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub console_id: Option<String>,
    pub core_override: Option<Option<String>>,
}

/// User edits. Marks the row as edited so automatic metadata never overwrites it.
pub fn apply_patch(conn: &Connection, id: i64, p: &MetaPatch) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    if let Some(t) = &p.title {
        let t = t.trim();
        if !t.is_empty() {
            tx.execute(
                "UPDATE games SET title = ?1, sort_title = ?2 WHERE id = ?3",
                params![t, sort_title(t), id],
            )?;
        }
    }
    if let Some(y) = &p.year {
        tx.execute("UPDATE games SET year = ?1 WHERE id = ?2", params![y, id])?;
    }
    for (col, v) in [
        ("developer", &p.developer),
        ("publisher", &p.publisher),
        ("genre", &p.genre),
        ("description", &p.description),
        ("core_override", &p.core_override),
    ] {
        if let Some(v) = v {
            let v = v
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            tx.execute(
                &format!("UPDATE games SET {col} = ?1 WHERE id = ?2"),
                params![v, id],
            )?;
        }
    }
    if let Some(c) = &p.console_id {
        tx.execute(
            "UPDATE games SET console_id = ?1, needs_review = 0 WHERE id = ?2",
            params![c, id],
        )?;
    }
    tx.execute("UPDATE games SET user_edited = 1 WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}

/// Automatic metadata: fills only empty fields and never touches rows the user edited.
pub struct AutoMeta {
    /// An official name found for the ROM (from a cover match).
    pub title: Option<String>,
    pub region: Option<String>,
    pub year: Option<i64>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub cover_path: Option<String>,
    pub ra_game_id: Option<i64>,
}

pub fn apply_auto_meta(conn: &Connection, id: i64, m: &AutoMeta) -> Result<()> {
    conn.execute(
        "UPDATE games SET
            title      = CASE WHEN user_edited = 1 OR ?8 IS NULL THEN title ELSE ?8 END,
            sort_title = CASE WHEN user_edited = 1 OR ?9 IS NULL THEN sort_title ELSE ?9 END,
            region     = CASE WHEN user_edited = 1 THEN region ELSE COALESCE(?10, region) END,
            year       = CASE WHEN user_edited = 1 THEN year ELSE COALESCE(year, ?1) END,
            developer  = CASE WHEN user_edited = 1 THEN developer ELSE COALESCE(developer, ?2) END,
            publisher  = CASE WHEN user_edited = 1 THEN publisher ELSE COALESCE(publisher, ?3) END,
            genre      = CASE WHEN user_edited = 1 THEN genre ELSE COALESCE(genre, ?4) END,
            cover_path = COALESCE(?5, cover_path),
            ra_game_id = COALESCE(ra_game_id, ?6),
            metadata_state = 1
         WHERE id = ?7",
        params![
            m.year,
            m.developer,
            m.publisher,
            m.genre,
            m.cover_path,
            m.ra_game_id,
            id,
            m.title,
            m.title.as_deref().map(sort_title),
            m.region
        ],
    )?;
    Ok(())
}

pub fn set_ra_progress(
    conn: &Connection,
    id: i64,
    total: i64,
    unlocked: i64,
    unlocked_hc: i64,
    points: Option<i64>,
    cache: Option<&str>,
) -> Result<()> {
    conn.execute(
        "UPDATE games SET ra_total = ?1, ra_unlocked = ?2, ra_unlocked_hc = ?3, ra_points = COALESCE(?4, ra_points),
         ra_cache = COALESCE(?5, ra_cache), ra_synced_at = ?6 WHERE id = ?7",
        params![total, unlocked, unlocked_hc, points, cache, now(), id],
    )?;
    Ok(())
}

pub fn ra_cache(conn: &Connection, id: i64) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT ra_cache FROM games WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?
        .flatten())
}

pub fn record_launch(conn: &Connection, id: i64) -> Result<()> {
    conn.execute(
        "UPDATE games SET last_played = ?1, play_count = play_count + 1 WHERE id = ?2",
        params![now(), id],
    )?;
    Ok(())
}

pub fn record_session(conn: &Connection, id: i64, started_at: i64, seconds: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO sessions (game_id, started_at, seconds) VALUES (?1, ?2, ?3)",
        params![id, started_at, seconds],
    )?;
    conn.execute(
        "UPDATE games SET playtime = playtime + ?1 WHERE id = ?2",
        params![seconds, id],
    )?;
    Ok(())
}

pub fn update_path(conn: &Connection, id: i64, path: &str, file_name: &str) -> Result<()> {
    conn.execute(
        "UPDATE games SET path = ?1, file_name = ?2, missing = 0 WHERE id = ?3",
        params![path, file_name, id],
    )?;
    Ok(())
}

pub fn remove_game(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM games WHERE id = ?1", [id])?;
    Ok(())
}

pub fn journal_start(conn: &Connection, src: &str, dest: &str, op: &str) -> Result<i64> {
    conn.execute(
        "INSERT INTO import_journal (src, dest, op, state, created_at) VALUES (?1, ?2, ?3, 'pending', ?4)",
        params![src, dest, op, now()],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn journal_finish(conn: &Connection, id: i64, state: &str) -> Result<()> {
    conn.execute(
        "UPDATE import_journal SET state = ?1 WHERE id = ?2",
        params![state, id],
    )?;
    Ok(())
}

/// Imports that were still pending when the app last stopped.
pub fn journal_pending(conn: &Connection) -> Result<Vec<(i64, String, String, String)>> {
    let mut st =
        conn.prepare("SELECT id, src, dest, op FROM import_journal WHERE state = 'pending'")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(conn: &Connection, path: &str, fp: &str) -> i64 {
        insert_game(
            conn,
            &NewGame {
                path,
                inner_name: None,
                file_name: "x.sfc",
                console_id: "snes",
                title: "The Test Game",
                region: Some("USA"),
                year: None,
                size: 10,
                fingerprint: fp,
                ra_hash: None,
                needs_review: false,
            },
        )
        .unwrap()
    }

    #[test]
    fn insert_query_and_flags() {
        let c = open_memory().unwrap();
        let id = sample(&c, "/a/x.sfc", "crc:1");
        assert!(by_fingerprint(&c, "crc:1").unwrap().is_some());
        set_flag(&c, id, "favorite", true).unwrap();
        let g = game(&c, id).unwrap();
        assert!(g.favorite);
        assert!(set_flag(&c, id, "title; DROP TABLE games", true).is_err());
    }

    #[test]
    fn auto_meta_never_overwrites_user_edits() {
        let c = open_memory().unwrap();
        let id = sample(&c, "/a/y.sfc", "crc:2");
        apply_patch(
            &c,
            id,
            &MetaPatch {
                developer: Some(Some("Me".into())),
                ..Default::default()
            },
        )
        .unwrap();
        apply_auto_meta(
            &c,
            id,
            &AutoMeta {
                title: Some("Other".into()),
                region: None,
                year: Some(1991),
                developer: Some("Them".into()),
                publisher: None,
                genre: None,
                cover_path: None,
                ra_game_id: Some(5),
            },
        )
        .unwrap();
        let g = game(&c, id).unwrap();
        assert_eq!(g.developer.as_deref(), Some("Me"));
        assert_eq!(g.title, "The Test Game", "an edited game keeps its title");
        assert_eq!(g.year, None);
        assert_eq!(g.ra_game_id, Some(5));
    }

    #[test]
    fn damaged_library_is_set_aside_and_restored() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("library.db");
        let snaps = tmp.path().join("snaps");
        {
            let (c, note) = open_safely(&db, &snaps).unwrap();
            assert!(note.is_none());
            insert_game(
                &c,
                &NewGame {
                    path: "/r/a.sfc",
                    inner_name: None,
                    file_name: "a.sfc",
                    console_id: "snes",
                    title: "A",
                    region: None,
                    year: None,
                    size: 1,
                    fingerprint: "f",
                    ra_hash: None,
                    needs_review: false,
                },
            )
            .unwrap();
        }
        // Snapshot was taken before the insert; take today's again with the game in it.
        std::fs::remove_dir_all(&snaps).unwrap();
        drop(open_safely(&db, &snaps).unwrap());
        // Simulate a crash that scribbled over the file.
        let _ = std::fs::remove_file(tmp.path().join("library.db-wal"));
        std::fs::write(&db, b"SQLite format 3\0 garbage garbage garbage").unwrap();
        let (c, note) = open_safely(&db, &snaps).unwrap();
        assert!(note.unwrap().contains("restored"));
        assert_eq!(all_games(&c).unwrap().len(), 1);
        assert!(std::fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains("damaged")));
    }

    #[test]
    fn stamps_are_civil_dates() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(1_795_631_059), "20261125-182419");
        assert_eq!(stamp(951_782_400), "20000229-000000");
    }

    #[test]
    fn sessions_add_playtime() {
        let c = open_memory().unwrap();
        let id = sample(&c, "/a/z.sfc", "crc:3");
        record_launch(&c, id).unwrap();
        record_session(&c, id, now(), 120).unwrap();
        record_session(&c, id, now(), 60).unwrap();
        let g = game(&c, id).unwrap();
        assert_eq!(g.playtime, 180);
        assert_eq!(g.play_count, 1);
        assert_eq!(sort_title("The Test Game"), "test game");
    }
}
