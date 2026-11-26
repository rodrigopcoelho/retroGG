//! retroGG: the Tauri app. State, background workers and the commands the UI calls.

mod achievements;
mod consoles;
mod db;
mod error;
mod gamepad;
mod identify;
mod importer;
mod logging;
mod metadata;
mod paths;
mod retroarch;
mod saves;
mod secrets;
mod settings;

use achievements::{Client, GameProgress, Profile, RecentUnlock};
use error::{AppError, Result};
use paths::Paths;
use rusqlite::Connection;
use secrets::{Secrets, Storage};
use serde::Serialize;
use settings::Settings;
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, RwLock};
use tauri::{AppHandle, Emitter, Manager, State};

const KEY_API: &str = "ra_api_key";
const KEY_TOKEN: &str = "ra_token";

pub struct AppState {
    paths: Paths,
    /// The UI's connection. Imports and scans open their own (SQLite WAL allows a writer
    /// alongside readers), so a long import never makes the UI wait on this lock.
    db: Arc<Mutex<Connection>>,
    settings: RwLock<Settings>,
    secrets: Arc<Secrets>,
    pad_suppressed: Arc<AtomicBool>,
    running: Arc<Mutex<Option<i64>>>,
    enrich_tx: Mutex<Sender<i64>>,
    /// Games already waiting for metadata, so repeated scans don't queue the same game twice.
    enrich_pending: Mutex<HashSet<i64>>,
    /// One import or scan at a time.
    import_lock: Mutex<()>,
    /// One RetroAchievements sync at a time.
    sync_lock: Mutex<()>,
    window_focused: Arc<AtomicBool>,
    first_run: bool,
    recovered: usize,
    notice: Option<String>,
}

/// Locks a mutex even if a panicking thread poisoned it: the data is plain state, still usable.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

type S<'a> = State<'a, Arc<AppState>>;

impl AppState {
    fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn ra_client(&self) -> Option<Client> {
        let user = self.settings().achievements.username?;
        let key = self.secrets.get(KEY_API)?;
        Some(Client::new(&user, &key))
    }

    fn queue_enrich(&self, ids: impl IntoIterator<Item = i64>) {
        let tx = lock(&self.enrich_tx);
        let mut pending = lock(&self.enrich_pending);
        for id in ids {
            if pending.insert(id) {
                let _ = tx.send(id);
            }
        }
    }

    fn import_conn(&self) -> Result<Connection> {
        db::open(&self.paths.db_file())
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::msg(format!("Background task failed: {e}")))?
}

// ---------------------------------------------------------------- boot

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Boot {
    version: &'static str,
    paths: Paths,
    first_run: bool,
    recovered_imports: usize,
    settings: Settings,
    consoles: &'static [consoles::ConsoleDef],
    retroarch: retroarch::Status,
    achievements: RaStatus,
    platform: &'static str,
    /// Something the user should know at start (a recovered library).
    notice: Option<String>,
    log_dir: String,
}

#[tauri::command]
async fn bootstrap(state: S<'_>) -> Result<Boot> {
    let st = state.inner().clone();
    blocking(move || Ok(bootstrap_inner(&st))).await
}

fn bootstrap_inner(state: &AppState) -> Boot {
    let s = state.settings();
    log::info!("ui ready");
    Boot {
        notice: state.notice.clone(),
        log_dir: logging::log_dir().display().to_string(),
        version: env!("CARGO_PKG_VERSION"),
        paths: state.paths.clone(),
        first_run: state.first_run,
        recovered_imports: state.recovered,
        retroarch: retroarch::detect(&s.retroarch),
        achievements: ra_status_inner(state, false),
        settings: s,
        consoles: consoles::CONSOLES,
        platform: std::env::consts::OS,
    }
}

// ---------------------------------------------------------------- library

#[tauri::command]
async fn list_games(state: S<'_>) -> Result<Vec<db::Game>> {
    let st = state.inner().clone();
    blocking(move || db::all_games(&lock(&st.db))).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameDetail {
    game: db::Game,
    saves: Vec<saves::SaveFile>,
    backups: Vec<saves::Backup>,
    core: Option<String>,
    core_error: Option<String>,
    cores_available: Vec<String>,
    bios: Option<&'static str>,
    file_exists: bool,
    achievements: Option<GameProgress>,
}

#[tauri::command]
async fn game_detail(state: S<'_>, id: i64) -> Result<GameDetail> {
    let st = state.inner().clone();
    blocking(move || game_detail_inner(&st, id)).await
}

fn game_detail_inner(state: &AppState, id: i64) -> Result<GameDetail> {
    let (game, cache) = {
        let c = lock(&state.db);
        (db::game(&c, id)?, db::ra_cache(&c, id)?)
    };
    let console = consoles::by_id(&game.console_id);
    let s = state.settings();
    let ra = retroarch::detect(&s.retroarch);
    let (core, core_error, cores_available) = match (console, ra.install.as_ref()) {
        (Some(c), Some(i)) => {
            let avail: Vec<String> = c
                .cores
                .iter()
                .filter(|x| i.cores.iter().any(|y| y == *x))
                .map(|x| x.to_string())
                .collect();
            match retroarch::resolve_core(c, i, game.core_override.as_deref(), &s.retroarch) {
                Ok(core) => (Some(core), None, avail),
                Err(e) => (None, Some(e.to_string()), avail),
            }
        }
        (None, _) => (
            None,
            Some("Choose this game's console in Manage before playing.".into()),
            vec![],
        ),
        (_, None) => (
            None,
            Some("RetroArch isn't installed yet. See Settings › RetroArch.".into()),
            vec![],
        ),
    };
    Ok(GameDetail {
        saves: console
            .map(|c| saves::list(&state.paths, c, &game.file_name))
            .unwrap_or_default(),
        backups: console
            .map(|c| saves::list_backups(&state.paths, c, &game.file_name))
            .unwrap_or_default(),
        bios: console.and_then(|c| c.bios),
        file_exists: Path::new(&game.path).exists(),
        achievements: cache.and_then(|c| serde_json::from_str(&c).ok()),
        core,
        core_error,
        cores_available,
        game,
    })
}

#[tauri::command]
async fn set_flag(state: S<'_>, id: i64, flag: String, value: bool) -> Result<db::Game> {
    if !matches!(flag.as_str(), "favorite" | "completed") {
        return Err(AppError::msg("Unknown flag"));
    }
    let st = state.inner().clone();
    blocking(move || {
        let c = lock(&st.db);
        db::set_flag(&c, id, &flag, value)?;
        db::game(&c, id)
    })
    .await
}

#[tauri::command]
async fn update_game(state: S<'_>, id: i64, patch: db::MetaPatch) -> Result<db::Game> {
    let st = state.inner().clone();
    blocking(move || update_game_inner(&st, id, patch)).await
}

fn update_game_inner(state: &AppState, id: i64, patch: db::MetaPatch) -> Result<db::Game> {
    if let Some(cid) = &patch.console_id {
        if consoles::by_id(cid).is_none() {
            return Err(AppError::msg("Unknown console"));
        }
    }
    let changed_console = patch.console_id.is_some();
    let g = {
        let c = lock(&state.db);
        db::apply_patch(&c, id, &patch)?;
        db::game(&c, id)?
    };
    if changed_console {
        state.queue_enrich([id]);
    }
    Ok(g)
}

/// Removes the library entry only. The ROM file is never touched.
#[tauri::command]
async fn remove_from_library(state: S<'_>, id: i64) -> Result<()> {
    let st = state.inner().clone();
    blocking(move || db::remove_game(&lock(&st.db), id)).await
}

#[tauri::command]
async fn import_paths(
    app: AppHandle,
    state: S<'_>,
    paths: Vec<String>,
    mode: Option<importer::Mode>,
) -> Result<importer::Report> {
    let st = state.inner().clone();
    let s = st.settings();
    let mode = mode.unwrap_or(if s.import_mode == "move" {
        importer::Mode::Move
    } else {
        importer::Mode::Copy
    });
    let inputs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    blocking(move || {
        let _busy = st.import_lock.try_lock().map_err(|_| {
            AppError::msg(
                "retroGG is already adding or scanning games. Try again when it finishes.",
            )
        })?;
        let conn = st.import_conn()?;
        let r = importer::run(&conn, &st.paths, &inputs, mode, s.auto_organize, |p| {
            let _ = app.emit("import-progress", p);
        })?;
        log::info!(
            "import: {} added, {} duplicates, {} unidentified, {} errors",
            r.added.len(),
            r.duplicates.len(),
            r.unidentified.len(),
            r.errors.len()
        );
        st.queue_enrich(r.added.iter().filter_map(|i| i.game_id));
        Ok(r)
    })
    .await
}

#[tauri::command]
async fn scan_library(app: AppHandle, state: S<'_>) -> Result<importer::Report> {
    let st = state.inner().clone();
    blocking(move || {
        let s = st.settings();
        let mut inputs = vec![st.paths.roms.clone()];
        inputs.extend(s.scan_dirs.iter().map(PathBuf::from).filter(|p| p.is_dir()));
        let _busy = st.import_lock.try_lock().map_err(|_| {
            AppError::msg(
                "retroGG is already adding or scanning games. Try again when it finishes.",
            )
        })?;
        let conn = st.import_conn()?;
        let started = std::time::Instant::now();
        importer::refresh_missing(&conn)?;
        let r = importer::run(
            &conn,
            &st.paths,
            &inputs,
            importer::Mode::InPlace,
            false,
            |p| {
                let _ = app.emit("import-progress", p);
            },
        )?;
        importer::refresh_missing(&conn)?;
        let pending: Vec<i64> = db::all_games(&conn)?
            .into_iter()
            .filter(|g| {
                g.metadata_state == 0
                    || g.cover_path
                        .as_deref()
                        .map_or(true, |p| !Path::new(p).exists())
            })
            .map(|g| g.id)
            .collect();
        log::info!(
            "scan: {} files checked, {} new, in {} ms",
            r.scanned,
            r.added.len(),
            started.elapsed().as_millis()
        );
        st.queue_enrich(pending);
        Ok(r)
    })
    .await
}

#[tauri::command]
async fn organize_plan(state: S<'_>) -> Result<Vec<importer::PlannedMove>> {
    let st = state.inner().clone();
    blocking(move || importer::organize_plan(&lock(&st.db), &st.paths)).await
}

#[tauri::command]
async fn organize_apply(state: S<'_>, ids: Vec<i64>) -> Result<usize> {
    let st = state.inner().clone();
    blocking(move || {
        let _busy = st.import_lock.try_lock().map_err(|_| {
            AppError::msg(
                "retroGG is already adding or scanning games. Try again when it finishes.",
            )
        })?;
        importer::organize_apply(&st.import_conn()?, &st.paths, &ids)
    })
    .await
}

#[tauri::command]
async fn refresh_metadata(state: S<'_>, id: Option<i64>) -> Result<usize> {
    let st = state.inner().clone();
    blocking(move || {
        let ids: Vec<i64> = match id {
            Some(id) => vec![id],
            None => db::all_games(&lock(&st.db))?
                .into_iter()
                .map(|g| g.id)
                .collect(),
        };
        let n = ids.len();
        st.queue_enrich(ids);
        Ok(n)
    })
    .await
}

// ---------------------------------------------------------------- RetroArch

#[tauri::command]
async fn detect_retroarch(state: S<'_>) -> Result<retroarch::Status> {
    let st = state.inner().clone();
    blocking(move || Ok(retroarch::detect(&st.settings().retroarch))).await
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Launched {
    game_id: i64,
    core: String,
    adopted_saves: usize,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Exited {
    game_id: i64,
    seconds: i64,
    code: Option<i32>,
    error: Option<String>,
}

#[tauri::command]
async fn launch_game(app: AppHandle, state: S<'_>, id: i64) -> Result<Launched> {
    let st = state.inner().clone();
    blocking(move || launch_game_inner(app, st, id)).await
}

/// Keeps only the last `max` bytes of a stream (RetroArch can log a lot while a game runs).
fn read_tail(mut r: impl Read, max: usize) -> String {
    let mut tail: Vec<u8> = Vec::with_capacity(max);
    let mut buf = [0u8; 8192];
    while let Ok(n) = r.read(&mut buf) {
        if n == 0 {
            break;
        }
        tail.extend_from_slice(&buf[..n]);
        if tail.len() > max {
            tail.drain(..tail.len() - max);
        }
    }
    String::from_utf8_lossy(&tail).into_owned()
}

fn launch_game_inner(app: AppHandle, st: Arc<AppState>, id: i64) -> Result<Launched> {
    // Held while checking and spawning, so two quick presses can't start RetroArch twice.
    let mut running = lock(&st.running);
    if let Some(running) = *running {
        if running != id {
            return Err(AppError::msg(
                "Another game is still running. Close it in RetroArch first.",
            ));
        }
        return Err(AppError::msg("This game is already running."));
    }
    let s = st.settings();
    let game = db::game(&lock(&st.db), id)?;
    let console = consoles::by_id(&game.console_id).ok_or_else(|| {
        AppError::msg(
            "retroGG doesn't know which console this game is for yet. Pick one in Manage.",
        )
    })?;
    let rom = PathBuf::from(&game.path);
    if !rom.exists() {
        return Err(AppError::msg(format!(
            "The game file isn't where it used to be:\n{}\nIf it's on an SD card, check that the card is inserted, then rescan your library.",
            game.path
        )));
    }
    let status = retroarch::detect(&s.retroarch);
    log::info!("launch {id}: {}", game.file_name);
    let install = status.install.ok_or_else(|| {
        AppError::msg("RetroArch isn't installed. Install it from Discover (Desktop Mode) or Steam, then come back. retroGG finds it automatically.")
    })?;
    let core = retroarch::resolve_core(
        console,
        &install,
        game.core_override.as_deref(),
        &s.retroarch,
    )?;
    let core_file = retroarch::core_path(&install, &core)?;
    if !core_file.exists() {
        return Err(AppError::msg(format!("The {core} core file is missing from {}. Reinstall it from RetroArch's Core Downloader.", core_file.display())));
    }

    let mut adopted = 0;
    if s.retroarch.manage_save_dirs {
        adopted = saves::adopt_legacy(
            &retroarch::legacy_save_dirs(&install),
            &st.paths,
            console,
            &game.file_name,
        )
        .unwrap_or(0);
    }
    let save_dir = st.paths.save_dir(console);
    let state_dir = st.paths.state_dir(console);
    std::fs::create_dir_all(&save_dir)?;
    std::fs::create_dir_all(&state_dir)?;
    let user = s.achievements.username.clone();
    let token = st.secrets.get(KEY_TOKEN);
    let cheevos = match (&user, &token, s.achievements.share_with_retroarch) {
        (Some(u), Some(t), true) => Some((u.as_str(), t.as_str(), s.achievements.hardcore)),
        _ => None,
    };
    let cfg_text = retroarch::render_append_config(&retroarch::LaunchConfig {
        save_dir: s.retroarch.manage_save_dirs.then_some(save_dir.as_path()),
        state_dir: s.retroarch.manage_save_dirs.then_some(state_dir.as_path()),
        fullscreen: s.retroarch.fullscreen,
        cheevos,
    });
    let cfg_path = st.paths.metadata.join(format!(".session-{id}.cfg"));
    write_private(&cfg_path, &cfg_text)?;

    let rom_dir = rom.parent().unwrap_or(Path::new("/")).to_path_buf();
    let mut cmd = retroarch::command(
        &install,
        &core_file,
        &rom,
        &cfg_path,
        &[&st.paths.root, &rom_dir],
    );
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| {
        let _ = std::fs::remove_file(&cfg_path);
        log::error!("launch {id}: spawn failed: {e}");
        AppError::msg(format!(
            "RetroArch couldn't be started ({e}). Check the path in Settings › RetroArch."
        ))
    })?;

    db::record_launch(&lock(&st.db), id)?;
    *running = Some(id);
    drop(running);
    st.pad_suppressed.store(true, Ordering::Relaxed);
    let started = db::now();
    let launched = Launched {
        game_id: id,
        core: core.clone(),
        adopted_saves: adopted,
    };
    let _ = app.emit("game-started", launched.clone());

    let bios = console.bios;
    std::thread::spawn(move || {
        let stderr = child
            .stderr
            .take()
            .map(|e| read_tail(e, 16 * 1024))
            .unwrap_or_default();
        let code = child.wait().ok().and_then(|s| s.code());
        log::info!("game {id} exited with {code:?}");
        let seconds = (db::now() - started).max(0);
        let _ = std::fs::remove_file(&cfg_path);
        if let Ok(c) = st.db.lock() {
            let _ = db::record_session(&c, id, started, seconds);
        }
        *lock(&st.running) = None;
        st.pad_suppressed.store(false, Ordering::Relaxed);
        let error = (code.is_some_and(|c| c != 0) && seconds < 8).then(|| {
            let tail: Vec<&str> = stderr
                .lines()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let mut msg = String::from("RetroArch closed right after starting.");
            if let Some(b) = bios {
                msg += &format!(" {b}");
            }
            if !tail.is_empty() {
                msg += &format!("\n\n{}", tail.join("\n"));
            }
            msg
        });
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.set_focus();
        }
        let _ = app.emit(
            "game-exited",
            Exited {
                game_id: id,
                seconds,
                code,
                error,
            },
        );
        if st.settings().achievements.sync_on_launch {
            st.queue_enrich([id]);
            if let (Some(client), Ok(g)) = (st.ra_client(), db::game(&lock(&st.db), id)) {
                if let Some(rid) = g.ra_game_id {
                    if let Ok(p) = client.game_progress(rid) {
                        if let Ok(json) = serde_json::to_string(&p) {
                            let _ = db::set_ra_progress(
                                &lock(&st.db),
                                id,
                                p.total,
                                p.unlocked,
                                p.unlocked_hardcore,
                                Some(p.points_earned),
                                Some(&json),
                            );
                            let _ = app.emit("game-updated", id);
                        }
                    }
                }
            }
        }
    });
    Ok(launched)
}

fn write_private(path: &Path, text: &str) -> Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        f.write_all(text.as_bytes())?;
    }
    #[cfg(not(unix))]
    std::fs::write(path, text)?;
    Ok(())
}

// ---------------------------------------------------------------- saves

#[tauri::command]
async fn backup_saves(state: S<'_>, id: i64) -> Result<Option<saves::Backup>> {
    let st = state.inner().clone();
    blocking(move || {
        let g = db::game(&lock(&st.db), id)?;
        let c = consoles::by_id(&g.console_id).ok_or_else(|| AppError::msg("Unknown console"))?;
        saves::backup(&st.paths, c, &g.file_name, "Manual backup")
    })
    .await
}

#[tauri::command]
async fn restore_backup(state: S<'_>, id: i64, backup_id: String) -> Result<Option<saves::Backup>> {
    let st = state.inner().clone();
    blocking(move || restore_backup_inner(&st, id, &backup_id)).await
}

fn restore_backup_inner(
    state: &AppState,
    id: i64,
    backup_id: &str,
) -> Result<Option<saves::Backup>> {
    if lock(&state.running).is_some() {
        return Err(AppError::msg(
            "Close the running game before restoring saves.",
        ));
    }
    let g = db::game(&lock(&state.db), id)?;
    let c = consoles::by_id(&g.console_id).ok_or_else(|| AppError::msg("Unknown console"))?;
    saves::restore(&state.paths, c, &g.file_name, backup_id)
}

// ---------------------------------------------------------------- RetroAchievements

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RaStatus {
    connected: bool,
    username: Option<String>,
    key_storage: Option<Storage>,
    retroarch_linked: bool,
    hardcore: bool,
    profile: Option<Profile>,
    error: Option<String>,
}

fn ra_status_inner(state: &AppState, online: bool) -> RaStatus {
    let s = state.settings();
    // Without an account there is nothing to look up: don't touch the keyring at all.
    if s.achievements.username.is_none() {
        return RaStatus {
            connected: false,
            username: None,
            key_storage: None,
            retroarch_linked: false,
            hardcore: s.achievements.hardcore,
            profile: None,
            error: None,
        };
    }
    let key_storage = state.secrets.storage_of(KEY_API);
    let connected = s.achievements.username.is_some() && key_storage.is_some();
    let (profile, error) = match (online, state.ra_client()) {
        (true, Some(c)) => match c.profile() {
            Ok(p) => (Some(p), None),
            Err(e) => (None, Some(e.to_string())),
        },
        _ => (None, None),
    };
    RaStatus {
        connected,
        username: s.achievements.username,
        key_storage,
        retroarch_linked: state.secrets.storage_of(KEY_TOKEN).is_some(),
        hardcore: s.achievements.hardcore,
        profile,
        error,
    }
}

#[tauri::command]
async fn ra_status(state: S<'_>, online: bool) -> Result<RaStatus> {
    let st = state.inner().clone();
    blocking(move || Ok(ra_status_inner(&st, online))).await
}

#[tauri::command]
async fn ra_connect(
    state: S<'_>,
    username: String,
    api_key: String,
    password: Option<String>,
) -> Result<RaStatus> {
    let st = state.inner().clone();
    blocking(move || {
        let username = username.trim().to_string();
        let api_key = api_key.trim().to_string();
        if username.is_empty() || api_key.is_empty() {
            return Err(AppError::msg(
                "Enter your RetroAchievements username and web API key.",
            ));
        }
        let profile = Client::new(&username, &api_key).profile()?;
        let token = match password.as_deref().filter(|p| !p.is_empty()) {
            Some(p) => Some(achievements::retroarch_token(&username, p)?),
            None => None,
        };
        st.secrets.set(KEY_API, &api_key)?;
        if let Some(t) = token {
            st.secrets.set(KEY_TOKEN, &t)?;
        }
        {
            let mut s = st.settings.write().unwrap_or_else(|e| e.into_inner());
            s.achievements.username = Some(profile.user.clone());
            s.save(&st.paths.settings_file())?;
        }
        let ids: Vec<i64> = db::all_games(&lock(&st.db))?
            .into_iter()
            .map(|g| g.id)
            .collect();
        st.queue_enrich(ids);
        let mut status = ra_status_inner(&st, false);
        status.profile = Some(profile);
        Ok(status)
    })
    .await
}

#[tauri::command]
async fn ra_disconnect(state: S<'_>) -> Result<RaStatus> {
    let st = state.inner().clone();
    blocking(move || {
        st.secrets.delete(KEY_API)?;
        st.secrets.delete(KEY_TOKEN)?;
        {
            let mut s = st.settings.write().unwrap_or_else(|e| e.into_inner());
            s.achievements.username = None;
            s.save(&st.paths.settings_file())?;
        }
        Ok(ra_status_inner(&st, false))
    })
    .await
}

#[tauri::command]
async fn ra_game(state: S<'_>, id: i64) -> Result<Option<GameProgress>> {
    let st = state.inner().clone();
    blocking(move || {
        let g = db::game(&lock(&st.db), id)?;
        let Some(client) = st.ra_client() else {
            return Ok(None);
        };
        let rid = match g.ra_game_id {
            Some(r) => r,
            None => {
                let Some(c) = consoles::by_id(&g.console_id) else {
                    return Ok(None);
                };
                let list = client.game_list(c, &st.paths.metadata.join("ra"))?;
                match achievements::match_game(&list, g.ra_hash.as_deref(), &g.title) {
                    Some(r) => r,
                    None => return Ok(None),
                }
            }
        };
        let p = client.game_progress(rid)?;
        let json = serde_json::to_string(&p)?;
        let c = lock(&st.db);
        db::apply_auto_meta(
            &c,
            id,
            &db::AutoMeta {
                title: None,
                region: None,
                year: None,
                developer: None,
                publisher: None,
                genre: None,
                cover_path: None,
                ra_game_id: Some(rid),
            },
        )?;
        db::set_ra_progress(
            &c,
            id,
            p.total,
            p.unlocked,
            p.unlocked_hardcore,
            Some(p.points_earned),
            Some(&json),
        )?;
        Ok(Some(p))
    })
    .await
}

#[tauri::command]
async fn ra_recent(state: S<'_>) -> Result<Vec<RecentUnlock>> {
    let st = state.inner().clone();
    blocking(move || match st.ra_client() {
        Some(c) => c.recent(60 * 24 * 14),
        None => Ok(vec![]),
    })
    .await
}

/// One request for every played game's progress, applied to matching library entries.
#[tauri::command]
async fn ra_sync(state: S<'_>) -> Result<usize> {
    let st = state.inner().clone();
    blocking(move || {
        let _busy = st
            .sync_lock
            .try_lock()
            .map_err(|_| AppError::msg("A sync is already running."))?;
        let client = st
            .ra_client()
            .ok_or_else(|| AppError::msg("Connect your RetroAchievements account first."))?;
        let progress = client.completion()?;
        let c = lock(&st.db);
        let mut n = 0;
        for g in db::all_games(&c)? {
            if let Some(p) = g
                .ra_game_id
                .and_then(|rid| progress.iter().find(|p| p.game_id == rid))
            {
                db::set_ra_progress(
                    &c,
                    g.id,
                    p.max_possible,
                    p.num_awarded,
                    p.num_awarded_hardcore,
                    None,
                    None,
                )?;
                n += 1;
            }
        }
        Ok(n)
    })
    .await
}

// ---------------------------------------------------------------- settings & storage

#[tauri::command]
fn get_settings(state: S) -> Settings {
    state.settings()
}

#[tauri::command]
async fn save_settings(state: S<'_>, settings: Settings) -> Result<Settings> {
    let st = state.inner().clone();
    blocking(move || {
        let mut next = settings;
        // The account is managed by ra_connect / ra_disconnect only.
        next.achievements.username = st.settings().achievements.username;
        next.scan_dirs
            .retain(|d| !d.trim().is_empty() && Path::new(d).is_absolute());
        next.scan_dirs.dedup();
        next.save(&st.paths.settings_file())?;
        *st.settings.write().unwrap_or_else(|e| e.into_inner()) = next.clone();
        Ok(next)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    roms: u64,
    saves: u64,
    states: u64,
    covers: u64,
    backups: u64,
    external_roms: u64,
}

fn dir_size(p: &Path) -> u64 {
    walkdir::WalkDir::new(p)
        .into_iter()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

#[tauri::command]
async fn storage_usage(state: S<'_>) -> Result<Usage> {
    let st = state.inner().clone();
    blocking(move || {
        let external: u64 = db::all_games(&lock(&st.db))?
            .iter()
            .filter(|g| !Path::new(&g.path).starts_with(&st.paths.roms))
            .map(|g| g.size.max(0) as u64)
            .sum();
        Ok(Usage {
            roms: dir_size(&st.paths.roms),
            saves: dir_size(&st.paths.saves),
            states: dir_size(&st.paths.states),
            covers: dir_size(&st.paths.covers),
            backups: dir_size(&st.paths.backups),
            external_roms: external,
        })
    })
    .await
}

/// Opens a folder in the system file manager. Limited to retroGG's folders and the folders
/// that hold library games.
#[tauri::command]
async fn reveal(state: S<'_>, path: String) -> Result<()> {
    let st = state.inner().clone();
    blocking(move || reveal_inner(&st, path)).await
}

fn reveal_inner(state: &AppState, path: String) -> Result<()> {
    // Resolve `..` and symlinks before checking, so a crafted path can't escape.
    let p = std::fs::canonicalize(&path)
        .map_err(|_| AppError::msg("That folder doesn't exist any more."))?;
    let root =
        std::fs::canonicalize(&state.paths.root).unwrap_or_else(|_| state.paths.root.clone());
    let allowed = p.starts_with(&root)
        || db::all_games(&lock(&state.db))?.iter().any(|g| {
            let gp = std::fs::canonicalize(&g.path).unwrap_or_else(|_| PathBuf::from(&g.path));
            gp == p || gp.parent() == Some(p.as_path())
        });
    if !allowed {
        return Err(AppError::msg("retroGG only opens its own folders."));
    }
    let target = if p.is_file() {
        p.parent().unwrap_or(&p).to_path_buf()
    } else {
        p
    };
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(opener)
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Reap the opener when it exits so it never lingers as a zombie process.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

// ---------------------------------------------------------------- app

fn spawn_enricher(app: AppHandle, st: Arc<AppState>) -> Sender<i64> {
    let (tx, rx) = channel::<i64>();
    std::thread::Builder::new()
        .name("metadata".into())
        .spawn(move || {
            while let Ok(id) = rx.recv() {
                lock(&st.enrich_pending).remove(&id);
                // Nothing to fetch: no network work at all.
                let s = st.settings();
                if !s.fetch_covers && s.achievements.username.is_none() {
                    continue;
                }
                let client = st.ra_client();
                match metadata::enrich(
                    &st.db,
                    &st.paths,
                    id,
                    s.fetch_covers,
                    &s.cover_kind,
                    client.as_ref(),
                ) {
                    Ok(true) => {
                        let _ = app.emit("game-updated", id);
                    }
                    Ok(false) => {}
                    Err(e) => log::warn!("metadata for {id}: {e}"),
                }
            }
        })
        .expect("metadata thread");
    tx
}

/// Running from Steam's Gaming Mode (Steam sets these for every game it launches).
fn in_steam_session() -> bool {
    std::env::var_os("SteamGameId").is_some()
        || std::env::var_os("SteamAppId").is_some()
        || std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.eq_ignore_ascii_case("gamescope"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::init();
    log::info!("retroGG {} starting", env!("CARGO_PKG_VERSION"));
    #[cfg(target_os = "linux")]
    {
        // WebKitGTK's DMA-BUF renderer shows a blank window under gamescope (Gaming Mode) and on
        // some GPUs; the fallback renderer is reliable everywhere. Users can still override it.
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
    let fullscreen = in_steam_session() || std::env::args().any(|a| a == "--fullscreen");
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let paths = Paths::resolve();
            let first_run = paths
                .ensure()
                .map_err(|e| format!("Couldn't create {}: {e}", paths.root.display()))?;
            let (conn, notice) = db::open_safely(&paths.db_file(), &paths.backups.join("Library"))?;
            let recovered = importer::recover(&conn, &paths).unwrap_or(0);
            // A session file left by a crash would keep the RetroArch token on disk.
            if let Ok(rd) = std::fs::read_dir(&paths.metadata) {
                for e in rd.flatten() {
                    if e.file_name().to_string_lossy().starts_with(".session-") {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
            let settings = Settings::load(&paths.settings_file());
            if first_run || !paths.settings_file().exists() {
                let _ = settings.save(&paths.settings_file());
            }
            let (placeholder_tx, _) = channel();
            let state = Arc::new(AppState {
                secrets: Arc::new(Secrets::new(&paths.metadata)),
                paths,
                db: Arc::new(Mutex::new(conn)),
                settings: RwLock::new(settings),
                pad_suppressed: Arc::new(AtomicBool::new(false)),
                running: Arc::new(Mutex::new(None)),
                enrich_tx: Mutex::new(placeholder_tx),
                enrich_pending: Mutex::new(HashSet::new()),
                import_lock: Mutex::new(()),
                sync_lock: Mutex::new(()),
                window_focused: Arc::new(AtomicBool::new(true)),
                first_run,
                recovered,
                notice,
            });
            let tx = spawn_enricher(app.handle().clone(), state.clone());
            *lock(&state.enrich_tx) = tx;
            gamepad::spawn(
                app.handle().clone(),
                state.pad_suppressed.clone(),
                state.window_focused.clone(),
            );
            if let Some(w) = app.get_webview_window("main") {
                if fullscreen {
                    let _ = w.set_fullscreen(true);
                }
                let focused = state.window_focused.clone();
                w.on_window_event(move |e| {
                    if let tauri::WindowEvent::Focused(f) = e {
                        focused.store(*f, Ordering::Relaxed);
                    }
                });
            }
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            list_games,
            game_detail,
            set_flag,
            update_game,
            remove_from_library,
            import_paths,
            scan_library,
            organize_plan,
            organize_apply,
            refresh_metadata,
            detect_retroarch,
            launch_game,
            backup_saves,
            restore_backup,
            ra_status,
            ra_connect,
            ra_disconnect,
            ra_game,
            ra_recent,
            ra_sync,
            get_settings,
            save_settings,
            storage_usage,
            reveal,
        ])
        .run(tauri::generate_context!())
        .expect("error while running retroGG");
}
