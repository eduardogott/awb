use awb_core::api::{ClientConfig, EditRequest, EditResult, Login, MwClient, Page, SiteInfo};
use awb_core::diff::Diff;
use awb_core::pagelist::PageListSource;
use awb_core::process::{PageContext, ProcessOptions, ProcessResult};
use awb_core::rules::{Rule, RuleError, RuleSet};
use awb_core::{Error, ErrorPayload};
use serde::Serialize;
use tauri::State;
use tokio::sync::RwLock;

#[derive(Default)]
pub struct AppState {
    client: RwLock<Option<MwClient>>,
}

impl AppState {
    async fn client(&self) -> Result<MwClient, CommandError> {
        self.client.read().await.clone().ok_or_else(|| CommandError::msg("notConnected", "connect to a wiki first"))
    }
}

/// What the frontend receives when a command fails.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct CommandError(ErrorPayload);

impl CommandError {
    pub(crate) fn msg(kind: &'static str, message: impl Into<String>) -> Self {
        CommandError(ErrorPayload { kind, code: None, message: message.into(), params: Default::default() })
    }
}

impl From<Error> for CommandError {
    fn from(e: Error) -> Self {
        CommandError(ErrorPayload::from(&e))
    }
}

type CmdResult<T> = Result<T, CommandError>;

/// Connect to a wiki (`en.wikipedia.org` or a full `api.php` URL).
/// Replaces any previous connection (and its login session).
#[tauri::command]
pub async fn connect(state: State<'_, AppState>, wiki: String) -> CmdResult<SiteInfo> {
    let client = MwClient::new(ClientConfig::new(&wiki)?)?;
    let site = client.site_info().await?;
    *state.client.write().await = Some(client);
    Ok(site)
}

/// The result of a login from the UI.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    #[serde(flatten)]
    login: Login,
    /// Set when "remember" was requested but the keychain refused it.
    remember_error: Option<String>,
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> awb_core::Result<T> + Send + 'static) -> CmdResult<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| CommandError::msg("internal", e.to_string()))?.map_err(Into::into)
}

/// Log in and verify AutoWikiBrowser approval (CheckPage). Unapproved
/// accounts are logged out again. With `remember`, the login is stored in
/// the operating system's secure storage after it succeeds.
#[tauri::command]
pub async fn login(
    state: State<'_, AppState>,
    username: String,
    password: String,
    remember: Option<bool>,
) -> CmdResult<LoginResponse> {
    let client = state.client().await?;
    let login = client.login(&username, &password).await?;
    let mut remember_error = None;
    if remember.unwrap_or(false) {
        let url = client.api_url().to_string();
        if let Err(e) = blocking(move || awb_core::credentials::save(&url, &username, &password)).await {
            remember_error = Some(e.0.message);
        }
    }
    Ok(LoginResponse { login, remember_error })
}

/// The username saved for the connected wiki, if any. The password never
/// leaves the Rust side.
#[tauri::command]
pub async fn saved_login(state: State<'_, AppState>) -> CmdResult<Option<String>> {
    let url = state.client().await?.api_url().to_string();
    Ok(blocking(move || awb_core::credentials::load(&url)).await?.map(|l| l.username))
}

/// Log in with the login saved for the connected wiki.
#[tauri::command]
pub async fn login_saved(state: State<'_, AppState>) -> CmdResult<LoginResponse> {
    let client = state.client().await?;
    let url = client.api_url().to_string();
    let saved = blocking(move || awb_core::credentials::load(&url))
        .await?
        .ok_or_else(|| CommandError::msg("noSavedLogin", "no saved login for this wiki"))?;
    let login = client.login(&saved.username, &saved.password).await?;
    Ok(LoginResponse { login, remember_error: None })
}

/// Delete the login saved for the connected wiki.
#[tauri::command]
pub async fn forget_login(state: State<'_, AppState>) -> CmdResult<()> {
    let url = state.client().await?.api_url().to_string();
    blocking(move || awb_core::credentials::forget(&url)).await
}

#[tauri::command]
pub async fn logout(state: State<'_, AppState>) -> CmdResult<()> {
    Ok(state.client().await?.logout().await?)
}

#[tauri::command]
pub async fn build_list(state: State<'_, AppState>, source: PageListSource, limit: usize) -> CmdResult<Vec<String>> {
    Ok(state.client().await?.build_list(&source, limit).await?)
}

#[tauri::command]
pub fn parse_titles(text: String) -> Vec<String> {
    awb_core::pagelist::parse_titles(&text)
}

#[tauri::command]
pub async fn load_page(state: State<'_, AppState>, title: String) -> CmdResult<Page> {
    Ok(state.client().await?.fetch_page(&title).await?)
}

/// Run the rule pipeline. Off the main thread so heavy regexes on long
/// pages never freeze the window.
#[tauri::command]
pub async fn preview(
    text: String,
    rules: RuleSet,
    options: ProcessOptions,
    context: Option<PageContext>,
) -> CmdResult<ProcessResult> {
    let context = context.unwrap_or_default();
    tokio::task::spawn_blocking(move || awb_core::process::process(&text, &rules, &options, &context))
        .await
        .map_err(|e| CommandError::msg("internal", e.to_string()))
}

/// Diff arbitrary texts, e.g. after the user hand-edits the result.
#[tauri::command]
pub async fn diff_texts(old: String, new: String, context: Option<usize>) -> CmdResult<Diff> {
    tokio::task::spawn_blocking(move || awb_core::diff::diff(&old, &new, context.unwrap_or(3)))
        .await
        .map_err(|e| CommandError::msg("internal", e.to_string()))
}

/// Run the regex workbench.
#[tauri::command]
pub async fn regex_test(request: awb_core::tester::TestRequest) -> CmdResult<awb_core::tester::TestResult> {
    tokio::task::spawn_blocking(move || awb_core::tester::test(&request))
        .await
        .map_err(|e| CommandError::msg("internal", e.to_string()))
}

/// Undo one of your revisions.
#[tauri::command]
pub async fn undo_edit(
    state: State<'_, AppState>,
    title: String,
    revision: u64,
    summary: String,
    bot: Option<bool>,
) -> CmdResult<EditResult> {
    Ok(state.client().await?.undo(&title, revision, &summary, bot.unwrap_or(false)).await?)
}

/// Emergency-stop check: new talk-page messages, and the latest revision of
/// an optional stop page.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StopStatus {
    has_new_messages: bool,
    stop_page_revision: Option<u64>,
}

#[tauri::command]
pub async fn stop_check(state: State<'_, AppState>, stop_page: Option<String>) -> CmdResult<StopStatus> {
    let client = state.client().await?;
    let has_new_messages = client.has_new_messages().await?;
    let stop_page_revision = match stop_page.filter(|p| !p.trim().is_empty()) {
        Some(p) => client.latest_revision(&p).await?,
        None => None,
    };
    Ok(StopStatus { has_new_messages, stop_page_revision })
}

/// Every general fix (id, wiki languages, default) for the settings screen.
#[tauri::command]
pub fn genfix_list() -> Vec<awb_core::genfixes::FixInfo> {
    awb_core::genfixes::list()
}

#[tauri::command]
pub fn validate_rule(rule: Rule) -> Option<RuleError> {
    awb_core::rules::validate(&rule)
}

#[tauri::command]
pub async fn save_page(state: State<'_, AppState>, request: EditRequest) -> CmdResult<EditResult> {
    Ok(state.client().await?.edit(&request).await?)
}

#[tauri::command]
pub async fn read_ruleset(path: String) -> CmdResult<RuleSet> {
    let json = tokio::fs::read_to_string(&path).await.map_err(|e| CommandError::msg("io", e.to_string()))?;
    Ok(RuleSet::from_json(&json)?)
}

/// Write a text file the user chose in a save dialog (reports, exports).
#[tauri::command]
pub async fn write_text_file(path: String, contents: String) -> CmdResult<()> {
    tokio::fs::write(&path, contents).await.map_err(|e| CommandError::msg("io", e.to_string()))
}

/// Read and convert an AutoWikiBrowser settings file.
#[tauri::command]
pub async fn import_awb_settings(path: String) -> CmdResult<awb_core::awb_import::ImportedSettings> {
    let xml = tokio::fs::read_to_string(&path).await.map_err(|e| CommandError::msg("io", e.to_string()))?;
    let name = std::path::Path::new(&path).file_stem().and_then(|s| s.to_str()).unwrap_or("AWB").to_owned();
    Ok(awb_core::awb_import::parse(&xml, &name)?)
}

#[tauri::command]
pub async fn write_ruleset(path: String, rules: RuleSet) -> CmdResult<()> {
    let json = rules.to_json()?;
    tokio::fs::write(&path, json).await.map_err(|e| CommandError::msg("io", e.to_string()))
}
