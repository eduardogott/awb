//! Regex workbench backend: every match with its groups, and the result of
//! the replacement — for a regex101-style panel.
//!
//! Positions are UTF-16 code-unit offsets so a JavaScript UI can slice the
//! same string directly.

use crate::rules::{CompiledRule, MatchMode, Rule};
use fancy_regex::RegexBuilder;
use serde::{Deserialize, Serialize};

const MAX_MATCHES: usize = 1000;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TestRequest {
    pub pattern: String,
    pub replacement: String,
    pub text: String,
    pub mode: MatchMode,
    pub case_sensitive: bool,
    pub multiline: bool,
    pub dot_all: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub index: usize,
    pub name: Option<String>,
    /// `None` when the group didn't participate in the match.
    pub start: Option<usize>,
    pub end: Option<usize>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub matches: Vec<Match>,
    /// More than the reported matches exist.
    pub truncated: bool,
    pub replaced: String,
    pub replacements: usize,
    pub error: Option<String>,
    pub elapsed_ms: f64,
}

/// Converts increasing byte offsets to UTF-16 offsets in one pass.
struct Utf16Cursor<'a> {
    text: &'a str,
    byte: usize,
    units: usize,
}

impl Utf16Cursor<'_> {
    fn at(&mut self, byte: usize) -> usize {
        if byte < self.byte {
            // Rare (overlapping group positions): recount from the start.
            self.byte = 0;
            self.units = 0;
        }
        self.units += self.text[self.byte..byte].encode_utf16().count();
        self.byte = byte;
        self.units
    }
}

pub fn test(req: &TestRequest) -> TestResult {
    let started = std::time::Instant::now();
    let mut out = TestResult::default();
    if req.pattern.is_empty() {
        out.replaced = req.text.clone();
        return out;
    }
    let pattern = match req.mode {
        MatchMode::Regex => req.pattern.clone(),
        MatchMode::Plain => fancy_regex::escape(&req.pattern).into_owned(),
    };
    let re = match RegexBuilder::new(&pattern)
        .case_insensitive(!req.case_sensitive)
        .multi_line(req.multiline)
        .dot_matches_new_line(req.dot_all)
        .backtrack_limit(2_000_000)
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            out.error = Some(e.to_string());
            out.replaced = req.text.clone();
            return out;
        }
    };
    let names: Vec<Option<String>> = re.capture_names().map(|n| n.map(str::to_owned)).collect();
    let mut cursor = Utf16Cursor { text: &req.text, byte: 0, units: 0 };
    for caps in re.captures_iter(&req.text) {
        let caps = match caps {
            Ok(c) => c,
            Err(e) => {
                out.error = Some(e.to_string());
                break;
            }
        };
        if out.matches.len() == MAX_MATCHES {
            out.truncated = true;
            break;
        }
        let m = caps.get(0).unwrap();
        let (start, end) = (cursor.at(m.start()), cursor.at(m.end()));
        let mut groups = Vec::new();
        for i in 1..caps.len() {
            let g = caps.get(i);
            let (gs, ge) = match g {
                Some(g) => (Some(cursor.at(g.start())), Some(cursor.at(g.end()))),
                None => (None, None),
            };
            groups.push(Group {
                index: i,
                name: names.get(i).cloned().flatten(),
                start: gs,
                end: ge,
                text: g.map(|g| g.as_str().to_owned()),
            });
        }
        cursor.at(m.end());
        out.matches.push(Match { start, end, text: m.as_str().to_owned(), groups });
    }
    let rule = Rule {
        find: req.pattern.clone(),
        replace: req.replacement.clone(),
        mode: req.mode,
        case_sensitive: req.case_sensitive,
        multiline: req.multiline,
        dot_all: req.dot_all,
        ..Rule::default()
    };
    match CompiledRule::compile(&rule).map_err(|e| e.message).and_then(|c| c.apply(&req.text)) {
        Ok((text, n)) => {
            out.replaced = text;
            out.replacements = n;
        }
        Err(e) => {
            out.error.get_or_insert(e);
            out.replaced = req.text.clone();
        }
    }
    out.elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(pattern: &str, text: &str) -> TestRequest {
        TestRequest { pattern: pattern.into(), text: text.into(), case_sensitive: true, ..TestRequest::default() }
    }

    #[test]
    fn matches_with_groups_and_utf16_offsets() {
        let r =
            test(&TestRequest { replacement: "${ano}!".into(), ..req(r"(?<ano>\d{4})|(x)", "São 1554 😀 1600") });
        assert_eq!(r.matches.len(), 2);
        // "São " is 4 UTF-16 units; the emoji takes 2.
        assert_eq!((r.matches[0].start, r.matches[0].end), (4, 8));
        assert_eq!((r.matches[1].start, r.matches[1].end), (12, 16));
        let g = &r.matches[0].groups;
        assert_eq!((g[0].name.as_deref(), g[0].text.as_deref()), (Some("ano"), Some("1554")));
        assert_eq!(g[1].start, None);
        assert_eq!(r.replaced, "São 1554! 😀 1600!");
        assert_eq!(r.replacements, 2);
    }

    #[test]
    fn reports_errors_and_handles_flags() {
        assert!(test(&req("(unclosed", "x")).error.is_some());
        let r = test(&TestRequest { case_sensitive: false, ..req("teh", "Teh TEH") });
        assert_eq!(r.matches.len(), 2);
        let r = test(&TestRequest { mode: MatchMode::Plain, ..req("a.b", "a.b axb") });
        assert_eq!(r.matches.len(), 1);
    }
}
