//! A small log file, so problems on a Steam Deck can be diagnosed without a terminal.
//! Linux: ~/.local/state/retroGG/retrogg.log (macOS: ~/Library/Logs/retroGG). Rotated at 1 MB,
//! one previous file kept. Secrets are never logged: callers log messages, not requests.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

struct FileLog {
    file: Mutex<File>,
    level: log::LevelFilter,
}

impl log::Log for FileLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= self.level && m.target().starts_with("retrogg")
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let ts = crate::db::stamp(crate::db::now());
        if let Ok(mut f) = self.file.lock() {
            let _ = writeln!(f, "{ts} {:<5} {}", r.level(), r.args());
        }
    }
    fn flush(&self) {
        if let Ok(mut f) = self.file.lock() {
            let _ = f.flush();
        }
    }
}

pub fn log_dir() -> PathBuf {
    if cfg!(target_os = "macos") {
        if let Some(h) = dirs::home_dir() {
            return h.join("Library/Logs/retroGG");
        }
    }
    dirs::state_dir()
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("retroGG")
}

/// Starts logging. `RETROGG_LOG=debug` turns on debug messages.
pub fn init() {
    let dir = log_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("retrogg.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1024 * 1024) {
        let _ = std::fs::rename(&path, dir.join("retrogg.log.1"));
    }
    let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) else {
        return;
    };
    let level = match std::env::var("RETROGG_LOG").as_deref() {
        Ok("debug") => log::LevelFilter::Debug,
        _ => log::LevelFilter::Info,
    };
    if log::set_boxed_logger(Box::new(FileLog {
        file: Mutex::new(file),
        level,
    }))
    .is_ok()
    {
        log::set_max_level(level);
    }
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("panic: {info}");
        log::logger().flush();
        default(info);
    }));
}
