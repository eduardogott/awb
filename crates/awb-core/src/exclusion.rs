//! Pages that ask not to be edited: "in use" banners and the
//! [`{{bots}}` / `{{nobots}}`](https://en.wikipedia.org/wiki/Template:Bots)
//! exclusion templates.

use crate::access::normalize_username;
use fancy_regex::Regex;

/// "In use" / "under construction" banners on pt and en Wikipedia.
pub const DEFAULT_IN_USE_TEMPLATES: &[&str] =
    &["Em uso", "Emuso", "Em edição", "Em construção", "In use", "Inuse", "In creation", "Under construction"];

/// Names awb-rs answers to in `{{bots|deny=…}}` besides the account itself.
const TOOL_NAMES: &[&str] = &["AWB", "awb-rs", "AutoWikiBrowser"];

/// Build a pattern for a template name: first letter case-insensitive,
/// spaces and underscores interchangeable.
fn name_pattern(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.trim().chars().enumerate() {
        if c == ' ' || c == '_' {
            out.push_str("[ _]+");
        } else if i == 0 && c.is_alphabetic() {
            let (l, u): (String, String) = (c.to_lowercase().collect(), c.to_uppercase().collect());
            out.push_str(&format!("[{}{}]", fancy_regex::escape(&l), fancy_regex::escape(&u)));
        } else {
            out.push_str(&fancy_regex::escape(&c.to_string()));
        }
    }
    out
}

/// The first "in use" template (from `names`) found in `text`.
pub fn in_use_template(text: &str, names: &[String]) -> Option<String> {
    let alts: Vec<String> = names.iter().filter(|n| !n.trim().is_empty()).map(|n| name_pattern(n)).collect();
    if alts.is_empty() {
        return None;
    }
    // Optional namespace prefix (Template:, Predefinição:, …).
    let re = Regex::new(&format!(r"\{{\{{\s*(?:[^{{}}|:\n]+:\s*)?({})\s*(?:\||\}}\}})", alts.join("|"))).ok()?;
    let caps = re.captures(text).ok()??;
    Some(caps.get(1)?.as_str().to_owned())
}

/// If an exclusion template keeps `user` (or awb-rs itself) out of the page,
/// return the template as written.
pub fn bots_denied(text: &str, user: Option<&str>) -> Option<String> {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)\{\{\s*(no)?bots\s*(\|[^{}]*)?\}\}").unwrap());

    let mut names: Vec<String> = TOOL_NAMES.iter().map(|n| n.to_lowercase()).collect();
    if let Some(u) = user.filter(|u| !u.trim().is_empty()) {
        names.push(normalize_username(u).to_lowercase());
    }
    let listed = |list: &str| -> bool {
        list.split(',').map(|n| normalize_username(n).to_lowercase()).any(|n| names.contains(&n))
    };

    for caps in re.captures_iter(text).flatten() {
        let whole = caps.get(0).unwrap().as_str().to_owned();
        if caps.get(1).is_some() {
            return Some(whole); // {{nobots}}
        }
        let params = caps.get(2).map_or("", |m| m.as_str());
        for param in params.split('|').skip(1) {
            let Some((key, value)) = param.split_once('=') else { continue };
            let value = value.trim();
            let lower = value.to_lowercase();
            let denied = match key.trim().to_lowercase().as_str() {
                "allow" => lower == "none" || (lower != "all" && !listed(value)),
                "deny" => lower == "all" || (lower != "none" && listed(value)),
                _ => false,
            };
            if denied {
                return Some(whole);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> Vec<String> {
        DEFAULT_IN_USE_TEMPLATES.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn detects_in_use_banners() {
        assert_eq!(in_use_template("{{Em uso}}\nTexto", &defaults()).as_deref(), Some("Em uso"));
        assert_eq!(in_use_template("{{em_uso|Fulano}}", &defaults()).as_deref(), Some("em_uso"));
        assert_eq!(in_use_template("{{Predefinição:Em construção}}", &defaults()).as_deref(), Some("Em construção"));
        assert_eq!(in_use_template("{{in use|5 minutes}}", &defaults()).as_deref(), Some("in use"));
        assert!(in_use_template("{{Em usos}} {{Uso}} em uso", &defaults()).is_none());
        assert!(in_use_template("{{Em uso}}", &[]).is_none());
    }

    #[test]
    fn nobots_and_bots_templates() {
        assert!(bots_denied("{{nobots}}", Some("Eduardo")).is_some());
        assert!(bots_denied("{{bots}}", Some("Eduardo")).is_none());
        assert!(bots_denied("{{bots|deny=all}}", Some("Eduardo")).is_some());
        assert!(bots_denied("{{bots|deny=none}}", Some("Eduardo")).is_none());
        assert!(bots_denied("{{bots|deny=OtherBot, Eduardo}}", Some("Eduardo")).is_some());
        assert!(bots_denied("{{bots|deny=OtherBot}}", Some("Eduardo")).is_none());
        assert!(bots_denied("{{bots|deny=AWB}}", Some("Eduardo")).is_some());
        assert!(bots_denied("{{bots|allow=none}}", Some("Eduardo")).is_some());
        assert!(bots_denied("{{bots|allow=all}}", Some("Eduardo")).is_none());
        assert!(bots_denied("{{bots|allow=SomeBot}}", Some("Eduardo")).is_some());
        assert!(bots_denied("{{bots|allow=SomeBot,eduardo}}", Some("Eduardo")).is_none());
        assert!(bots_denied("{{Bots|deny=awb-rs}}", None).is_some());
        assert!(bots_denied("no templates", Some("X")).is_none());
    }
}
