//! The per-page pipeline:
//!
//! 1. exclusions (`{{nobots}}`, "in use", skip-if-contains, Lua `skip`)
//! 2. protect comments / nowiki / code / math
//! 3. find-and-replace rules (with scopes and conditions)
//! 4. general fixes
//! 5. restore protected regions
//! 6. Lua plugin `transform`s
//! 7. skip decisions, automatic summary and diff
//!
//! Everything here is pure (no I/O), so the UI can re-run it on every
//! keystroke in the rule editor for a live preview.

use crate::diff::{self, Diff};
use crate::exclusion;
use crate::genfixes::{self, FixContext, FixHit, GenfixOptions, Notice};
use crate::lua::{LuaEngine, Plugin};
use crate::protect::{Masked, ProtectOptions};
use crate::rules::{CompiledRuleSet, RuleError, RuleHit, RuleSet};
use fancy_regex::Regex;
use serde::{Deserialize, Serialize};

/// Names of one namespace (local name, canonical name, aliases).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NamespaceNames {
    pub id: i32,
    pub names: Vec<String>,
}

/// What the pipeline knows about the wiki.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SiteContext {
    /// Content language, e.g. `pt`.
    pub lang: String,
    /// e.g. `pt.wikipedia.org`.
    pub host: String,
    pub namespaces: Vec<NamespaceNames>,
}

/// What the pipeline knows about the page being processed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PageContext {
    pub title: String,
    pub namespace: i32,
    /// Categories as returned by the API (with namespace prefix).
    pub categories: Vec<String>,
    /// Templates transcluded on the page (with namespace prefix).
    pub templates: Vec<String>,
    /// The logged-in account, for `{{bots|deny=…}}`.
    pub username: Option<String>,
    pub site: SiteContext,
}

impl PageContext {
    fn fix_context(&self) -> FixContext {
        let names = |id: i32| -> Vec<String> {
            self.site
                .namespaces
                .iter()
                .filter(|n| n.id == id)
                .flat_map(|n| n.names.iter().map(|x| x.replace('_', " ").to_lowercase()))
                .collect()
        };
        FixContext {
            title: self.title.clone(),
            lang: self.site.lang.clone(),
            host: self.site.host.clone(),
            file_prefixes: names(6),
            category_prefixes: names(14),
            namespace_prefixes: self
                .site
                .namespaces
                .iter()
                .filter(|n| n.id != 0)
                .flat_map(|n| n.names.iter().map(|x| x.replace('_', " ").to_lowercase()))
                .filter(|x| !x.is_empty())
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SkipOptions {
    /// Skip when nothing changes.
    pub if_no_change: bool,
    /// Skip when only general fixes changed the page (no cosmetic-only edits).
    pub if_only_genfixes: bool,
    /// Skip pages carrying an "in use" banner (see `in_use_templates`).
    pub if_in_use: bool,
    pub in_use_templates: Vec<String>,
    /// Honour `{{nobots}}` and `{{bots|allow=…|deny=…}}`.
    pub respect_bots: bool,
    /// Skip when the only changes are whitespace.
    pub if_whitespace_only: bool,
    /// Skip when the original text matches this regex.
    pub if_contains: Option<String>,
    /// Skip when the original text does not match this regex.
    pub if_not_contains: Option<String>,
}

impl Default for SkipOptions {
    fn default() -> Self {
        SkipOptions {
            if_no_change: true,
            if_only_genfixes: true,
            if_in_use: true,
            in_use_templates: exclusion::DEFAULT_IN_USE_TEMPLATES.iter().map(|s| s.to_string()).collect(),
            respect_bots: true,
            if_whitespace_only: false,
            if_contains: None,
            if_not_contains: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProcessOptions {
    pub protect: ProtectOptions,
    pub skip: SkipOptions,
    pub genfixes: GenfixOptions,
    /// Lua plugins (only enabled ones run).
    pub plugins: Vec<Plugin>,
    /// Unchanged lines shown around each diff hunk.
    pub diff_context: usize,
}

impl Default for ProcessOptions {
    fn default() -> Self {
        ProcessOptions {
            protect: ProtectOptions::default(),
            skip: SkipOptions::default(),
            genfixes: GenfixOptions::default(),
            plugins: Vec::new(),
            diff_context: 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SkipReason {
    NoChange,
    OnlyGenfixes,
    WhitespaceOnly,
    InUse {
        template: String,
    },
    BotsDenied {
        template: String,
    },
    Contains {
        pattern: String,
    },
    DoesNotContain {
        pattern: String,
    },
    /// A Lua plugin's `skip` returned a reason.
    Plugin {
        plugin: String,
        reason: String,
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
    /// General fixes that changed something.
    pub fix_hits: Vec<FixHit>,
    /// Plugins whose `transform` changed the text.
    pub plugin_hits: Vec<String>,
    /// Things to check by hand (from fixes and plugins).
    pub notices: Vec<Notice>,
    /// Lines written with `awb.log` by plugins and Lua conditions.
    pub plugin_log: Vec<String>,
    pub skip: Option<SkipReason>,
    /// e.g. "Fix typos (3×), Remove trailing spaces; ligações"
    pub auto_summary: String,
    pub protected_regions: usize,
    pub diff: Diff,
}

/// Run `rules` over `text` with `opts`.
pub fn process(text: &str, rules: &RuleSet, opts: &ProcessOptions, ctx: &PageContext) -> ProcessResult {
    let compiled = CompiledRuleSet::compile(rules);
    process_compiled(text, &compiled, opts, ctx)
}

fn plugin_notice(name: &str, message: &str) -> Notice {
    Notice { fix: "plugin".into(), code: "pluginError".into(), detail: format!("{name}: {message}") }
}

pub fn process_compiled(
    text: &str,
    rules: &CompiledRuleSet,
    opts: &ProcessOptions,
    ctx: &PageContext,
) -> ProcessResult {
    let mut notices = Vec::new();
    let plugins: Vec<&Plugin> = opts.plugins.iter().filter(|p| p.enabled && !p.code.trim().is_empty()).collect();

    // Lua only when something needs it.
    let mut lua = None;
    if rules.uses_lua() || !plugins.is_empty() {
        match LuaEngine::new(ctx) {
            Ok(mut engine) => {
                for p in &plugins {
                    if let Err(e) = engine.load_plugin(p) {
                        notices.push(plugin_notice(&p.name, &e));
                    }
                }
                lua = Some(engine);
            }
            Err(e) => notices.push(plugin_notice("Lua", &e)),
        }
    }

    let mut skip = pre_skip(text, &opts.skip, ctx);
    if skip.is_none()
        && let Some(engine) = &lua
    {
        match engine.plugin_skip(text) {
            Ok(Some((plugin, reason))) => skip = Some(SkipReason::Plugin { plugin, reason }),
            Ok(None) => {}
            Err((name, e)) => notices.push(plugin_notice(&name, &e)),
        }
    }

    // Rules and general fixes work on the masked text.
    let masked = Masked::new(text, opts.protect);
    let (after_rules, hits) = rules.apply_with(&masked.text, ctx, lua.as_ref());
    let (after_fixes, fix_hits, mut fix_notices) = genfixes::apply(&after_rules, &ctx.fix_context(), &opts.genfixes);
    notices.append(&mut fix_notices);
    let rules_changed = after_rules != masked.text;

    let mut new_text = match masked.restore(&after_fixes) {
        Ok(t) => t,
        Err(message) => {
            skip = Some(SkipReason::ProtectedRegionDamaged { message });
            text.to_owned()
        }
    };

    // Plugins see (and may change) the whole text.
    let mut plugin_hits = Vec::new();
    if let Some(engine) = &lua
        && !matches!(skip, Some(SkipReason::ProtectedRegionDamaged { .. }))
    {
        match engine.plugin_transform(&new_text) {
            Ok((out, by)) => {
                new_text = out;
                plugin_hits = by;
            }
            Err((name, e)) => notices.push(plugin_notice(&name, &e)),
        }
    }
    let plugin_log = lua.as_ref().map(LuaEngine::take_logs).unwrap_or_default();

    let changed = new_text != text;
    if skip.is_none() {
        skip = post_skip(text, &new_text, changed, rules_changed || !plugin_hits.is_empty(), &opts.skip);
    }

    // Hits for fixes that didn't survive (e.g. only-genfixes skip) still show in the UI.
    ProcessResult {
        auto_summary: auto_summary(&hits, &fix_hits, &plugin_hits),
        diff: diff::diff(text, &new_text, opts.diff_context),
        protected_regions: masked.region_count(),
        rule_errors: rules.errors.clone(),
        new_text,
        changed,
        hits,
        fix_hits,
        plugin_hits,
        notices,
        plugin_log,
        skip,
    }
}

/// Checks on the original page, before any change.
fn pre_skip(old: &str, opts: &SkipOptions, ctx: &PageContext) -> Option<SkipReason> {
    if opts.respect_bots
        && let Some(template) = exclusion::bots_denied(old, ctx.username.as_deref())
    {
        return Some(SkipReason::BotsDenied { template });
    }
    if opts.if_in_use
        && let Some(template) = exclusion::in_use_template(old, &opts.in_use_templates)
    {
        return Some(SkipReason::InUse { template });
    }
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
    None
}

/// Checks on the result.
fn post_skip(old: &str, new: &str, changed: bool, substantive: bool, opts: &SkipOptions) -> Option<SkipReason> {
    if opts.if_no_change && !changed {
        return Some(SkipReason::NoChange);
    }
    if opts.if_only_genfixes && changed && !substantive {
        return Some(SkipReason::OnlyGenfixes);
    }
    if opts.if_whitespace_only && changed && strip_ws(old) == strip_ws(new) {
        return Some(SkipReason::WhitespaceOnly);
    }
    None
}

fn strip_ws(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn auto_summary(hits: &[RuleHit], fixes: &[FixHit], plugins: &[String]) -> String {
    let rules: Vec<String> = hits
        .iter()
        .filter(|h| h.replacements > 0)
        .map(|h| if h.replacements > 1 { format!("{} ({}×)", h.label, h.replacements) } else { h.label.clone() })
        .chain(plugins.iter().cloned())
        .collect();
    let fixes: Vec<String> = fixes.iter().filter(|f| !f.summary.is_empty()).map(|f| f.summary.clone()).collect();
    match (rules.is_empty(), fixes.is_empty()) {
        (_, true) => rules.join(", "),
        (true, false) => fixes.join(", "),
        (false, false) => format!("{}; {}", rules.join(", "), fixes.join(", ")),
    }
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
        let r = process(
            text,
            &set(&[("typo", "teh", "the"), ("spaces", "  +", " ")]),
            &ProcessOptions::default(),
            &PageContext::default(),
        );
        assert_eq!(r.new_text, "the cat. <!-- teh --> the dog\n");
        assert!(r.changed && r.skip.is_none());
        assert_eq!(r.auto_summary, "typo (2×), spaces");
        assert_eq!(r.protected_regions, 1);
        assert_eq!(r.diff.hunks.len(), 1);
    }

    #[test]
    fn skips_when_nothing_changes() {
        let r = process("fine", &set(&[("t", "teh", "the")]), &ProcessOptions::default(), &PageContext::default());
        assert_eq!(r.skip, Some(SkipReason::NoChange));
        assert!(r.diff.is_empty());
    }

    #[test]
    fn skip_conditions() {
        let mut opts = ProcessOptions::default();
        opts.skip.if_contains = Some(r"\{\{[Ss]emi-protegida".into());
        let r = process("{{Semi-protegida}} teh", &set(&[("t", "teh", "the")]), &opts, &PageContext::default());
        assert!(matches!(r.skip, Some(SkipReason::Contains { .. })));

        let mut opts = ProcessOptions::default();
        opts.skip.if_whitespace_only = true;
        let r = process("a  b", &set(&[("t", "  ", " ")]), &opts, &PageContext::default());
        assert_eq!(r.skip, Some(SkipReason::WhitespaceOnly));
    }

    #[test]
    fn in_use_and_bots_are_skipped_by_default() {
        let rules = set(&[("t", "teh", "the")]);
        let r = process("{{Em uso}} teh", &rules, &ProcessOptions::default(), &PageContext::default());
        assert_eq!(r.skip, Some(SkipReason::InUse { template: "Em uso".into() }));
        let ctx = PageContext { username: Some("Eduardo".into()), ..PageContext::default() };
        let r = process("{{bots|deny=Eduardo}} teh", &rules, &ProcessOptions::default(), &ctx);
        assert!(matches!(r.skip, Some(SkipReason::BotsDenied { .. })));
        let mut opts = ProcessOptions::default();
        opts.skip.if_in_use = false;
        opts.skip.respect_bots = false;
        assert!(process("{{nobots}}{{Em uso}} teh", &rules, &opts, &ctx).skip.is_none());
    }

    #[test]
    fn genfixes_ride_along_but_never_alone() {
        let ctx =
            PageContext { site: SiteContext { lang: "pt".into(), ..SiteContext::default() }, ..PageContext::default() };
        let text = "teh [[Foo|Foo]] <!-- [[Bar|Bar]] -->";
        let r = process(text, &set(&[("typo", "teh", "the")]), &ProcessOptions::default(), &ctx);
        assert_eq!(r.new_text, "the [[Foo]] <!-- [[Bar|Bar]] -->");
        assert_eq!(r.auto_summary, "typo; ligações");
        assert!(r.skip.is_none());
        // Only the general fix would change the page: skipped.
        let r = process("[[Foo|Foo]]", &set(&[("typo", "teh", "the")]), &ProcessOptions::default(), &ctx);
        assert_eq!(r.skip, Some(SkipReason::OnlyGenfixes));
        let mut opts = ProcessOptions::default();
        opts.skip.if_only_genfixes = false;
        assert!(process("[[Foo|Foo]]", &set(&[]), &opts, &ctx).skip.is_none());
    }

    #[test]
    fn lua_plugins_skip_and_transform() {
        let mut opts = ProcessOptions::default();
        opts.genfixes.enabled = false;
        opts.plugins = vec![
            Plugin {
                name: "upper".into(),
                enabled: true,
                code: "function transform(t) return (t:gsub('gato', 'GATO')) end".into(),
            },
            Plugin { name: "off".into(), enabled: false, code: "function transform(t) return 'x' end".into() },
        ];
        let r = process("o gato", &set(&[]), &opts, &PageContext::default());
        assert_eq!(r.new_text, "o GATO");
        assert_eq!(r.plugin_hits, vec!["upper"]);
        assert_eq!(r.auto_summary, "upper");
        assert!(r.skip.is_none());

        opts.plugins = vec![Plugin {
            name: "guard".into(),
            enabled: true,
            code: "function skip(t, page) if page.namespace ~= 0 then return 'not an article' end end".into(),
        }];
        let ctx = PageContext { namespace: 2, ..PageContext::default() };
        let r = process("teh", &set(&[("t", "teh", "the")]), &opts, &ctx);
        assert_eq!(r.skip, Some(SkipReason::Plugin { plugin: "guard".into(), reason: "not an article".into() }));

        opts.plugins = vec![Plugin { name: "broken".into(), enabled: true, code: "this is not lua".into() }];
        let r = process("teh", &set(&[("t", "teh", "the")]), &opts, &PageContext::default());
        assert_eq!(r.new_text, "the");
        assert!(r.notices.iter().any(|n| n.code == "pluginError" && n.detail.starts_with("broken")));
    }

    #[test]
    fn damaging_a_protected_region_is_refused() {
        let r = process(
            "a <!-- x --> b",
            &set(&[("greedy", "a.*b", "z")]),
            &ProcessOptions::default(),
            &PageContext::default(),
        );
        assert!(matches!(r.skip, Some(SkipReason::ProtectedRegionDamaged { .. })));
        assert_eq!(r.new_text, "a <!-- x --> b");
        assert!(!r.changed);
    }
}
