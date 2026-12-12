use serde::Serialize;

/// Typed application error returned over IPC as `{ code, message }`.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    InvalidRange(String),
    #[error("The project changed since this view was loaded. Reload and try again.")]
    StaleRevision,
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    UnsupportedMedia(String),
    #[error("{0}")]
    ToolMissing(String),
    #[error("{0}")]
    ToolFailed(String),
    #[error("{0}")]
    DiskFull(String),
    #[error("Cancelled")]
    Cancelled,
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Io(String),
    #[error("{0}")]
    Db(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::InvalidRange(_) => "INVALID_RANGE",
            AppError::StaleRevision => "STALE_REVISION",
            AppError::NotFound(_) => "NOT_FOUND",
            AppError::UnsupportedMedia(_) => "UNSUPPORTED_CODEC",
            AppError::ToolMissing(_) => "MISSING_TOOL",
            AppError::ToolFailed(_) => "TOOL_FAILED",
            AppError::DiskFull(_) => "DISK_FULL",
            AppError::Cancelled => "CANCELLED",
            AppError::Invalid(_) => "INVALID",
            AppError::Io(_) => "IO",
            AppError::Db(_) => "DB",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e.to_string())
    }
}
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Db(e.to_string())
    }
}
impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Invalid(format!("JSON: {e}"))
    }
}

pub type AppResult<T> = Result<T, AppError>;
