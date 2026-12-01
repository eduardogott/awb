//! Find-and-replace rules backed by [`fancy_regex`].
//!
//! Regex rules support backreferences (`\1`, `\k<name>`), lookahead and
//! lookbehind, atomic groups and possessive quantifiers. Replacement strings
//! accept `$1`, `${1}`, `${name}`, `$0` / `$&` (whole match) and `$$`.
//!
//! Replacement strings follow .NET conventions where they differ from Rust's
//! `regex` crate, so rules ported from AutoWikiBrowser keep working: `$1a`
//! means "group 1 followed by `a`" (Rust would read it as a group named `1a`).

use fancy_regex::{Captures, Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

/// How a rule's `find` pattern is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchMode {
    /// `find` is a regular expression and `replace` may reference groups.
    #[default]
    Regex,
    /// `find` and `replace` are literal strings.
    Plain,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rule {
    /// Stable identifier, used to report per-rule results.
    pub id: String,
    /// Human-readable label; also used for automatic edit summaries.
    pub name: String,
    pub enabled: bool,
    pub find: String,
    pub replace: String,
    pub mode: MatchMode,
    pub case_sensitive: bool,
    /// `^` and `$` match at line boundaries.
    pub multiline: bool,
    /// `.` also matches newlines.
    pub dot_all: bool,
    /// Replace at most this many matches per page (0 = unlimited).
    pub max_replacements: u32,
    pub comment: String,
}

impl Default for Rule {
    fn default() -> Self {
        Rule {
            id: String::new(),
            name: String::new(),
            enabled: true,
            find: String::new(),
            replace: String::new(),
            mode: MatchMode::Regex,
            case_sensitive: true,
            multiline: false,
            dot_all: false,
            max_replacements: 0,
            comment: String::new(),
        }
    }
}

impl Rule {
    pub fn label(&self) -> &str {
        if self.name.trim().is_empty() { &self.find } else { &self.name }
    }
}

/// An ordered, shareable collection of rules (saved as JSON).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RuleSet {
    pub name: String,
    pub description: String,
    pub rules: Vec<Rule>,
}

impl RuleSet {
    pub fn from_json(json: &str) -> crate::Result<Self> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn to_json(&self) -> crate::Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}

/// A rule that failed to compile.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleError {
    pub rule_id: String,
    pub message: String,
}

/// What one rule did to one text.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleHit {
    pub rule_id: String,
    pub label: String,
    pub replacements: usize,
    /// Set when matching failed at runtime (e.g. catastrophic backtracking).
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CompiledRule {
    rule: Rule,
    regex: Regex,
    replacement: String,
}

impl CompiledRule {
    pub fn compile(rule: &Rule) -> Result<Self, RuleError> {
        let err = |message: String| RuleError { rule_id: rule.id.clone(), message };
        if rule.find.is_empty() {
            return Err(err("the find pattern is empty".into()));
        }
        let pattern = match rule.mode {
            MatchMode::Regex => rule.find.clone(),
            MatchMode::Plain => fancy_regex::escape(&rule.find).into_owned(),
        };
        let regex = RegexBuilder::new(&pattern)
            .case_insensitive(!rule.case_sensitive)
            .multi_line(rule.multiline)
            .dot_matches_new_line(rule.dot_all)
            .backtrack_limit(BACKTRACK_LIMIT)
            .build()
            .map_err(|e| err(e.to_string()))?;
        let replacement = match rule.mode {
            MatchMode::Regex => normalize_replacement(&rule.replace),
            MatchMode::Plain => rule.replace.clone(),
        };
        Ok(CompiledRule { rule: rule.clone(), regex, replacement })
    }

    pub fn rule(&self) -> &Rule {
        &self.rule
    }

    /// Apply this rule, returning the new text and the number of replacements.
    pub fn apply(&self, text: &str) -> Result<(String, usize), String> {
        let mut count = 0usize;
        let limit = self.rule.max_replacements as usize;
        let out = match self.rule.mode {
            MatchMode::Plain => self.regex.try_replacen(text, limit, |_: &Captures<'_, str>| {
                count += 1;
                self.replacement.clone()
            }),
            MatchMode::Regex => self.regex.try_replacen(text, limit, |caps: &Captures<'_, str>| {
                count += 1;
                let mut dst = String::new();
                caps.expand(&self.replacement, &mut dst);
                dst
            }),
        }
        .map_err(|e| e.to_string())?;
        Ok((out.into_owned(), count))
    }
}

/// Generous enough for real wikitext, small enough to stop runaway patterns.
const BACKTRACK_LIMIT: usize = 2_000_000;

/// The enabled rules of a [`RuleSet`], compiled. Invalid rules are collected
/// in `errors` and skipped, so one typo doesn't block the whole set.
#[derive(Debug, Clone, Default)]
pub struct CompiledRuleSet {
    pub rules: Vec<CompiledRule>,
    pub errors: Vec<RuleError>,
}

impl CompiledRuleSet {
    pub fn compile(set: &RuleSet) -> Self {
        let mut out = CompiledRuleSet::default();
        for rule in set.rules.iter().filter(|r| r.enabled) {
            match CompiledRule::compile(rule) {
                Ok(c) => out.rules.push(c),
                Err(e) => out.errors.push(e),
            }
        }
        out
    }

    /// Run every rule in order, each on the previous rule's output.
    pub fn apply(&self, text: &str) -> (String, Vec<RuleHit>) {
        let mut current = text.to_owned();
        let mut hits = Vec::with_capacity(self.rules.len());
        for rule in &self.rules {
            let (replacements, error) = match rule.apply(&current) {
                Ok((next, n)) => {
                    current = next;
                    (n, None)
                }
                Err(e) => (0, Some(e)),
            };
            hits.push(RuleHit {
                rule_id: rule.rule.id.clone(),
                label: rule.rule.label().to_owned(),
                replacements,
                error,
            });
        }
        (current, hits)
    }
}

/// Validate a single rule without applying it (for live editor feedback).
pub fn validate(rule: &Rule) -> Option<RuleError> {
    CompiledRule::compile(rule).err()
}

/// Translate .NET-style replacement syntax into the `${...}` form that
/// fancy-regex expands unambiguously:
///
/// * `$1` → `${1}` (so `$1a` is group 1 + `a`, as in .NET)
/// * `$&` → `${0}`
/// * `$$`, `${name}` and `$name` are passed through unchanged.
pub fn normalize_replacement(rep: &str) -> String {
    let mut out = String::with_capacity(rep.len() + 8);
    let mut chars = rep.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        match chars.peek().copied() {
            Some('$') => {
                chars.next();
                out.push_str("$$");
            }
            Some('&') => {
                chars.next();
                out.push_str("${0}");
            }
            Some(d) if d.is_ascii_digit() => {
                out.push_str("${");
                while let Some(&d) = chars.peek() {
                    if !d.is_ascii_digit() {
                        break;
                    }
                    out.push(d);
                    chars.next();
                }
                out.push('}');
            }
            _ => out.push('$'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(find: &str, replace: &str) -> Rule {
        Rule { id: "r".into(), find: find.into(), replace: replace.into(), ..Rule::default() }
    }

    fn run(r: Rule, text: &str) -> (String, usize) {
        CompiledRule::compile(&r).unwrap().apply(text).unwrap()
    }

    #[test]
    fn numbered_and_named_groups() {
        assert_eq!(run(rule(r"(\w+) (\w+)", "$2 $1"), "hello world").0, "world hello");
        assert_eq!(run(rule(r"(?<first>\w+) (?<second>\w+)", "${second}, ${first}"), "hello world").0, "world, hello");
    }

    #[test]
    fn dotnet_style_group_followed_by_text() {
        // In .NET `$1s` is group 1 followed by "s".
        assert_eq!(run(rule(r"(cat)", "$1s"), "cat").0, "cats");
        assert_eq!(run(rule(r"cat", "[$&]"), "cat").0, "[cat]");
        assert_eq!(run(rule(r"cat", "$$5"), "cat").0, "$5");
    }

    #[test]
    fn backreferences_in_pattern() {
        let (out, n) = run(rule(r"\b(\w+) \1\b", "$1"), "the the cat sat sat down");
        assert_eq!(out, "the cat sat down");
        assert_eq!(n, 2);
    }

    #[test]
    fn lookaround() {
        // Lookbehind + lookahead: only "colour" inside a [[link]] target.
        assert_eq!(run(rule(r"(?<=\[\[)colour(?=\]\])", "color"), "colour [[colour]]").0, "colour [[color]]");
        // Negative lookahead.
        assert_eq!(run(rule(r"foo(?!bar)", "X"), "foobar foobaz").0, "foobar Xbaz");
    }

    #[test]
    fn plain_mode_is_literal() {
        let r = Rule { mode: MatchMode::Plain, ..rule("a.b ($1)", "$1 [x]") };
        assert_eq!(run(r, "a.b ($1) axb").0, "$1 [x] axb");
    }

    #[test]
    fn flags_and_limits() {
        let r = Rule { case_sensitive: false, ..rule("teh", "the") };
        assert_eq!(run(r, "Teh TEH teh").0, "the the the");
        let r = Rule { max_replacements: 1, ..rule("a", "b") };
        assert_eq!(run(r, "aaa"), ("baa".into(), 1));
        let r = Rule { multiline: true, ..rule("^#", "*") };
        assert_eq!(run(r, "#a\n#b").0, "*a\n*b");
    }

    #[test]
    fn invalid_rules_are_reported_not_fatal() {
        let set = RuleSet {
            rules: vec![rule("(unclosed", "x"), rule("ok", "fine"), Rule { enabled: false, ..rule("(", "") }],
            ..RuleSet::default()
        };
        let compiled = CompiledRuleSet::compile(&set);
        assert_eq!(compiled.rules.len(), 1);
        assert_eq!(compiled.errors.len(), 1);
        assert_eq!(compiled.apply("ok").0, "fine");
    }

    #[test]
    fn rules_chain_in_order() {
        let set = RuleSet { rules: vec![rule("a", "b"), rule("b", "c")], ..RuleSet::default() };
        let (out, hits) = CompiledRuleSet::compile(&set).apply("a");
        assert_eq!(out, "c");
        assert_eq!(hits.iter().map(|h| h.replacements).collect::<Vec<_>>(), vec![1, 1]);
    }

    #[test]
    fn ruleset_json_roundtrip_with_defaults() {
        let set = RuleSet::from_json(r#"{"name":"typos","rules":[{"find":"teh","replace":"the"}]}"#).unwrap();
        assert!(set.rules[0].enabled);
        assert!(set.rules[0].case_sensitive);
        assert_eq!(RuleSet::from_json(&set.to_json().unwrap()).unwrap(), set);
    }
}
