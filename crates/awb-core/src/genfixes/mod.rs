//! General fixes: safe, well-known cleanups applied alongside the user's
//! rules, ported from the wikitext fixes of
//! [AjustesPlus](https://github.com/eduardogott/AjustesPlus).
//!
//! Each fix is a pure function on (masked) wikitext. Fixes that depend on a
//! wiki's conventions only run on that wiki's language. A fix can also raise
//! *notices*: things worth a human look that are not changed automatically.

mod fixes;
pub mod urls;
pub mod wikitext;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What fixes need to know about the page and the wiki.
#[derive(Debug, Clone, Default)]
pub struct FixContext {
    pub title: String,
    /// Content language of the wiki, e.g. `pt`.
    pub lang: String,
    /// Host of the wiki, e.g. `pt.wikipedia.org`.
    pub host: String,
    /// Lowercase names/aliases for the File namespace (6).
    pub file_prefixes: Vec<String>,
    /// Lowercase names/aliases for the Category namespace (14).
    pub category_prefixes: Vec<String>,
    /// Lowercase names/aliases of every non-main namespace.
    pub namespace_prefixes: Vec<String>,
}

impl FixContext {
    pub(crate) fn with_defaults(mut self) -> Self {
        if self.file_prefixes.is_empty() {
            self.file_prefixes = ["file", "image", "ficheiro", "arquivo", "imagem"].map(String::from).to_vec();
        }
        if self.category_prefixes.is_empty() {
            self.category_prefixes = ["category", "categoria"].map(String::from).to_vec();
        }
        if self.namespace_prefixes.is_empty() {
            self.namespace_prefixes = [
                "talk",
                "user",
                "user talk",
                "project",
                "wikipedia",
                "wikipédia",
                "file",
                "image",
                "ficheiro",
                "arquivo",
                "imagem",
                "mediawiki",
                "template",
                "predefinição",
                "help",
                "ajuda",
                "category",
                "categoria",
                "portal",
                "special",
                "especial",
                "media",
                "usuário",
                "usuária",
                "discussão",
                "módulo",
                "module",
                "anexo",
                "draft",
                "rascunho",
            ]
            .map(String::from)
            .to_vec();
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GenfixOptions {
    /// Master switch.
    pub enabled: bool,
    /// Per-fix overrides by id; fixes not listed use their default for the wiki.
    pub fixes: BTreeMap<String, bool>,
}

impl Default for GenfixOptions {
    fn default() -> Self {
        GenfixOptions { enabled: true, fixes: BTreeMap::new() }
    }
}

/// A fix's description for the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixInfo {
    pub id: &'static str,
    /// Languages the fix applies to (empty = every wiki).
    pub langs: &'static [&'static str],
    pub default_on: bool,
}

/// How many changes one fix made.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixHit {
    pub id: String,
    pub count: usize,
    /// Short description for the edit summary, in the wiki's language.
    pub summary: String,
}

/// Something worth checking by hand; nothing was changed for it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub fix: String,
    /// Message code (translated by the UI) with its values.
    pub code: String,
    pub detail: String,
}

pub(crate) struct Out {
    pub notices: Vec<Notice>,
    fix: &'static str,
}

impl Out {
    pub fn notice(&mut self, code: &str, detail: impl Into<String>) {
        if self.notices.len() < 100 {
            self.notices.push(Notice { fix: self.fix.to_owned(), code: code.to_owned(), detail: detail.into() });
        }
    }
}

type FixFn = fn(&str, &FixContext, &mut Out) -> (String, usize);

struct Fix {
    info: FixInfo,
    summary_pt: &'static str,
    summary_en: &'static str,
    run: FixFn,
}

const ALL: &[&str] = &[];
const PT: &[&str] = &["pt"];

fn registry() -> &'static [Fix] {
    use fixes::*;
    const fn fix(
        id: &'static str,
        langs: &'static [&'static str],
        default_on: bool,
        summary_pt: &'static str,
        summary_en: &'static str,
        run: FixFn,
    ) -> Fix {
        Fix { info: FixInfo { id, langs, default_on }, summary_pt, summary_en, run }
    }
    static FIXES: &[Fix] = &[
        fix("duplicateParams", ALL, true, "parâmetros duplicados", "duplicate parameters", duplicate_params),
        fix("trackers", ALL, true, "rastreadores em URLs", "tracking parameters", trackers),
        fix("googleBooks", ALL, true, "URLs do Google Books", "Google Books URLs", google_books),
        fix("urlmorta", PT, true, "urlmorta", "url-status", urlmorta),
        fix("encodedLinks", ALL, true, "ligações %-codificadas", "%-encoded links", encoded_links),
        fix("links", ALL, true, "ligações", "links", links),
        fix("headings", ALL, true, "cabeçalhos", "headings", headings),
        fix("duplicateCategories", ALL, true, "categorias duplicadas", "duplicate categories", duplicate_categories),
        fix("imageOptions", ALL, true, "opções de imagem", "image options", image_options),
        fix("duplicateRefs", ALL, true, "refs repetidas", "repeated refs", duplicate_refs),
        fix("spaceBeforeRef", ALL, true, "espaço antes de ref", "space before refs", space_before_ref),
        fix("orderRefs", ALL, true, "ordem das refs", "reference order", order_refs),
        fix("multipleIssues", PT, true, "{{Múltiplos problemas}}", "{{Multiple issues}}", multiple_issues),
        fix("stubSize", PT, true, "", "", stub_size),
        fix("whitespace", ALL, false, "espaços", "whitespace", whitespace),
    ];
    FIXES
}

/// Every fix, for the settings screen.
pub fn list() -> Vec<FixInfo> {
    registry().iter().map(|f| f.info.clone()).collect()
}

fn applies(f: &Fix, lang: &str, opts: &GenfixOptions) -> bool {
    let for_wiki = f.info.langs.is_empty() || f.info.langs.contains(&lang);
    for_wiki && opts.fixes.get(f.info.id).copied().unwrap_or(f.info.default_on)
}

/// Run the enabled fixes in order.
pub fn apply(text: &str, cx: &FixContext, opts: &GenfixOptions) -> (String, Vec<FixHit>, Vec<Notice>) {
    let mut hits = Vec::new();
    let mut notices = Vec::new();
    if !opts.enabled {
        return (text.to_owned(), hits, notices);
    }
    let cx = cx.clone().with_defaults();
    let lang = cx.lang.split('-').next().unwrap_or("").to_owned();
    let mut current = text.to_owned();
    for f in registry().iter().filter(|f| applies(f, &lang, opts)) {
        let mut out = Out { notices: Vec::new(), fix: f.info.id };
        let (next, count) = (f.run)(&current, &cx, &mut out);
        notices.append(&mut out.notices);
        if count > 0 && next != current {
            current = next;
            let summary = if lang == "pt" { f.summary_pt } else { f.summary_en };
            hits.push(FixHit { id: f.info.id.to_owned(), count, summary: summary.to_owned() });
        }
    }
    (current, hits, notices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_options_and_languages() {
        let cx = FixContext { lang: "en".into(), ..FixContext::default() };
        let text = "x<ref>a</ref> <ref>b</ref>\n{{Citar web|url=http://a|urlmorta=yes}}";
        let (out, hits, _) = apply(text, &cx, &GenfixOptions::default());
        assert!(out.contains("urlmorta=yes"), "pt-only fix must not run on en");
        assert!(hits.iter().all(|h| h.id != "urlmorta"));

        let pt = FixContext { lang: "pt".into(), ..FixContext::default() };
        let (out, hits, _) = apply(text, &pt, &GenfixOptions::default());
        assert!(out.contains("urlmorta=sim"));
        assert!(hits.iter().any(|h| h.id == "urlmorta" && h.summary == "urlmorta"));

        let mut opts = GenfixOptions::default();
        opts.fixes.insert("urlmorta".into(), false);
        assert!(apply(text, &pt, &opts).0.contains("urlmorta=yes"));
        opts.enabled = false;
        assert_eq!(apply(text, &pt, &opts).0, text);
    }
}
