//! The per-page pipeline: protect → rules → restore → skip checks → diff.
//!
//! Everything here is pure (no I/O), so the UI can re-run it on every
//! keystroke in the rule editor for a live preview.

use crate::diff::{self, Diff};
use crate::protect::{Masked, ProtectOptions};
use crate::rules::{CompiledRuleSet, RuleError, RuleHit, RuleSet};
use fancy_regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SkipOptions {
    /// Skip when the rules change nothing.
    pub if_no_change: bool,
    /// Skip when the only changes are whitespace.
    pub if_whitespace_only: bool,
    /// Skip when the original text matches this regex.
    pub if_contains: Option<String>,
    /// Skip when the original text does not match this regex.
    pub if_not_contains: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProcessOptions {
    pub protect: ProtectOptions,
    pub skip: SkipOptions,
    /// Unchanged lines shown around each diff hunk.
    pub diff_context: usize,
}

impl Default for ProcessOptions {
    fn default() -> Self {
        ProcessOptions {
            protect: ProtectOptions::default(),
            skip: SkipOptions { if_no_change: true, ..SkipOptions::default() },
            diff_context: 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SkipReason {
    NoChange,
    WhitespaceOnly,
    Contains {
        pattern: String,
    },
    DoesNotContain {
        pattern: String,
    },
    /// A rule broke a protected region; the result is unsafe to save.
    ProtectedRegionDamaged {
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessResult {
    pub new_text: String,
    pub changed: bool,
    pub hits: Vec<RuleHit>,
    /// Rules that failed to compile (and were skipped).
    pub rule_errors: Vec<RuleError>,
    pub skip: Option<SkipReason>,
    /// e.g. "Fix typos (3×), Remove trailing spaces"
    pub auto_summary: String,
    pub protected_regions: usize,
    pub diff: Diff,
}

/// Run `rules` over `text` with `opts`.
pub fn process(text: &str, rules: &RuleSet, opts: &ProcessOptions) -> ProcessResult {
    let compiled = CompiledRuleSet::compile(rules);
    process_compiled(text, &compiled, opts)
}

pub fn process_compiled(text: &str, rules: &CompiledRuleSet, opts: &ProcessOptions) -> ProcessResult {
    let masked = Masked::new(text, opts.protect);
    let (edited, hits) = rules.apply(&masked.text);
    let mut skip = None;
    let new_text = match masked.restore(&edited) {
        Ok(t) => t,
        Err(message) => {
            skip = Some(SkipReason::ProtectedRegionDamaged { message });
            text.to_owned()
        }
    };
    let changed = new_text != text;

    if skip.is_none() {
        skip = skip_reason(text, &new_text, changed, &opts.skip);
    }

    ProcessResult {
        auto_summary: auto_summary(&hits),
        diff: diff::diff(text, &new_text, opts.diff_context),
        protected_regions: masked.region_count(),
        rule_errors: rules.errors.clone(),
        new_text,
        changed,
        hits,
        skip,
    }
}

fn skip_reason(old: &str, new: &str, changed: bool, opts: &SkipOptions) -> Option<SkipReason> {
    let matches = |pattern: &str| Regex::new(pattern).ok().and_then(|re| re.is_match(old).ok()).unwrap_or(false);
    if let Some(p) = opts.if_contains.as_deref().filter(|p| !p.is_empty())
        && matches(p)
    {
        return Some(SkipReason::Contains { pattern: p.to_owned() });
    }
    if let Some(p) = opts.if_not_contains.as_deref().filter(|p| !p.is_empty())
        && !matches(p)
    {
        return Some(SkipReason::DoesNotContain { pattern: p.to_owned() });
    }
    if opts.if_no_change && !changed {
        return Some(SkipReason::NoChange);
    }
    if opts.if_whitespace_only && changed && strip_ws(old) == strip_ws(new) {
        return Some(SkipReason::WhitespaceOnly);
    }
    None
}

fn strip_ws(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn auto_summary(hits: &[RuleHit]) -> String {
    hits.iter()
        .filter(|h| h.replacements > 0)
        .map(|h| if h.replacements > 1 { format!("{} ({}×)", h.label, h.replacements) } else { h.label.clone() })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Rule;

    fn set(rules: &[(&str, &str, &str)]) -> RuleSet {
        RuleSet {
            rules: rules
                .iter()
                .enumerate()
                .map(|(i, (name, f, r))| Rule {
                    id: i.to_string(),
                    name: (*name).into(),
                    find: (*f).into(),
                    replace: (*r).into(),
                    ..Rule::default()
                })
                .collect(),
            ..RuleSet::default()
        }
    }

    #[test]
    fn end_to_end_with_protection_and_summary() {
        let text = "teh cat. <!-- teh --> teh  dog\n";
        let r = process(text, &set(&[("typo", "teh", "the"), ("spaces", "  +", " ")]), &ProcessOptions::default());
        assert_eq!(r.new_text, "the cat. <!-- teh --> the dog\n");
        assert!(r.changed && r.skip.is_none());
        assert_eq!(r.auto_summary, "typo (2×), spaces");
        assert_eq!(r.protected_regions, 1);
        assert_eq!(r.diff.hunks.len(), 1);
    }

    #[test]
    fn skips_when_nothing_changes() {
        let r = process("fine", &set(&[("t", "teh", "the")]), &ProcessOptions::default());
        assert_eq!(r.skip, Some(SkipReason::NoChange));
        assert!(r.diff.is_empty());
    }

    #[test]
    fn skip_conditions() {
        let mut opts = ProcessOptions::default();
        opts.skip.if_contains = Some(r"\{\{[Ii]n use".into());
        let r = process("{{In use}} teh", &set(&[("t", "teh", "the")]), &opts);
        assert!(matches!(r.skip, Some(SkipReason::Contains { .. })));

        let mut opts = ProcessOptions::default();
        opts.skip.if_whitespace_only = true;
        let r = process("a  b", &set(&[("t", "  ", " ")]), &opts);
        assert_eq!(r.skip, Some(SkipReason::WhitespaceOnly));
    }

    #[test]
    fn damaging_a_protected_region_is_refused() {
        let r = process("a <!-- x --> b", &set(&[("greedy", "a.*b", "z")]), &ProcessOptions::default());
        assert!(matches!(r.skip, Some(SkipReason::ProtectedRegionDamaged { .. })));
        assert_eq!(r.new_text, "a <!-- x --> b");
        assert!(!r.changed);
    }
}
