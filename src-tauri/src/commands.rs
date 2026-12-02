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
    fn msg(kind: &'static str, message: impl Into<String>) -> Self {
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

#[tauri::command]
/// Log in and verify AutoWikiBrowser approval (CheckPage). Unapproved
/// accounts get a `notAuthorized` error and are logged out again.
pub async fn login(state: State<'_, AppState>, username: String, password: String) -> CmdResult<Login> {
    Ok(state.client().await?.login(&username, &password).await?)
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

#[tauri::command]
pub async fn write_ruleset(path: String, rules: RuleSet) -> CmdResult<()> {
    let json = rules.to_json()?;
    tokio::fs::write(&path, json).await.map_err(|e| CommandError::msg("io", e.to_string()))
}
