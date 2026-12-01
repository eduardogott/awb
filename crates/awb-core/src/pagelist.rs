//! Where page lists come from, plus helpers for cleaning them up.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A source of page titles. Fetching is done by
/// [`MwClient::build_list`](crate::api::MwClient::build_list).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PageListSource {
    /// Members of a category, descending `depth` levels into subcategories.
    Category {
        name: String,
        #[serde(default)]
        depth: u32,
    },
    /// Full-text search (CirrusSearch syntax such as `insource:/.../` works).
    Search {
        query: String,
        #[serde(default)]
        namespaces: Vec<i32>,
    },
    /// Pages whose title starts with `prefix` in `namespace`.
    Prefix {
        prefix: String,
        #[serde(default)]
        namespace: i32,
    },
    /// Pages linked from `title`.
    LinksOn { title: String },
    /// Pages linking to `title`.
    WhatLinksHere { title: String },
    /// Pages transcluding `template`.
    Transclusions { template: String },
    /// Pages recently edited by `user`.
    UserContributions { user: String },
    /// A literal list (one title per entry).
    Manual { titles: Vec<String> },
}

/// Remove duplicates while keeping the first occurrence's position.
pub fn dedupe(titles: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::with_capacity(titles.len());
    titles.into_iter().filter(|t| seen.insert(t.clone())).collect()
}

/// Turn pasted text into clean titles. Accepts, one per line:
/// plain titles, `* [[Wiki links|labels]]`, `# numbered items`, and
/// article URLs like `https://en.wikipedia.org/wiki/Foo_bar` or `...index.php?title=Foo`.
pub fn parse_titles(input: &str) -> Vec<String> {
    let titles = input
        .lines()
        .filter_map(|line| {
            let line = line.trim().trim_start_matches(['*', '#', ':', '-']).trim();
            if line.is_empty() {
                return None;
            }
            let raw = if let Some(t) = from_url(line) {
                t
            } else if let Some(inner) = line.strip_prefix("[[").and_then(|l| l.split("]]").next()) {
                inner.split('|').next().unwrap_or(inner).to_owned()
            } else {
                line.to_owned()
            };
            let t = normalize_title(&raw);
            (!t.is_empty()).then_some(t)
        })
        .collect();
    dedupe(titles)
}

/// Underscores to spaces, collapse whitespace, drop a leading `:` and any `#section`.
pub fn normalize_title(raw: &str) -> String {
    let raw = raw.split('#').next().unwrap_or("");
    let raw = raw.trim().trim_start_matches(':');
    raw.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn from_url(line: &str) -> Option<String> {
    let url = url::Url::parse(line).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    if let Some((_, title)) = url.query_pairs().find(|(k, _)| k == "title") {
        return Some(title.into_owned());
    }
    let path = url.path();
    let idx = path.find("/wiki/")?;
    Some(percent_decode(&path[idx + "/wiki/".len()..]))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push(hi << 4 | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mixed_input() {
        let input = "\
* [[Foo bar|label]]
# Baz_qux
https://en.wikipedia.org/wiki/S%C3%A3o_Paulo#History
https://pt.wikipedia.org/w/index.php?title=Rio_de_Janeiro&action=edit

Foo bar
:Category:Example";
        assert_eq!(parse_titles(input), vec!["Foo bar", "Baz qux", "São Paulo", "Rio de Janeiro", "Category:Example"]);
    }

    #[test]
    fn source_json_shape() {
        let src: PageListSource = serde_json::from_str(r#"{"kind":"category","name":"Physics","depth":1}"#).unwrap();
        assert_eq!(src, PageListSource::Category { name: "Physics".into(), depth: 1 });
        let src: PageListSource = serde_json::from_str(r#"{"kind":"whatLinksHere","title":"X"}"#).unwrap();
        assert_eq!(src, PageListSource::WhatLinksHere { title: "X".into() });
    }
}
