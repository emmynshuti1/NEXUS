use serde::{Serialize, Serializer};

/// Every failure that can reach the interface. `code` is stable and drives UI behaviour, the message is for people.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("File error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Data format error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Denied(String),
    #[error("Cancelled")]
    Cancelled,
    #[error("{message}")]
    Provider { code: &'static str, message: String },
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Db(_) => "database",
            Error::Io(_) => "file",
            Error::Json(_) => "format",
            Error::Invalid(_) => "invalid",
            Error::NotFound(_) => "not_found",
            Error::Denied(_) => "denied",
            Error::Cancelled => "cancelled",
            Error::Provider { code, .. } => code,
            Error::Other(_) => "error",
        }
    }
    pub fn provider(code: &'static str, message: impl Into<String>) -> Self {
        Error::Provider { code, message: message.into() }
    }
    pub fn invalid(m: impl Into<String>) -> Self {
        Error::Invalid(m.into())
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        // `without_url` keeps query strings and hosts out of messages and logs.
        let timeout = e.is_timeout();
        let connect = e.is_connect();
        let text = e.without_url().to_string();
        if timeout {
            Error::provider("timeout", "The service took too long to respond.")
        } else if connect {
            Error::provider("network", "Could not connect to the service. Check that it is running and that you are online.")
        } else {
            Error::provider("network", format!("Network error: {text}"))
        }
    }
}
impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        Error::Other(format!("Windows error: {}", e.message()))
    }
}
impl From<sysinfo::Error> for Error {
    fn from(e: sysinfo::Error) -> Self {
        Error::Other(format!("Hardware reading failed: {e}"))
    }
}
impl From<tauri::Error> for Error {
    fn from(e: tauri::Error) -> Self {
        Error::Other(e.to_string())
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("Error", 2)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}
