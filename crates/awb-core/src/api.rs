//! Async MediaWiki Action API client.
//!
//! Every request uses `formatversion=2`. Write requests carry `maxlag` and
//! `assert=user`, and are retried automatically while the servers report
//! replication lag. CSRF tokens are cached and refreshed on `badtoken`.

use crate::access::{self, Access};
use crate::pagelist::{PageListSource, dedupe};
use crate::{Error, Result};
use reqwest::header::RETRY_AFTER;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

pub const DEFAULT_USER_AGENT: &str =
    concat!("awb-rs/", env!("CARGO_PKG_VERSION"), " (", env!("CARGO_PKG_REPOSITORY"), ")");

#[derive(Debug, Clone)]
pub struct ClientConfig {
    /// Full URL of `api.php`, e.g. `https://en.wikipedia.org/w/api.php`.
    pub api_url: Url,
    /// Wikimedia requires a descriptive User-Agent with contact information.
    pub user_agent: String,
    /// Seconds of replication lag at which the server should refuse writes.
    pub maxlag: Option<u32>,
    /// How many times to retry a request rejected for lag.
    pub max_retries: u32,
}

impl ClientConfig {
    pub fn new(api_url: &str) -> Result<Self> {
        Ok(ClientConfig {
            api_url: normalize_api_url(api_url)?,
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            maxlag: Some(5),
            max_retries: 5,
        })
    }
}

/// Accepts `en.wikipedia.org`, `https://en.wikipedia.org`, or a full
/// `.../api.php` URL. Bare hosts are assumed to use the Wikimedia `/w/` layout.
pub fn normalize_api_url(input: &str) -> Result<Url> {
    let input = input.trim().trim_end_matches('/');
    let with_scheme = if input.starts_with("http://") || input.starts_with("https://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let mut url = Url::parse(&with_scheme)?;
    if !url.path().ends_with("api.php") {
        let path = url.path().trim_end_matches('/');
        let new_path =
            if path.is_empty() || path == "/wiki" { "/w/api.php".to_owned() } else { format!("{path}/api.php") };
        url.set_path(&new_path);
    }
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Namespace {
    pub id: i32,
    pub name: String,
    pub canonical: Option<String>,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteInfo {
    pub site_name: String,
    pub generator: String,
    pub main_page_url: String,
    pub lang: String,
    pub namespaces: Vec<Namespace>,
}

impl SiteInfo {
    /// URL of `title` on this wiki, built from the main page URL.
    pub fn page_url(&self, title: &str) -> Option<String> {
        let mut u = url::Url::parse(&self.main_page_url).ok()?;
        let path = u.path().to_owned();
        let dir = &path[..path.rfind('/')? + 1];
        u.set_path(&format!("{dir}{}", title.replace(' ', "_")));
        u.set_query(None);
        Some(u.to_string())
    }

    /// Replace a leading `Project:` with the wiki's local project namespace,
    /// e.g. `Project:AutoWikiBrowser/CheckPageJSON` → `Wikipédia:AutoWikiBrowser/CheckPageJSON`.
    pub fn local_title(&self, title: &str) -> String {
        match (title.strip_prefix("Project:"), self.namespaces.iter().find(|n| n.id == 4)) {
            (Some(rest), Some(ns)) if !ns.name.is_empty() => format!("{}:{rest}", ns.name),
            _ => title.to_owned(),
        }
    }

    /// Prefix `title` with namespace `ns` unless it already carries it
    /// (by local name, canonical name or alias, case-insensitively).
    pub fn ensure_namespace(&self, title: &str, ns: i32) -> String {
        let title = title.trim();
        let Some(namespace) = self.namespaces.iter().find(|n| n.id == ns) else { return title.to_owned() };
        if let Some((prefix, _)) = title.split_once(':') {
            let prefix = prefix.trim().replace('_', " ").to_lowercase();
            let known =
                std::iter::once(&namespace.name).chain(namespace.canonical.iter()).chain(namespace.aliases.iter());
            if known.into_iter().any(|n| n.to_lowercase() == prefix) {
                return title.to_owned();
            }
        }
        let name = namespace.canonical.as_deref().unwrap_or(&namespace.name);
        format!("{name}:{title}")
    }
}

/// The result of a successful, authorised login.
#[derive(Debug, Clone, Serialize)]
pub struct Login {
    pub user: UserInfo,
    pub access: Access,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInfo {
    pub id: u64,
    pub name: String,
    pub anonymous: bool,
    pub groups: Vec<String>,
    pub rights: Vec<String>,
    pub edit_count: u64,
}

impl UserInfo {
    pub fn has_right(&self, right: &str) -> bool {
        self.rights.iter().any(|r| r == right)
    }
}

/// A page as loaded for editing, including the timestamps needed to detect
/// edit conflicts on save.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub title: String,
    pub namespace: i32,
    pub exists: bool,
    pub redirect: bool,
    pub content: String,
    pub content_model: Option<String>,
    pub revision_id: Option<u64>,
    /// Timestamp of the loaded revision (`basetimestamp` on save).
    pub base_timestamp: Option<String>,
    /// Server time at load (`starttimestamp` on save).
    pub start_timestamp: Option<String>,
    /// Categories the page is in (including those added by templates).
    #[serde(default)]
    pub categories: Vec<String>,
    /// Templates transcluded on the page.
    #[serde(default)]
    pub templates: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EditRequest {
    pub title: String,
    pub text: String,
    pub summary: String,
    pub minor: bool,
    /// Mark as a bot edit (only effective with the `bot` right).
    pub bot: bool,
    pub base_timestamp: Option<String>,
    pub start_timestamp: Option<String>,
    /// Refuse to create the page if it doesn't exist.
    pub no_create: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditResult {
    pub title: String,
    /// The server considered the text identical; nothing was saved.
    pub no_change: bool,
    pub old_revision_id: Option<u64>,
    pub new_revision_id: Option<u64>,
    pub new_timestamp: Option<String>,
}

#[derive(Default)]
struct SessionState {
    csrf_token: Option<String>,
    user: Option<UserInfo>,
    access: Option<Access>,
    site: Option<SiteInfo>,
}

/// Cheap to clone; clones share cookies and session state.
#[derive(Clone)]
pub struct MwClient {
    http: reqwest::Client,
    config: Arc<ClientConfig>,
    state: Arc<Mutex<SessionState>>,
}

enum Method {
    Get,
    Post,
}

type Params<'a> = Vec<(&'a str, String)>;

impl MwClient {
    pub fn new(config: ClientConfig) -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(&config.user_agent)
            .cookie_store(true)
            .gzip(true)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(90))
            .build()?;
        Ok(MwClient { http, config: Arc::new(config), state: Arc::default() })
    }

    pub fn api_url(&self) -> &Url {
        &self.config.api_url
    }

    pub fn current_user(&self) -> Option<UserInfo> {
        self.state.lock().unwrap().user.clone()
    }

    async fn request(&self, method: Method, params: Params<'_>) -> Result<Value> {
        let mut params = params;
        params.push(("format", "json".into()));
        params.push(("formatversion", "2".into()));
        if let Some(lag) = self.config.maxlag {
            params.push(("maxlag", lag.to_string()));
        }
        let mut attempt = 0;
        loop {
            let req = match method {
                Method::Get => self.http.get(self.config.api_url.clone()).query(&params),
                Method::Post => self.http.post(self.config.api_url.clone()).form(&params),
            };
            let resp = req.send().await?;
            let retry_after = resp
                .headers()
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(5);
            let status = resp.status();
            let body: Value = resp.json().await.map_err(|e| {
                if status.is_success() { Error::from(e) } else { Error::InvalidResponse(format!("HTTP {status}")) }
            })?;
            match api_error(&body) {
                Some(err) if err.api_code() == Some("maxlag") && attempt < self.config.max_retries => {
                    attempt += 1;
                    tokio::time::sleep(Duration::from_secs(retry_after.clamp(1, 60))).await;
                }
                Some(err) => return Err(err),
                None => return Ok(body),
            }
        }
    }

    async fn get(&self, params: Params<'_>) -> Result<Value> {
        self.request(Method::Get, params).await
    }

    async fn post(&self, params: Params<'_>) -> Result<Value> {
        self.request(Method::Post, params).await
    }

    /// Fetch (and cache) general site information and namespaces.
    pub async fn site_info(&self) -> Result<SiteInfo> {
        if let Some(site) = self.state.lock().unwrap().site.clone() {
            return Ok(site);
        }
        let body = self
            .get(vec![
                ("action", "query".into()),
                ("meta", "siteinfo".into()),
                ("siprop", "general|namespaces|namespacealiases".into()),
            ])
            .await?;
        let site = parse_site_info(&body)?;
        self.state.lock().unwrap().site = Some(site.clone());
        Ok(site)
    }

    /// Log in with a [bot password](https://www.mediawiki.org/wiki/Manual:Bot_passwords)
    /// (`User@BotName` + generated password), then check that the account is
    /// approved to use AWB on this wiki (see [`access`]). If it is not, the
    /// session is logged out again and [`Error::NotApproved`] is returned.
    pub async fn login(&self, username: &str, password: &str) -> Result<Login> {
        let body =
            self.get(vec![("action", "query".into()), ("meta", "tokens".into()), ("type", "login".into())]).await?;
        let token = str_at(&body, &["query", "tokens", "logintoken"])
            .ok_or_else(|| Error::InvalidResponse("no login token".into()))?;
        let body = self
            .post(vec![
                ("action", "login".into()),
                ("lgname", username.to_owned()),
                ("lgpassword", password.to_owned()),
                ("lgtoken", token.to_owned()),
            ])
            .await?;
        let login = &body["login"];
        if login["result"] != "Success" {
            let reason = match &login["reason"] {
                Value::String(s) => s.clone(),
                Value::Object(o) => o.get("text").and_then(Value::as_str).unwrap_or("unknown reason").to_owned(),
                _ => login["result"].as_str().unwrap_or("unknown reason").to_owned(),
            };
            return Err(Error::LoginFailed(reason));
        }
        self.state.lock().unwrap().csrf_token = None;
        let user = self.refresh_user().await?;
        if user.anonymous {
            return Err(Error::LoginFailed("the server did not keep the session (cookies rejected?)".into()));
        }
        let access = match self.check_access(&user).await {
            Ok(a) if a.allowed => a,
            Ok(_) => {
                let _ = self.logout().await;
                let (page, url) = match self.site_info().await {
                    Ok(site) => {
                        let host =
                            url::Url::parse(&site.main_page_url).ok().and_then(|u| u.host_str().map(str::to_owned));
                        let page = host
                            .as_deref()
                            .and_then(access::request_page)
                            .map(str::to_owned)
                            .unwrap_or_else(|| site.local_title(access::CHECK_PAGE));
                        (page.clone(), site.page_url(&page))
                    }
                    Err(_) => (access::CHECK_PAGE.to_owned(), None),
                };
                return Err(Error::NotApproved { user: user.name.clone(), page, url });
            }
            Err(e) => {
                let _ = self.logout().await;
                return Err(Error::AccessUnverified(e.to_string()));
            }
        };
        self.state.lock().unwrap().access = Some(access.clone());
        Ok(Login { user, access })
    }

    /// Evaluate the wiki's AWB CheckPage and Config for `user`.
    pub async fn check_access(&self, user: &UserInfo) -> Result<Access> {
        let check = self.fetch_page(access::CHECK_PAGE).await?;
        let config = self.fetch_page(access::CONFIG_PAGE).await?;
        access::evaluate(
            user,
            check.exists.then_some(check.content.as_str()),
            config.exists.then_some(config.content.as_str()),
        )
        .map_err(Error::InvalidResponse)
    }

    pub fn current_access(&self) -> Option<Access> {
        self.state.lock().unwrap().access.clone()
    }

    pub async fn logout(&self) -> Result<()> {
        if let Ok(token) = self.csrf_token().await {
            self.post(vec![("action", "logout".into()), ("token", token)]).await?;
        }
        let mut st = self.state.lock().unwrap();
        st.csrf_token = None;
        st.user = None;
        st.access = None;
        Ok(())
    }

    /// Re-read who the server thinks we are.
    pub async fn refresh_user(&self) -> Result<UserInfo> {
        let body = self
            .get(vec![
                ("action", "query".into()),
                ("meta", "userinfo".into()),
                ("uiprop", "groups|rights|editcount".into()),
            ])
            .await?;
        let user = parse_user_info(&body)?;
        self.state.lock().unwrap().user = (!user.anonymous).then(|| user.clone());
        Ok(user)
    }

    async fn csrf_token(&self) -> Result<String> {
        if let Some(t) = self.state.lock().unwrap().csrf_token.clone() {
            return Ok(t);
        }
        let body = self.get(vec![("action", "query".into()), ("meta", "tokens".into())]).await?;
        let token = str_at(&body, &["query", "tokens", "csrftoken"])
            .ok_or_else(|| Error::InvalidResponse("no CSRF token".into()))?
            .to_owned();
        if token == "+\\" {
            return Err(Error::NotLoggedIn);
        }
        self.state.lock().unwrap().csrf_token = Some(token.clone());
        Ok(token)
    }

    /// Load the current wikitext of a page, following no redirects.
    pub async fn fetch_page(&self, title: &str) -> Result<Page> {
        let body = self
            .get(vec![
                ("action", "query".into()),
                ("prop", "revisions|info|categories|templates".into()),
                ("titles", title.to_owned()),
                ("rvprop", "ids|timestamp|content".into()),
                ("rvslots", "main".into()),
                ("cllimit", "max".into()),
                ("tllimit", "max".into()),
                ("curtimestamp", "1".into()),
            ])
            .await?;
        parse_page(&body)
    }

    fn check_can_edit(&self, bot: bool) -> Result<()> {
        if self.current_user().is_none() {
            return Err(Error::NotLoggedIn);
        }
        match self.current_access() {
            Some(a) if a.allowed => {
                if bot && !a.bot_mode {
                    return Err(Error::BotModeNotApproved);
                }
                Ok(())
            }
            _ => {
                let user = self.current_user().map(|u| u.name).unwrap_or_default();
                Err(Error::NotApproved { user, page: access::CHECK_PAGE.to_owned(), url: None })
            }
        }
    }

    /// POST an `action=edit` with a fresh CSRF token (retried once on `badtoken`).
    async fn post_edit(&self, title: &str, params: Params<'_>) -> Result<EditResult> {
        let mut retried_token = false;
        loop {
            let token = self.csrf_token().await?;
            let mut p: Params = vec![
                ("action", "edit".into()),
                ("title", title.to_owned()),
                ("assert", "user".into()),
                ("watchlist", "nochange".into()),
            ];
            p.extend(params.iter().cloned());
            // The token goes last so a truncated POST body is rejected.
            p.push(("token", token));
            match self.post(p).await {
                Err(e) if e.api_code() == Some("badtoken") && !retried_token => {
                    retried_token = true;
                    self.state.lock().unwrap().csrf_token = None;
                }
                Err(e) if matches!(e.api_code(), Some("assertuserfailed" | "assertnameduserfailed")) => {
                    self.state.lock().unwrap().user = None;
                    return Err(Error::NotLoggedIn);
                }
                other => return parse_edit(&other?, title),
            }
        }
    }

    pub async fn edit(&self, req: &EditRequest) -> Result<EditResult> {
        self.check_can_edit(req.bot)?;
        let mut params: Params = vec![("text", req.text.clone()), ("summary", req.summary.clone())];
        params.push(if req.minor { ("minor", "1".into()) } else { ("notminor", "1".into()) });
        if req.bot {
            params.push(("bot", "1".into()));
        }
        if req.no_create {
            params.push(("nocreate", "1".into()));
        }
        if let Some(ts) = &req.base_timestamp {
            params.push(("basetimestamp", ts.clone()));
        }
        if let Some(ts) = &req.start_timestamp {
            params.push(("starttimestamp", ts.clone()));
        }
        self.post_edit(&req.title, params).await
    }

    /// Undo revision `revision` of `title` (normally your own last save).
    /// Fails with `undofailure` if later edits conflict with it.
    pub async fn undo(&self, title: &str, revision: u64, summary: &str, bot: bool) -> Result<EditResult> {
        self.check_can_edit(bot)?;
        let mut params: Params = vec![("undo", revision.to_string()), ("summary", summary.to_owned())];
        if bot {
            params.push(("bot", "1".into()));
        }
        self.post_edit(title, params).await
    }

    /// Whether the logged-in user has new talk-page messages.
    pub async fn has_new_messages(&self) -> Result<bool> {
        let body = self
            .get(vec![("action", "query".into()), ("meta", "userinfo".into()), ("uiprop", "hasmsg".into())])
            .await?;
        Ok(body["query"]["userinfo"]["messages"].as_bool().unwrap_or(false))
    }

    /// Latest revision id of `title` (`None` if the page doesn't exist).
    pub async fn latest_revision(&self, title: &str) -> Result<Option<u64>> {
        let body =
            self.get(vec![("action", "query".into()), ("prop", "info".into()), ("titles", title.to_owned())]).await?;
        let page = body["query"]["pages"].as_array().and_then(|p| p.first()).cloned().unwrap_or_default();
        Ok(page["lastrevid"].as_u64().filter(|_| page["missing"].as_bool() != Some(true)))
    }

    /// Resolve a [`PageListSource`] into at most `limit` unique titles.
    pub async fn build_list(&self, source: &PageListSource, limit: usize) -> Result<Vec<String>> {
        let limit = limit.max(1);
        let titles = match source {
            PageListSource::Manual { titles } => titles.clone(),
            PageListSource::Category { name, depth } => {
                let site = self.site_info().await?;
                self.category_members(&site.ensure_namespace(name, 14), *depth, limit).await?
            }
            PageListSource::Search { query, namespaces } => {
                let ns = if namespaces.is_empty() { "0".to_owned() } else { join_ns(namespaces) };
                self.list(
                    "search",
                    vec![
                        ("srsearch", query.clone()),
                        ("srnamespace", ns),
                        ("srlimit", "max".into()),
                        ("srinfo", "".into()),
                        ("srprop", "".into()),
                    ],
                    limit,
                )
                .await?
            }
            PageListSource::Prefix { prefix, namespace } => {
                self.list(
                    "allpages",
                    vec![
                        ("apprefix", prefix.clone()),
                        ("apnamespace", namespace.to_string()),
                        ("aplimit", "max".into()),
                    ],
                    limit,
                )
                .await?
            }
            PageListSource::WhatLinksHere { title } => {
                self.list("backlinks", vec![("bltitle", title.clone()), ("bllimit", "max".into())], limit).await?
            }
            PageListSource::Transclusions { template } => {
                let site = self.site_info().await?;
                let template = site.ensure_namespace(template, 10);
                self.list("embeddedin", vec![("eititle", template), ("eilimit", "max".into())], limit).await?
            }
            PageListSource::UserContributions { user } => {
                self.list(
                    "usercontribs",
                    vec![("ucuser", user.clone()), ("uclimit", "max".into()), ("ucprop", "title".into())],
                    limit.saturating_mul(4),
                )
                .await?
            }
            PageListSource::LinksOn { title } => self.links_on(title, limit).await?,
        };
        let mut titles = dedupe(titles);
        titles.truncate(limit);
        Ok(titles)
    }

    /// Run `list=<name>` with continuation until `limit` titles are collected.
    async fn list(&self, name: &str, extra: Params<'_>, limit: usize) -> Result<Vec<String>> {
        let items = self.list_items(name, extra, limit).await?;
        Ok(items.iter().filter_map(|i| i["title"].as_str().map(str::to_owned)).collect())
    }

    /// Like [`list`](Self::list) but returns the raw result objects.
    async fn list_items(&self, name: &str, extra: Params<'_>, limit: usize) -> Result<Vec<Value>> {
        let mut out = Vec::new();
        let mut cont: Option<serde_json::Map<String, Value>> = None;
        loop {
            let cont_params = continuation_params(cont.as_ref());
            let mut params: Params = vec![("action", "query".into()), ("list", name.into())];
            params.extend(extra.iter().cloned());
            params.extend(cont_params.iter().map(|(k, v)| (k.as_str(), v.clone())));
            let body = self.get(params).await?;
            if let Some(items) = body["query"][name].as_array() {
                out.extend(items.iter().cloned());
            }
            cont = body["continue"].as_object().cloned();
            if cont.is_none() || out.len() >= limit {
                return Ok(out);
            }
        }
    }

    async fn links_on(&self, title: &str, limit: usize) -> Result<Vec<String>> {
        let mut out = Vec::new();
        let mut cont: Option<serde_json::Map<String, Value>> = None;
        loop {
            let cont_params = continuation_params(cont.as_ref());
            let mut params: Params = vec![
                ("action", "query".into()),
                ("prop", "links".into()),
                ("titles", title.to_owned()),
                ("pllimit", "max".into()),
            ];
            params.extend(cont_params.iter().map(|(k, v)| (k.as_str(), v.clone())));
            let body = self.get(params).await?;
            for page in body["query"]["pages"].as_array().into_iter().flatten() {
                for link in page["links"].as_array().into_iter().flatten() {
                    if let Some(t) = link["title"].as_str() {
                        out.push(t.to_owned());
                    }
                }
            }
            cont = body["continue"].as_object().cloned();
            if cont.is_none() || out.len() >= limit {
                return Ok(out);
            }
        }
    }

    async fn category_members(&self, root: &str, depth: u32, limit: usize) -> Result<Vec<String>> {
        let mut out = Vec::new();
        let mut visited = std::collections::HashSet::new();
        let mut frontier = vec![root.to_owned()];
        for level in 0..=depth {
            let mut next = Vec::new();
            for cat in frontier {
                if !visited.insert(cat.clone()) {
                    continue;
                }
                let types = if level < depth { "page|file|subcat" } else { "page|file" };
                let params: Params = vec![("cmtitle", cat), ("cmlimit", "max".into()), ("cmtype", types.into())];
                let members = self.list_items("categorymembers", params, limit.saturating_sub(out.len())).await?;
                for m in members {
                    let Some(title) = m["title"].as_str() else { continue };
                    // Subcategories are descended into, not edited.
                    if m["ns"].as_i64() == Some(14) {
                        next.push(title.to_owned());
                    } else {
                        out.push(title.to_owned());
                    }
                }
                if out.len() >= limit {
                    return Ok(out);
                }
            }
            frontier = next;
        }
        Ok(out)
    }
}

fn join_ns(ns: &[i32]) -> String {
    ns.iter().map(i32::to_string).collect::<Vec<_>>().join("|")
}

fn continuation_params(cont: Option<&serde_json::Map<String, Value>>) -> Vec<(String, String)> {
    cont.into_iter()
        .flatten()
        .map(|(k, v)| (k.clone(), v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string())))
        .collect()
}

fn str_at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(v, |v, k| v.get(k))?.as_str()
}

/// Extract an `{"error": {...}}` payload, if any.
pub(crate) fn api_error(body: &Value) -> Option<Error> {
    let err = body.get("error")?;
    Some(Error::Api {
        code: err["code"].as_str().unwrap_or("unknown").to_owned(),
        info: err["info"].as_str().or_else(|| err["*"].as_str()).unwrap_or("").to_owned(),
    })
}

fn titles_of(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|i| i["title"].as_str().map(str::to_owned)).collect()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(str::to_owned)).collect()
}

pub(crate) fn parse_site_info(body: &Value) -> Result<SiteInfo> {
    let general = body["query"].get("general").ok_or_else(|| Error::InvalidResponse("missing siteinfo".into()))?;
    let mut namespaces: Vec<Namespace> = body["query"]["namespaces"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(_, ns)| {
            Some(Namespace {
                id: ns["id"].as_i64()? as i32,
                name: ns["name"].as_str().unwrap_or("").to_owned(),
                canonical: ns["canonical"].as_str().map(str::to_owned),
                aliases: Vec::new(),
            })
        })
        .collect();
    for alias in body["query"]["namespacealiases"].as_array().into_iter().flatten() {
        if let (Some(id), Some(name)) = (alias["id"].as_i64(), alias["alias"].as_str())
            && let Some(ns) = namespaces.iter_mut().find(|n| n.id == id as i32)
        {
            ns.aliases.push(name.to_owned());
        }
    }
    namespaces.sort_by_key(|n| n.id);
    Ok(SiteInfo {
        site_name: general["sitename"].as_str().unwrap_or("").to_owned(),
        generator: general["generator"].as_str().unwrap_or("").to_owned(),
        main_page_url: general["base"].as_str().unwrap_or("").to_owned(),
        lang: general["lang"].as_str().unwrap_or("").to_owned(),
        namespaces,
    })
}

pub(crate) fn parse_user_info(body: &Value) -> Result<UserInfo> {
    let u = body["query"].get("userinfo").ok_or_else(|| Error::InvalidResponse("missing userinfo".into()))?;
    Ok(UserInfo {
        id: u["id"].as_u64().unwrap_or(0),
        name: u["name"].as_str().unwrap_or("").to_owned(),
        anonymous: u["anon"].as_bool().unwrap_or(false),
        groups: strings(&u["groups"]),
        rights: strings(&u["rights"]),
        edit_count: u["editcount"].as_u64().unwrap_or(0),
    })
}

pub(crate) fn parse_page(body: &Value) -> Result<Page> {
    let page = body["query"]["pages"]
        .as_array()
        .and_then(|p| p.first())
        .ok_or_else(|| Error::InvalidResponse("no page in response".into()))?;
    let title = page["title"].as_str().unwrap_or("").to_owned();
    if page["invalid"].as_bool() == Some(true) {
        let reason = page["invalidreason"].as_str().unwrap_or("invalid title");
        return Err(Error::Api { code: "invalidtitle".into(), info: format!("{title}: {reason}") });
    }
    let rev = page["revisions"].as_array().and_then(|r| r.first());
    let slot = rev.map(|r| &r["slots"]["main"]);
    Ok(Page {
        title,
        namespace: page["ns"].as_i64().unwrap_or(0) as i32,
        exists: page["missing"].as_bool() != Some(true),
        redirect: page["redirect"].as_bool() == Some(true),
        content: slot.and_then(|s| s["content"].as_str()).unwrap_or("").to_owned(),
        content_model: slot.and_then(|s| s["contentmodel"].as_str()).map(str::to_owned),
        revision_id: rev.and_then(|r| r["revid"].as_u64()),
        base_timestamp: rev.and_then(|r| r["timestamp"].as_str()).map(str::to_owned),
        start_timestamp: body["curtimestamp"].as_str().map(str::to_owned),
        categories: titles_of(&page["categories"]),
        templates: titles_of(&page["templates"]),
    })
}

pub(crate) fn parse_edit(body: &Value, title: &str) -> Result<EditResult> {
    let edit = body.get("edit").ok_or_else(|| Error::InvalidResponse("missing edit result".into()))?;
    if edit["result"] != "Success" {
        let why = if edit.get("captcha").is_some() {
            "a CAPTCHA is required".to_owned()
        } else if let Some(info) = edit["info"].as_str() {
            info.to_owned()
        } else {
            edit.to_string()
        };
        return Err(Error::EditFailed(why));
    }
    Ok(EditResult {
        title: edit["title"].as_str().unwrap_or(title).to_owned(),
        no_change: edit["nochange"].as_bool() == Some(true),
        old_revision_id: edit["oldrevid"].as_u64(),
        new_revision_id: edit["newrevid"].as_u64(),
        new_timestamp: edit["newtimestamp"].as_str().map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn api_url_normalization() {
        assert_eq!(normalize_api_url("en.wikipedia.org").unwrap().as_str(), "https://en.wikipedia.org/w/api.php");
        assert_eq!(
            normalize_api_url("https://pt.wikipedia.org/wiki/").unwrap().as_str(),
            "https://pt.wikipedia.org/w/api.php"
        );
        assert_eq!(
            normalize_api_url("http://localhost:8080/api.php?x=1").unwrap().as_str(),
            "http://localhost:8080/api.php"
        );
        assert_eq!(
            normalize_api_url("https://wiki.example.org/mw").unwrap().as_str(),
            "https://wiki.example.org/mw/api.php"
        );
    }

    #[test]
    fn parses_errors() {
        let e = api_error(&json!({"error": {"code": "editconflict", "info": "Edit conflict."}})).unwrap();
        assert!(e.is_edit_conflict());
        assert!(api_error(&json!({"query": {}})).is_none());
    }

    #[test]
    fn parses_existing_and_missing_pages() {
        let body = json!({
            "curtimestamp": "2026-12-01T12:00:00Z",
            "query": {"pages": [{
                "pageid": 1, "ns": 0, "title": "Foo", "redirect": false,
                "categories": [{"ns": 14, "title": "Categoria:Cidades"}],
                "templates": [{"ns": 10, "title": "Predefinição:Info"}],
                "revisions": [{"revid": 42, "timestamp": "2026-11-30T10:00:00Z",
                    "slots": {"main": {"contentmodel": "wikitext", "content": "Hello"}}}]
            }]}
        });
        let p = parse_page(&body).unwrap();
        assert!(p.exists && !p.redirect);
        assert_eq!((p.content.as_str(), p.revision_id), ("Hello", Some(42)));
        assert_eq!(p.base_timestamp.as_deref(), Some("2026-11-30T10:00:00Z"));
        assert_eq!(p.start_timestamp.as_deref(), Some("2026-12-01T12:00:00Z"));
        assert_eq!(p.categories, vec!["Categoria:Cidades"]);
        assert_eq!(p.templates, vec!["Predefinição:Info"]);

        let missing = parse_page(&json!({"query": {"pages": [{"ns": 0, "title": "Nope", "missing": true}]}})).unwrap();
        assert!(!missing.exists);
        assert_eq!(missing.content, "");
    }

    #[test]
    fn parses_edit_results() {
        let ok =
            parse_edit(&json!({"edit": {"result": "Success", "title": "Foo", "oldrevid": 1, "newrevid": 2}}), "Foo")
                .unwrap();
        assert_eq!(ok.new_revision_id, Some(2));
        assert!(!ok.no_change);
        let same =
            parse_edit(&json!({"edit": {"result": "Success", "title": "Foo", "nochange": true}}), "Foo").unwrap();
        assert!(same.no_change);
        assert!(parse_edit(&json!({"edit": {"result": "Failure", "captcha": {}}}), "Foo").is_err());
    }

    #[test]
    fn namespace_prefixing() {
        let site = parse_site_info(&json!({"query": {
            "general": {"sitename": "Wikipédia", "generator": "MediaWiki 1.46", "base": "", "lang": "pt"},
            "namespaces": {
                "0": {"id": 0, "name": ""},
                "4": {"id": 4, "name": "Wikipédia", "canonical": "Project"},
                "14": {"id": 14, "name": "Categoria", "canonical": "Category"}
            },
            "namespacealiases": [{"id": 14, "alias": "Cat"}]
        }}))
        .unwrap();
        assert_eq!(site.ensure_namespace("Física", 14), "Category:Física");
        assert_eq!(site.ensure_namespace("Categoria:Física", 14), "Categoria:Física");
        assert_eq!(site.ensure_namespace("cat:Física", 14), "cat:Física");
        assert_eq!(
            site.local_title("Project:AutoWikiBrowser/CheckPageJSON"),
            "Wikipédia:AutoWikiBrowser/CheckPageJSON"
        );
        let mut site = site;
        site.main_page_url = "https://pt.wikipedia.org/wiki/Wikip%C3%A9dia:P%C3%A1gina_principal".into();
        assert_eq!(
            site.page_url("Wikipédia:Semirrobôs/pedidos").as_deref(),
            Some("https://pt.wikipedia.org/wiki/Wikip%C3%A9dia:Semirrob%C3%B4s/pedidos")
        );
    }
}
