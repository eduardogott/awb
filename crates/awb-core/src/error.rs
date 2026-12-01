use serde::Serialize;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),

    #[error("malformed JSON: {0}")]
    Json(#[from] serde_json::Error),

    /// An error reported by the MediaWiki API itself (`{"error": {...}}`).
    #[error("API error `{code}`: {info}")]
    Api { code: String, info: String },

    /// The API answered, but not in the shape we expected.
    #[error("unexpected API response: {0}")]
    InvalidResponse(String),

    #[error("login failed: {0}")]
    LoginFailed(String),

    #[error("you must be logged in to do this")]
    NotLoggedIn,

    /// The account is not approved on the wiki's AutoWikiBrowser CheckPage.
    #[error("{0}")]
    NotAuthorized(String),

    #[error("the edit was not saved: {0}")]
    EditFailed(String),

    #[error("rule engine: {0}")]
    Rules(String),
}

impl Error {
    /// The MediaWiki API error code, if this is an API error.
    pub fn api_code(&self) -> Option<&str> {
        match self {
            Error::Api { code, .. } => Some(code),
            _ => None,
        }
    }

    /// True when someone else edited the page after we loaded it.
    pub fn is_edit_conflict(&self) -> bool {
        matches!(self.api_code(), Some("editconflict"))
    }

    /// A short machine-readable category, handy for frontends.
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Http(_) => "network",
            Error::Url(_) => "url",
            Error::Json(_) | Error::InvalidResponse(_) => "response",
            Error::Api { code, .. } if code == "editconflict" => "editConflict",
            Error::Api { code, .. } if code == "maxlag" => "maxlag",
            Error::Api { .. } => "api",
            Error::LoginFailed(_) => "login",
            Error::NotLoggedIn => "notLoggedIn",
            Error::NotAuthorized(_) => "notAuthorized",
            Error::EditFailed(_) => "edit",
            Error::Rules(_) => "rules",
        }
    }
}

/// Serializable form of [`Error`] for crossing an IPC boundary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub kind: &'static str,
    pub code: Option<String>,
    pub message: String,
}

impl From<&Error> for ErrorPayload {
    fn from(e: &Error) -> Self {
        ErrorPayload { kind: e.kind(), code: e.api_code().map(str::to_owned), message: e.to_string() }
    }
}
