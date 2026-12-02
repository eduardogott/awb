//! Find-and-replace rules backed by [`fancy_regex`].
//!
//! Regex rules support backreferences (`\1`, `\k<name>`), lookahead and
//! lookbehind, atomic groups and possessive quantifiers. Replacement strings
//! accept `$1`, `${1}`, `${name}`, `$0` / `$&` (whole match) and `$$`.
//!
//! Replacement strings follow .NET conventions where they differ from Rust's
//! `regex` crate, so rules ported from AutoWikiBrowser keep working: `$1a`
//! means "group 1 followed by `a`" (Rust would read it as a group named `1a`).

use crate::lua::LuaEngine;
use crate::process::PageContext;
use crate::protect::{Masked, Sentinel};
use crate::scope::{merge_ranges, sections, template_spans};
use fancy_regex::{Captures, Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::ops::Range;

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
    /// Where in the page the rule applies.
    pub scope: RuleScope,
    /// Only on pages in these namespaces (empty = all).
    pub namespaces: Vec<i32>,
    /// All must hold for the rule to run on a page.
    pub conditions: Vec<Condition>,
}

/// Where in a page a rule applies.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RuleScope {
    #[default]
    Everywhere,
    /// Templates are hidden from the rule.
    OutsideTemplates,
    /// Only text inside `{{…}}` templates.
    InsideTemplates,
    /// Only sections whose heading matches `headings` (a regex; subsections
    /// included), and/or the lead.
    Sections {
        #[serde(default)]
        headings: String,
        #[serde(default)]
        include_lead: bool,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConditionSubject {
    Title,
    #[default]
    Text,
    Namespace,
    Category,
    Template,
    /// `value` is a Lua expression (see [`crate::lua`]).
    Lua,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConditionOp {
    #[default]
    Contains,
    NotContains,
    Matches,
    NotMatches,
    Equals,
    NotEquals,
}

/// "If [subject] [op] [value] then run the rule."
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Condition {
    pub subject: ConditionSubject,
    pub op: ConditionOp,
    pub value: String,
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
            scope: RuleScope::Everywhere,
            namespaces: Vec::new(),
            conditions: Vec::new(),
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
    /// Free-form labels for the rule library.
    pub tags: Vec<String>,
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
    /// False when the rule's namespaces or conditions excluded this page.
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct CompiledRule {
    rule: Rule,
    regex: Regex,
    replacement: String,
    conditions: Vec<CompiledCondition>,
    sections: Option<Regex>,
}

#[derive(Debug, Clone)]
struct CompiledCondition {
    cond: Condition,
    regex: Option<Regex>,
}

/// MediaWiki-ish name comparison: no namespace prefix, underscores as
/// spaces, first letter case-insensitive.
fn norm_name(s: &str) -> String {
    let s = s.trim();
    let s = s.split_once(':').map_or(s, |(_, rest)| rest);
    let s = s.replace('_', " ");
    let s = s.trim();
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

impl CompiledCondition {
    fn compile(cond: &Condition) -> Result<Self, String> {
        let regex = match (cond.subject, cond.op) {
            (ConditionSubject::Lua, _) => None,
            (_, ConditionOp::Matches | ConditionOp::NotMatches) => {
                Some(Regex::new(&cond.value).map_err(|e| format!("condition: {e}"))?)
            }
            _ => None,
        };
        Ok(CompiledCondition { cond: cond.clone(), regex })
    }

    fn holds(&self, text: &str, ctx: &PageContext, lua: Option<&LuaEngine>) -> Result<bool, String> {
        let c = &self.cond;
        let test = |candidate: &str, names: bool| -> Result<bool, String> {
            Ok(match c.op {
                ConditionOp::Contains | ConditionOp::NotContains => candidate.contains(c.value.as_str()),
                ConditionOp::Matches | ConditionOp::NotMatches => self
                    .regex
                    .as_ref()
                    .map(|r| r.is_match(candidate))
                    .transpose()
                    .map_err(|e| e.to_string())?
                    .unwrap_or(false),
                ConditionOp::Equals | ConditionOp::NotEquals => {
                    if names {
                        norm_name(candidate) == norm_name(&c.value)
                    } else {
                        candidate == c.value
                    }
                }
            })
        };
        let negated = matches!(c.op, ConditionOp::NotContains | ConditionOp::NotMatches | ConditionOp::NotEquals);
        let positive = match c.subject {
            ConditionSubject::Lua => {
                let engine = lua.ok_or("Lua is not available")?;
                return engine.condition(&c.value, text);
            }
            ConditionSubject::Title => test(&ctx.title, false)?,
            ConditionSubject::Text => test(text, false)?,
            ConditionSubject::Namespace => {
                let ns = ctx.namespace.to_string();
                match c.op {
                    ConditionOp::Contains | ConditionOp::NotContains => c.value.split(',').any(|v| v.trim() == ns),
                    _ => test(&ns, false)?,
                }
            }
            ConditionSubject::Category | ConditionSubject::Template => {
                let list = if c.subject == ConditionSubject::Category { &ctx.categories } else { &ctx.templates };
                let mut any = false;
                for item in list {
                    let candidate = norm_name(item);
                    if test(&candidate, true)? {
                        any = true;
                        break;
                    }
                }
                any
            }
        };
        Ok(positive != negated)
    }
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
        let conditions = rule
            .conditions
            .iter()
            .filter(|c| !c.value.trim().is_empty())
            .map(CompiledCondition::compile)
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        let sections = match &rule.scope {
            RuleScope::Sections { headings, .. } if !headings.trim().is_empty() => {
                Some(Regex::new(&format!("(?i){headings}")).map_err(|e| err(format!("section scope: {e}")))?)
            }
            _ => None,
        };
        Ok(CompiledRule { rule: rule.clone(), regex, replacement, conditions, sections })
    }

    pub fn uses_lua(&self) -> bool {
        self.conditions.iter().any(|c| c.cond.subject == ConditionSubject::Lua)
    }

    /// Whether the rule should run on this page.
    fn active(&self, text: &str, ctx: &PageContext, lua: Option<&LuaEngine>) -> Result<bool, String> {
        if !self.rule.namespaces.is_empty() && !self.rule.namespaces.contains(&ctx.namespace) {
            return Ok(false);
        }
        for c in &self.conditions {
            if !c.holds(text, ctx, lua)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Apply within the rule's scope. Returns `None` when the page is excluded.
    pub fn apply_in(
        &self,
        text: &str,
        ctx: &PageContext,
        lua: Option<&LuaEngine>,
    ) -> Result<Option<(String, usize)>, String> {
        if !self.active(text, ctx, lua)? {
            return Ok(None);
        }
        let limit = self.rule.max_replacements as usize;
        let result = match &self.rule.scope {
            RuleScope::Everywhere => self.apply_limit(text, limit)?,
            RuleScope::OutsideTemplates => {
                let masked = Masked::from_ranges(text, &template_spans(text), Sentinel::SCOPE);
                let (out, n) = self.apply_limit(&masked.text, limit)?;
                let restored = masked.restore(&out).map_err(|_| "the rule damaged a template".to_owned())?;
                (restored, n)
            }
            RuleScope::InsideTemplates => self.apply_ranges(text, template_spans(text), limit)?,
            RuleScope::Sections { include_lead, .. } => {
                let ranges = sections(text)
                    .into_iter()
                    .filter(|s| {
                        if s.level == 0 {
                            *include_lead
                        } else {
                            self.sections.as_ref().is_some_and(|re| re.is_match(&s.heading).unwrap_or(false))
                        }
                    })
                    .map(|s| s.range)
                    .collect();
                self.apply_ranges(text, merge_ranges(ranges), limit)?
            }
        };
        Ok(Some(result))
    }

    /// Apply separately inside each range (sorted, non-overlapping).
    fn apply_ranges(&self, text: &str, ranges: Vec<Range<usize>>, limit: usize) -> Result<(String, usize), String> {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        let mut total = 0;
        for r in ranges {
            out.push_str(&text[last..r.start]);
            let remaining = if limit == 0 { 0 } else { limit.saturating_sub(total) };
            if limit != 0 && remaining == 0 {
                out.push_str(&text[r.clone()]);
            } else {
                let (part, n) = self.apply_limit(&text[r.clone()], remaining)?;
                out.push_str(&part);
                total += n;
            }
            last = r.end;
        }
        out.push_str(&text[last..]);
        Ok((out, total))
    }

    pub fn rule(&self) -> &Rule {
        &self.rule
    }

    /// Apply this rule everywhere, ignoring scope and conditions.
    pub fn apply(&self, text: &str) -> Result<(String, usize), String> {
        self.apply_limit(text, self.rule.max_replacements as usize)
    }

    fn apply_limit(&self, text: &str, limit: usize) -> Result<(String, usize), String> {
        let mut count = 0usize;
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

    /// Run every rule in order, each on the previous rule's output, with no
    /// page context (conditions see an empty page).
    pub fn apply(&self, text: &str) -> (String, Vec<RuleHit>) {
        self.apply_with(text, &PageContext::default(), None)
    }

    pub fn uses_lua(&self) -> bool {
        self.rules.iter().any(CompiledRule::uses_lua)
    }

    /// Run every rule in order on a page described by `ctx`.
    pub fn apply_with(&self, text: &str, ctx: &PageContext, lua: Option<&LuaEngine>) -> (String, Vec<RuleHit>) {
        let mut current = text.to_owned();
        let mut hits = Vec::with_capacity(self.rules.len());
        for rule in &self.rules {
            let (replacements, error, active) = match rule.apply_in(&current, ctx, lua) {
                Ok(Some((next, n))) => {
                    current = next;
                    (n, None, true)
                }
                Ok(None) => (0, None, false),
                Err(e) => (0, Some(e), true),
            };
            hits.push(RuleHit {
                rule_id: rule.rule.id.clone(),
                label: rule.rule.label().to_owned(),
                replacements,
                error,
                active,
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

    fn ctx() -> PageContext {
        PageContext {
            title: "São Paulo".into(),
            namespace: 0,
            categories: vec!["Categoria:Cidades do Brasil".into()],
            templates: vec!["Predefinição:Info/Município do Brasil".into()],
            username: None,
            ..PageContext::default()
        }
    }

    fn apply_in(r: Rule, text: &str) -> Option<(String, usize)> {
        CompiledRule::compile(&r).unwrap().apply_in(text, &ctx(), None).unwrap()
    }

    #[test]
    fn template_scopes() {
        let text = "teh {{Info|nome=teh {{x|teh}}}} teh";
        let outside = Rule { scope: RuleScope::OutsideTemplates, ..rule("teh", "the") };
        assert_eq!(apply_in(outside, text).unwrap(), ("the {{Info|nome=teh {{x|teh}}}} the".into(), 2));
        let inside = Rule { scope: RuleScope::InsideTemplates, ..rule("teh", "the") };
        assert_eq!(apply_in(inside, text).unwrap(), ("teh {{Info|nome=the {{x|the}}}} teh".into(), 2));
        // A rule matching across a hidden template would delete it: refused.
        let greedy = Rule { scope: RuleScope::OutsideTemplates, ..rule(r"teh.*teh", "x") };
        let err = CompiledRule::compile(&greedy).unwrap().apply_in(text, &ctx(), None).unwrap_err();
        assert!(err.contains("template"));
    }

    #[test]
    fn section_scope() {
        let text = "teh\n== História ==\nteh\n=== Colônia ===\nteh\n== Geografia ==\nteh\n";
        let r = Rule {
            scope: RuleScope::Sections { headings: "^história$".into(), include_lead: false },
            ..rule("teh", "the")
        };
        assert_eq!(
            apply_in(r, text).unwrap(),
            ("teh\n== História ==\nthe\n=== Colônia ===\nthe\n== Geografia ==\nteh\n".into(), 2)
        );
        let lead =
            Rule { scope: RuleScope::Sections { headings: String::new(), include_lead: true }, ..rule("teh", "the") };
        assert_eq!(apply_in(lead, text).unwrap().1, 1);
    }

    #[test]
    fn namespaces_and_conditions() {
        let r = Rule { namespaces: vec![2, 4], ..rule("a", "b") };
        assert_eq!(apply_in(r, "a"), None);
        let cond = |subject, op, value: &str| Rule {
            conditions: vec![Condition { subject, op, value: value.into() }],
            ..rule("a", "b")
        };
        use ConditionOp::*;
        use ConditionSubject::*;
        assert!(apply_in(cond(Category, Equals, "Cidades do Brasil"), "a").is_some());
        assert!(apply_in(cond(Category, Equals, "Categoria:cidades_do_Brasil"), "a").is_some());
        assert!(apply_in(cond(Category, NotEquals, "Cidades do Brasil"), "a").is_none());
        assert!(apply_in(cond(Template, Contains, "Município"), "a").is_some());
        assert!(apply_in(cond(Title, Matches, "^São"), "a").is_some());
        assert!(apply_in(cond(Text, NotContains, "{{Em uso}}"), "a").is_some());
        assert!(apply_in(cond(Namespace, Equals, "0"), "a").is_some());
        assert!(apply_in(cond(Namespace, Contains, "2, 4"), "a").is_none());
        // Empty conditions are ignored rather than blocking.
        assert!(apply_in(cond(Title, Equals, "  "), "a").is_some());
    }

    #[test]
    fn lua_condition() {
        let r = Rule {
            conditions: vec![Condition {
                subject: ConditionSubject::Lua,
                op: ConditionOp::Contains,
                value: "#text > 3".into(),
            }],
            ..rule("a", "b")
        };
        let c = CompiledRule::compile(&r).unwrap();
        let engine = LuaEngine::new(&ctx()).unwrap();
        assert!(c.apply_in("aaaa", &ctx(), Some(&engine)).unwrap().is_some());
        assert!(c.apply_in("aa", &ctx(), Some(&engine)).unwrap().is_none());
        assert!(c.apply_in("aa", &ctx(), None).is_err());
    }

    #[test]
    fn ruleset_json_roundtrip_with_defaults() {
        let set = RuleSet::from_json(r#"{"name":"typos","rules":[{"find":"teh","replace":"the"}]}"#).unwrap();
        assert!(set.rules[0].enabled);
        assert!(set.rules[0].case_sensitive);
        assert_eq!(RuleSet::from_json(&set.to_json().unwrap()).unwrap(), set);
    }
}
