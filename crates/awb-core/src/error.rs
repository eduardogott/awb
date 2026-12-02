use serde::Serialize;
use std::collections::BTreeMap;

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

    /// The account is not listed on the wiki's AutoWikiBrowser CheckPage.
    #[error("{user} is not approved to use AutoWikiBrowser on this wiki; request access at {page}")]
    NotApproved {
        user: String,
        /// Where to ask for approval (the request page if known, else the CheckPage).
        page: String,
        /// Full URL of `page`, when it could be built.
        url: Option<String>,
    },

    /// The CheckPage or Config exists but could not be read or parsed.
    #[error("could not verify AutoWikiBrowser approval: {0}")]
    AccessUnverified(String),

    #[error("this account is not approved for bot mode")]
    BotModeNotApproved,

    #[error("the edit was not saved: {0}")]
    EditFailed(String),

    #[error("rule engine: {0}")]
    Rules(String),

    /// The system keychain / credential store failed or is unavailable.
    #[error("secure storage: {0}")]
    SecureStorage(String),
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
            Error::NotApproved { .. } => "notApproved",
            Error::AccessUnverified(_) => "accessUnverified",
            Error::BotModeNotApproved => "botModeNotApproved",
            Error::EditFailed(_) => "edit",
            Error::Rules(_) => "rules",
            Error::SecureStorage(_) => "secureStorage",
        }
    }

    /// Values a frontend needs to word this error in its own language.
    pub fn params(&self) -> BTreeMap<&'static str, String> {
        let mut p = BTreeMap::new();
        match self {
            Error::NotApproved { user, page, url } => {
                p.insert("user", user.clone());
                p.insert("page", page.clone());
                if let Some(u) = url {
                    p.insert("url", u.clone());
                }
            }
            Error::AccessUnverified(detail)
            | Error::LoginFailed(detail)
            | Error::EditFailed(detail)
            | Error::InvalidResponse(detail)
            | Error::SecureStorage(detail) => {
                p.insert("detail", detail.clone());
            }
            Error::Api { info, .. } => {
                p.insert("detail", info.clone());
            }
            Error::Http(e) => {
                p.insert("detail", e.to_string());
            }
            _ => {}
        }
        p
    }
}

/// Serializable form of [`Error`] for crossing an IPC boundary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub kind: &'static str,
    pub code: Option<String>,
    /// English message, for logs and as a fallback.
    pub message: String,
    /// Values to fill a translated message (`user`, `page`, `detail`).
    pub params: BTreeMap<&'static str, String>,
}

impl From<&Error> for ErrorPayload {
    fn from(e: &Error) -> Self {
        ErrorPayload {
            kind: e.kind(),
            code: e.api_code().map(str::to_owned),
            message: e.to_string(),
            params: e.params(),
        }
    }
}
