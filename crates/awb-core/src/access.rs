//! AutoWikiBrowser-compatible access control ("CheckPage").
//!
//! Wikis approve AWB users on `Project:AutoWikiBrowser/CheckPageJSON`
//! (`{"enabledusers": [...], "enabledbots": [...]}`) and tune the policy on
//! `Project:AutoWikiBrowser/Config`. awb-rs honours the same pages, applying
//! AWB's rules in AWB's order:
//!
//! 1. No CheckPage, or `allusersenabled` in the config → everyone may use it
//!    (bot mode included, subject to the account's `bot` right).
//! 2. `allusersenabledusermode` in the config → everyone may use user mode.
//! 3. Administrators (`sysop`) may use user mode.
//! 4. Accounts listed under `enabledbots` may use bot mode.
//! 5. Accounts listed under `enabledusers` may use user mode.
//! 6. Anyone else is refused.
//!
//! When the Config page is missing, AWB's defaults apply (both flags true).
//! A CheckPage or Config that exists but cannot be parsed fails closed.

use crate::api::UserInfo;
use serde::{Deserialize, Serialize};

pub const CHECK_PAGE: &str = "Project:AutoWikiBrowser/CheckPageJSON";
pub const CONFIG_PAGE: &str = "Project:AutoWikiBrowser/Config";

/// Where each wiki takes requests for AWB approval (not the CheckPage itself,
/// which only lists approved accounts). Keyed by host.
const REQUEST_PAGES: &[(&str, &str)] = &[
    ("en.wikipedia.org", "Wikipedia:Requests for permissions/AutoWikiBrowser"),
    ("pt.wikipedia.org", "Wikipédia:Semirrobôs/pedidos"),
];

/// The page where users ask for AWB approval on `host`, if known.
pub fn request_page(host: &str) -> Option<&'static str> {
    let host = host.to_lowercase();
    let host = host.replace(".m.wikipedia.org", ".wikipedia.org");
    REQUEST_PAGES.iter().find(|(h, _)| *h == host).map(|(_, p)| *p)
}

/// Why access was granted or refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AccessReason {
    /// The wiki has no CheckPage, so no approval is required.
    NoCheckPage,
    /// The wiki's Config enables all users (`allusersenabled`).
    AllUsersEnabled,
    /// The wiki's Config enables all users in user mode (`allusersenabledusermode`).
    AllUsersUserMode,
    Administrator,
    ListedAsBot,
    ListedAsUser,
    NotListed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Access {
    /// May use awb-rs on this wiki at all.
    pub allowed: bool,
    /// May use unattended bot mode: approved for it on the CheckPage *and*
    /// the account holds the MediaWiki `bot` right.
    pub bot_mode: bool,
    pub reason: AccessReason,
}

#[derive(Debug, Default, Deserialize)]
struct CheckPage {
    #[serde(default)]
    enabledusers: Vec<String>,
    #[serde(default)]
    enabledbots: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Config {
    #[serde(default = "yes")]
    allusersenabled: bool,
    #[serde(default = "yes")]
    allusersenabledusermode: bool,
}

fn yes() -> bool {
    true
}

impl Default for Config {
    /// AWB's built-in defaults, used when the Config page doesn't exist.
    fn default() -> Self {
        Config { allusersenabled: true, allusersenabledusermode: true }
    }
}

/// Normalise a username the way MediaWiki does for comparison:
/// underscores are spaces, whitespace is collapsed, first letter uppercase.
pub fn normalize_username(name: &str) -> String {
    let joined = name.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = joined.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Decide access for `user`, given the raw text of the CheckPage and Config
/// pages (`None` when the page doesn't exist).
pub fn evaluate(user: &UserInfo, check_page: Option<&str>, config: Option<&str>) -> Result<Access, String> {
    let has_bot_right = user.has_right("bot");
    let grant = |bot: bool, reason| Access { allowed: true, bot_mode: bot && has_bot_right, reason };

    let check_page = check_page.map(str::trim).filter(|t| !t.is_empty());
    let config: Config = match config.map(str::trim).filter(|t| !t.is_empty()) {
        Some(text) => serde_json::from_str(text).map_err(|e| format!("{CONFIG_PAGE} is not valid JSON: {e}"))?,
        None => Config::default(),
    };

    let Some(check_page) = check_page else { return Ok(grant(true, AccessReason::NoCheckPage)) };
    if config.allusersenabled {
        return Ok(grant(true, AccessReason::AllUsersEnabled));
    }
    let list: CheckPage =
        serde_json::from_str(check_page).map_err(|e| format!("{CHECK_PAGE} is not valid JSON: {e}"))?;

    let me = normalize_username(&user.name);
    let listed = |names: &[String]| names.iter().any(|n| normalize_username(n) == me);

    if listed(&list.enabledbots) {
        return Ok(grant(true, AccessReason::ListedAsBot));
    }
    if config.allusersenabledusermode {
        return Ok(grant(false, AccessReason::AllUsersUserMode));
    }
    if user.groups.iter().any(|g| g == "sysop") {
        return Ok(grant(false, AccessReason::Administrator));
    }
    if listed(&list.enabledusers) {
        return Ok(grant(false, AccessReason::ListedAsUser));
    }
    Ok(Access { allowed: false, bot_mode: false, reason: AccessReason::NotListed })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: &str, groups: &[&str], rights: &[&str]) -> UserInfo {
        UserInfo {
            id: 1,
            name: name.into(),
            anonymous: false,
            groups: groups.iter().map(|s| s.to_string()).collect(),
            rights: rights.iter().map(|s| s.to_string()).collect(),
            edit_count: 0,
        }
    }

    const LOCKED: &str = r#"{"allusersenabled": false, "allusersenabledusermode": false}"#;
    const LIST: &str = r#"{"enabledusers": ["Some_user", "eduardo"], "enabledbots": ["ExampleBot"]}"#;

    #[test]
    fn missing_check_page_allows_everyone() {
        let a = evaluate(&user("Anyone", &[], &[]), None, Some(LOCKED)).unwrap();
        assert_eq!((a.allowed, a.bot_mode, a.reason), (true, false, AccessReason::NoCheckPage));
        // Bot mode still needs the MediaWiki bot right.
        let a = evaluate(&user("SomeBot", &["bot"], &["bot"]), None, None).unwrap();
        assert!(a.bot_mode);
    }

    #[test]
    fn missing_config_uses_awb_defaults() {
        let a = evaluate(&user("Anyone", &[], &[]), Some(LIST), None).unwrap();
        assert_eq!(a.reason, AccessReason::AllUsersEnabled);
    }

    #[test]
    fn listed_users_match_like_mediawiki() {
        let a = evaluate(&user("Some user", &[], &[]), Some(LIST), Some(LOCKED)).unwrap();
        assert_eq!((a.allowed, a.reason), (true, AccessReason::ListedAsUser));
        let a = evaluate(&user("Eduardo", &[], &[]), Some(LIST), Some(LOCKED)).unwrap();
        assert!(a.allowed && !a.bot_mode);
    }

    #[test]
    fn unlisted_users_are_refused() {
        let a = evaluate(&user("Stranger", &[], &[]), Some(LIST), Some(LOCKED)).unwrap();
        assert_eq!((a.allowed, a.reason), (false, AccessReason::NotListed));
    }

    #[test]
    fn admins_get_user_mode_only() {
        let a = evaluate(&user("Admin", &["sysop"], &["bot"]), Some(LIST), Some(LOCKED)).unwrap();
        assert_eq!((a.allowed, a.bot_mode, a.reason), (true, false, AccessReason::Administrator));
    }

    #[test]
    fn bots_need_listing_and_bot_right() {
        let a = evaluate(&user("ExampleBot", &["bot"], &["bot"]), Some(LIST), Some(LOCKED)).unwrap();
        assert_eq!((a.allowed, a.bot_mode, a.reason), (true, true, AccessReason::ListedAsBot));
        let a = evaluate(&user("ExampleBot", &[], &[]), Some(LIST), Some(LOCKED)).unwrap();
        assert!(a.allowed && !a.bot_mode);
    }

    #[test]
    fn user_mode_for_all() {
        let cfg = r#"{"allusersenabled": false, "allusersenabledusermode": true}"#;
        let a = evaluate(&user("Stranger", &[], &["bot"]), Some(LIST), Some(cfg)).unwrap();
        assert_eq!((a.allowed, a.bot_mode, a.reason), (true, false, AccessReason::AllUsersUserMode));
    }

    #[test]
    fn broken_pages_fail_closed() {
        assert!(evaluate(&user("X", &[], &[]), Some("{not json"), Some(LOCKED)).is_err());
        assert!(evaluate(&user("X", &[], &[]), Some(LIST), Some("nope")).is_err());
    }

    #[test]
    fn ptwiki_page_shapes() {
        // Same shape as pt.wikipedia's Wikipédia:AutoWikiBrowser/Config and CheckPageJSON.
        let config = r#"{
            "typolink": "",
            "allusersenabled": false,
            "allusersenabledusermode": false,
            "messages": [],
            "underscoretitles": [],
            "nogenfixes": [],
            "noregextypofix": []
        }"#;
        let check = "{\n\t\"enabledusers\": [\n\t\t\"Caçador de Palavras\",\n\t\t\"Jonas kam\"\n\t],\n\t\"enabledbots\": [\n\t\t\"Alch Bot\"\n\t]\n}";
        let a = evaluate(&user("Caçador_de_Palavras", &[], &[]), Some(check), Some(config)).unwrap();
        assert_eq!(a.reason, AccessReason::ListedAsUser);
        let a = evaluate(&user("Jonas kam", &[], &[]), Some(check), Some(config)).unwrap();
        assert!(a.allowed);
        // MediaWiki usernames are case-sensitive after the first letter.
        let a = evaluate(&user("Jonas Kam", &[], &[]), Some(check), Some(config)).unwrap();
        assert!(!a.allowed);
        let a = evaluate(&user("Alch Bot", &["bot"], &["bot"]), Some(check), Some(config)).unwrap();
        assert_eq!((a.bot_mode, a.reason), (true, AccessReason::ListedAsBot));
    }

    #[test]
    fn request_pages() {
        assert_eq!(request_page("pt.wikipedia.org"), Some("Wikipédia:Semirrobôs/pedidos"));
        assert_eq!(request_page("PT.m.wikipedia.org"), Some("Wikipédia:Semirrobôs/pedidos"));
        assert_eq!(request_page("en.wikipedia.org"), Some("Wikipedia:Requests for permissions/AutoWikiBrowser"));
        assert_eq!(request_page("wiki.example.org"), None);
    }

    #[test]
    fn username_normalization() {
        assert_eq!(normalize_username(" some__user "), "Some user");
        assert_eq!(normalize_username("élan"), "Élan");
    }
}
