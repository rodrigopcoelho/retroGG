//! One error type for every command. It serializes to a plain, human-readable string so the
//! UI can show it as-is ("explain errors in simple language").

use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("File error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Library database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Http(String),
    #[error("Data error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Msg(String),
}

impl AppError {
    pub fn msg(s: impl Into<String>) -> Self {
        AppError::Msg(s.into())
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

/// Network errors never carry the request URL: RetroAchievements URLs contain the API key.
impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        let msg = if e.is_timeout() {
            "The server took too long to answer. Try again later.".to_string()
        } else if e.is_connect() {
            "Couldn't reach the server. Check your internet connection.".to_string()
        } else if e.is_decode() {
            "The server sent an answer retroGG couldn't read.".to_string()
        } else {
            format!("Network error: {}", e.without_url())
        };
        AppError::Http(msg)
    }
}

impl From<zip::result::ZipError> for AppError {
    fn from(e: zip::result::ZipError) -> Self {
        AppError::Msg(format!("Could not read archive: {e}"))
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
