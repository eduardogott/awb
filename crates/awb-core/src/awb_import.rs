//! Import AutoWikiBrowser settings files (`AutoWikiBrowserPreferences` XML,
//! written by AWB's File › Save settings).
//!
//! Converted: the find-and-replace table, skip options, the edit summary,
//! the minor flag, the general-fixes switch and the saved page list.
//! "Replace Special" (advanced) rules have no equivalent and are reported.

use crate::rules::{MatchMode, Rule, RuleSet};
use roxmltree::{Document, Node};
use serde::Serialize;

/// Skip settings found in the file (`None` = not present).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedSkip {
    pub if_no_change: Option<bool>,
    pub if_in_use: Option<bool>,
    pub if_whitespace_only: Option<bool>,
    pub if_only_genfixes: Option<bool>,
    pub skip_redirects: Option<bool>,
    pub skip_missing: Option<bool>,
    /// A regex (converted from AWB's text/regex + case options).
    pub if_contains: Option<String>,
    pub if_not_contains: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedSettings {
    pub rules: RuleSet,
    pub skip: ImportedSkip,
    pub summary: Option<String>,
    pub minor: Option<bool>,
    pub genfixes: Option<bool>,
    pub titles: Vec<String>,
    /// Things that could not be converted.
    pub warnings: Vec<String>,
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.is_element() && n.tag_name().name() == name)
}

fn text_of(node: Node, name: &str) -> Option<String> {
    child(node, name).map(|n| n.text().unwrap_or("").to_owned())
}

fn bool_of(node: Node, name: &str) -> Option<bool> {
    text_of(node, name).map(|v| v.trim().eq_ignore_ascii_case("true"))
}

/// .NET `Regex.Unescape`: AWB stores plain-text finds regex-escaped.
pub fn dotnet_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('f') => out.push('\u{0C}'),
            Some('v') => out.push('\u{0B}'),
            Some('a') => out.push('\u{07}'),
            Some('e') => out.push('\u{1B}'),
            Some('u') => {
                let hex: String = (0..4).filter_map(|_| chars.next()).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(ch) => out.push(ch),
                    None => out.push_str(&format!("\\u{hex}")),
                }
            }
            Some('x') => {
                let hex: String = (0..2).filter_map(|_| chars.next()).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(ch) => out.push(ch),
                    None => out.push_str(&format!("\\x{hex}")),
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// AWB's skip "does (not) contain" settings as a regex.
fn skip_pattern(node: Node, prefix: &str) -> Option<String> {
    if !bool_of(node, prefix).unwrap_or(false) {
        return None;
    }
    let text = text_of(node, &format!("{prefix}Text")).filter(|t| !t.is_empty())?;
    let is_regex = bool_of(node, &format!("{prefix}Regex")).unwrap_or(false);
    let case = bool_of(node, &format!("{prefix}CaseSensitive")).unwrap_or(false);
    let body = if is_regex { text } else { fancy_regex::escape(&text).into_owned() };
    Some(if case { body } else { format!("(?i){body}") })
}

/// Parse an AWB settings file.
pub fn parse(xml: &str, name: &str) -> crate::Result<ImportedSettings> {
    let doc =
        Document::parse(xml).map_err(|e| crate::Error::InvalidResponse(format!("not an AWB settings file: {e}")))?;
    let root = doc.root_element();
    if root.tag_name().name() != "AutoWikiBrowserPreferences" {
        return Err(crate::Error::InvalidResponse("not an AWB settings file (no AutoWikiBrowserPreferences)".into()));
    }
    let mut out = ImportedSettings::default();
    out.rules.name = name.to_owned();
    out.rules.description = "Importado das configurações do AWB".into();
    out.rules.tags = vec!["AWB".into()];

    if let Some(far) = child(root, "FindAndReplace") {
        let section_on = bool_of(far, "Enabled").unwrap_or(true);
        if let Some(reps) = child(far, "Replacements") {
            for (i, r) in reps.children().filter(|n| n.is_element()).enumerate() {
                let is_regex = bool_of(r, "IsRegex").unwrap_or(false);
                let raw_find = text_of(r, "Find").unwrap_or_default();
                if raw_find.is_empty() {
                    continue;
                }
                let opts = text_of(r, "RegularExpressionOptions").unwrap_or_default();
                let has = |flag: &str| opts.split([' ', ',']).any(|f| f.trim() == flag);
                let comment = text_of(r, "Comment").unwrap_or_default();
                out.rules.rules.push(Rule {
                    id: format!("awb-{i}"),
                    name: comment.trim().to_owned(),
                    enabled: section_on && bool_of(r, "Enabled").unwrap_or(true),
                    find: if is_regex { raw_find } else { dotnet_unescape(&raw_find) },
                    replace: text_of(r, "Replace").unwrap_or_default(),
                    mode: if is_regex { MatchMode::Regex } else { MatchMode::Plain },
                    case_sensitive: !has("IgnoreCase"),
                    multiline: has("Multiline"),
                    dot_all: has("Singleline"),
                    comment,
                    ..Rule::default()
                });
            }
        }
        if let Some(adv) = child(far, "AdvancedReps") {
            let n = adv.children().filter(|n| n.is_element()).count();
            if n > 0 {
                out.warnings.push(format!("{n} advanced (Replace Special) rule(s) were not imported"));
            }
        }
    }

    if let Some(skip) = child(root, "SkipOptions") {
        out.skip = ImportedSkip {
            if_no_change: bool_of(skip, "SkipWhenNoChanges"),
            if_in_use: bool_of(skip, "SkipInuse"),
            if_whitespace_only: bool_of(skip, "SkipWhenOnlyWhitespaceChanged"),
            if_only_genfixes: bool_of(skip, "SkipOnlyGeneralFixChanges"),
            skip_redirects: bool_of(skip, "SkipIfRedirect"),
            skip_missing: bool_of(skip, "SkipNonexistent"),
            if_contains: skip_pattern(skip, "SkipDoes"),
            if_not_contains: skip_pattern(skip, "SkipDoesNot"),
        };
    }

    if let Some(general) = child(root, "General") {
        out.summary = text_of(general, "SelectedSummary").filter(|s| !s.trim().is_empty());
        out.minor = bool_of(general, "Minor");
    }
    if let Some(edit) = child(root, "Editprefs") {
        out.genfixes = bool_of(edit, "GeneralFixes");
    }
    if let Some(list) = child(root, "List").and_then(|l| child(l, "ArticleList")) {
        for a in list.children().filter(|n| n.is_element()) {
            let title = child(a, "Name")
                .or_else(|| child(a, "Title"))
                .and_then(|n| n.text())
                .or_else(|| a.attribute("Name"))
                .or_else(|| a.text())
                .map(str::trim)
                .unwrap_or("");
            if !title.is_empty() {
                out.titles.push(title.to_owned());
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AutoWikiBrowserPreferences xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xml:space="preserve" Version="6.5.1.0">
  <Project>wikipedia</Project>
  <LanguageCode>pt</LanguageCode>
  <List>
    <ListSource>Cidades</ListSource>
    <SelectedProvider>CategoryListProvider</SelectedProvider>
    <ArticleList>
      <Article><Name>São Paulo</Name></Article>
      <Article><Name>Curitiba</Name></Article>
    </ArticleList>
  </List>
  <FindAndReplace>
    <Enabled>true</Enabled>
    <IgnoreSomeText>false</IgnoreSomeText>
    <AppendSummary>true</AppendSummary>
    <Replacements>
      <Replacement>
        <Find>\b([Tt])eh\b</Find>
        <Replace>$1he</Replace>
        <Comment>teh</Comment>
        <IsRegex>true</IsRegex>
        <Enabled>true</Enabled>
        <Minor>false</Minor>
        <BeforeOrAfter>false</BeforeOrAfter>
        <RegularExpressionOptions>IgnoreCase Multiline</RegularExpressionOptions>
      </Replacement>
      <Replacement>
        <Find>a\.b\ \(c\)</Find>
        <Replace>a.b (d)</Replace>
        <Comment />
        <IsRegex>false</IsRegex>
        <Enabled>false</Enabled>
        <Minor>false</Minor>
        <BeforeOrAfter>false</BeforeOrAfter>
        <RegularExpressionOptions>None</RegularExpressionOptions>
      </Replacement>
    </Replacements>
    <AdvancedReps><IRule /><IRule /></AdvancedReps>
  </FindAndReplace>
  <Editprefs><GeneralFixes>true</GeneralFixes></Editprefs>
  <General>
    <SelectedSummary>Correções ortográficas</SelectedSummary>
    <Minor>true</Minor>
  </General>
  <SkipOptions>
    <SkipNonexistent>true</SkipNonexistent>
    <SkipWhenNoChanges>true</SkipWhenNoChanges>
    <SkipInuse>true</SkipInuse>
    <SkipOnlyGeneralFixChanges>true</SkipOnlyGeneralFixChanges>
    <SkipIfRedirect>false</SkipIfRedirect>
    <SkipDoes>true</SkipDoes>
    <SkipDoesText>{{Em uso</SkipDoesText>
    <SkipDoesRegex>false</SkipDoesRegex>
    <SkipDoesCaseSensitive>false</SkipDoesCaseSensitive>
    <SkipDoesNot>false</SkipDoesNot>
  </SkipOptions>
</AutoWikiBrowserPreferences>"#;

    #[test]
    fn imports_awb_settings() {
        let s = parse(SAMPLE, "Minhas regras").unwrap();
        assert_eq!(s.rules.name, "Minhas regras");
        assert_eq!(s.rules.rules.len(), 2);
        let r = &s.rules.rules[0];
        assert_eq!((r.name.as_str(), r.find.as_str(), r.replace.as_str()), ("teh", r"\b([Tt])eh\b", "$1he"));
        assert!(!r.case_sensitive && r.multiline && !r.dot_all && r.enabled && r.mode == MatchMode::Regex);
        let p = &s.rules.rules[1];
        assert_eq!((p.find.as_str(), p.mode, p.enabled, p.case_sensitive), ("a.b (c)", MatchMode::Plain, false, true));
        assert_eq!(s.summary.as_deref(), Some("Correções ortográficas"));
        assert_eq!((s.minor, s.genfixes), (Some(true), Some(true)));
        assert_eq!(s.skip.if_in_use, Some(true));
        assert_eq!(s.skip.skip_redirects, Some(false));
        assert_eq!(s.skip.if_contains.as_deref(), Some(r"(?i)\{\{Em uso"));
        assert_eq!(s.skip.if_not_contains, None);
        assert_eq!(s.titles, vec!["São Paulo", "Curitiba"]);
        assert_eq!(s.warnings.len(), 1);
        // The imported rules actually work.
        let compiled = crate::rules::CompiledRuleSet::compile(&s.rules);
        assert_eq!(compiled.apply("Teh cat").0, "The cat");
    }

    #[test]
    fn rejects_other_files() {
        assert!(parse("<foo/>", "x").is_err());
        assert!(parse("not xml", "x").is_err());
    }

    #[test]
    fn dotnet_unescaping() {
        assert_eq!(dotnet_unescape(r"\[\[a\]\]\ \té\\"), "[[a]] \té\\");
    }
}
