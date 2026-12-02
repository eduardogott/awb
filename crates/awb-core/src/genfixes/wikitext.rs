//! Small wikitext helpers for general fixes: template calls, wikilinks and
//! references. Forgiving by design: anything unusual is left untouched.

use crate::scope::template_spans;
use fancy_regex::Regex;
use std::ops::Range;
use std::sync::OnceLock;

/// Split on `sep` at nesting depth 0 (outside `{{…}}`, `[[…]]` and `<…>`).
pub fn split_top_level(s: &str, sep: char) -> Vec<&str> {
    let b = s.as_bytes();
    let (mut braces, mut brackets, mut out, mut last, mut i) = (0i32, 0i32, Vec::new(), 0, 0);
    while i < b.len() {
        match b[i] {
            b'{' if b.get(i + 1) == Some(&b'{') => {
                braces += 1;
                i += 2;
                continue;
            }
            b'}' if b.get(i + 1) == Some(&b'}') && braces > 0 => {
                braces -= 1;
                i += 2;
                continue;
            }
            b'[' if b.get(i + 1) == Some(&b'[') => {
                brackets += 1;
                i += 2;
                continue;
            }
            b']' if b.get(i + 1) == Some(&b']') && brackets > 0 => {
                brackets -= 1;
                i += 2;
                continue;
            }
            c if c as char == sep && braces == 0 && brackets == 0 => {
                out.push(&s[last..i]);
                last = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&s[last..]);
    out
}

/// One `|…` part of a template call.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Exactly as written (without the leading `|`).
    pub raw: String,
    /// Trimmed parameter name for named parts.
    pub name: Option<String>,
}

impl Part {
    pub fn parse(raw: &str) -> Part {
        let name = split_top_level(raw, '=')
            .first()
            .filter(|_| split_top_level(raw, '=').len() > 1)
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty() && !n.contains('\n'));
        Part { raw: raw.to_owned(), name }
    }

    /// The value (after the first top-level `=` for named parts), untrimmed.
    pub fn value(&self) -> &str {
        if self.name.is_some() {
            let first = split_top_level(&self.raw, '=')[0].len();
            &self.raw[first + 1..]
        } else {
            &self.raw
        }
    }

    /// Replace the value, keeping the surrounding whitespace.
    pub fn set_value(&mut self, value: &str) {
        let old = self.value().to_owned();
        let lead = &old[..old.len() - old.trim_start().len()];
        let trail = &old[old.trim_end().len()..];
        let prefix = &self.raw[..self.raw.len() - old.len()];
        self.raw = format!("{prefix}{lead}{value}{trail}");
    }

    pub fn rename(&mut self, new_name: &str) {
        if let Some(old) = &self.name {
            let first = split_top_level(&self.raw, '=')[0];
            let replaced = first.replacen(old.as_str(), new_name, 1);
            self.raw = format!("{replaced}{}", &self.raw[first.len()..]);
            self.name = Some(new_name.to_owned());
        }
    }
}

/// A parsed `{{name|…}}` call.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    /// The name segment as written (may include whitespace/newlines).
    pub name_raw: String,
    pub parts: Vec<Part>,
}

impl Template {
    pub fn parse(raw: &str) -> Option<Template> {
        let inner = raw.strip_prefix("{{")?.strip_suffix("}}")?;
        if inner.starts_with('{') || inner.starts_with('#') {
            return None; // template parameter or parser function
        }
        let mut segs = split_top_level(inner, '|').into_iter();
        let name_raw = segs.next()?.to_owned();
        if name_raw.contains(':') && name_raw.trim_start().starts_with('#') {
            return None;
        }
        Some(Template { name_raw, parts: segs.map(Part::parse).collect() })
    }

    /// Normalised name: no namespace prefix, spaces for underscores, first letter uppercase.
    pub fn name(&self) -> String {
        normalize_name(&self.name_raw)
    }

    pub fn part(&self, name: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.name.as_deref() == Some(name))
    }

    pub fn part_mut(&mut self, name: &str) -> Option<&mut Part> {
        self.parts.iter_mut().find(|p| p.name.as_deref() == Some(name))
    }
}

impl std::fmt::Display for Template {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{{{{{}", self.name_raw)?;
        for p in &self.parts {
            write!(f, "|{}", p.raw)?;
        }
        write!(f, "}}}}")
    }
}

pub fn normalize_name(raw: &str) -> String {
    let s = raw.trim().replace('_', " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = match s.split_once(':') {
        Some((ns, rest))
            if matches!(ns.trim().to_lowercase().as_str(), "predefinição" | "template" | "predefinicao") =>
        {
            rest.trim().to_owned()
        }
        _ => s,
    };
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Rewrite every template call (innermost first). `f` returns the new text
/// for a template, or `None` to keep it.
pub fn map_templates(text: &str, f: &mut dyn FnMut(&mut Template) -> Option<String>) -> String {
    let spans = template_spans(text);
    if spans.is_empty() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for span in spans {
        out.push_str(&text[last..span.start]);
        let raw = &text[span.clone()];
        // Inner templates first.
        let inner = &raw[2..raw.len() - 2];
        let rebuilt = format!("{{{{{}}}}}", map_templates(inner, f));
        let replaced = Template::parse(&rebuilt).and_then(|mut t| f(&mut t)).unwrap_or(rebuilt);
        out.push_str(&replaced);
        last = span.end;
    }
    out.push_str(&text[last..]);
    out
}

/// A `[[target|label]]` link (no nested brackets in the target).
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub range: Range<usize>,
    pub target: String,
    pub label: Option<String>,
}

pub fn link_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[\[([^\[\]{}|\n\x7f]+)(?:\|((?:[^\[\]\n]|\[(?!\[)|\](?!\]))*))?\]\]").unwrap())
}

/// Rewrite simple links. `f(link) -> Some(new)` replaces the whole `[[…]]`.
pub fn map_links(text: &str, f: &mut dyn FnMut(&Link) -> Option<String>) -> String {
    let re = link_regex();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for caps in re.captures_iter(text).flatten() {
        let m = caps.get(0).unwrap();
        let link =
            Link { range: m.range(), target: caps[1].to_owned(), label: caps.get(2).map(|l| l.as_str().to_owned()) };
        if let Some(new) = f(&link) {
            out.push_str(&text[last..m.start()]);
            out.push_str(&new);
            last = m.end();
        }
    }
    out.push_str(&text[last..]);
    out
}

/// File links with nested links in their captions: `[[File:x|…[[a]]…]]`.
pub fn file_link_spans(text: &str, prefixes: &[String]) -> Vec<Range<usize>> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == b'[' && b[i + 1] == b'[' {
            let rest = &text[i + 2..];
            let ns = rest.split(':').next().unwrap_or("").trim().to_lowercase();
            if rest.contains(':') && prefixes.iter().any(|p| p == &ns) {
                let mut depth = 0;
                let mut j = i;
                while j + 1 < b.len() {
                    if b[j] == b'[' && b[j + 1] == b'[' {
                        depth += 1;
                        j += 2;
                        continue;
                    }
                    if b[j] == b']' && b[j + 1] == b']' {
                        depth -= 1;
                        j += 2;
                        if depth == 0 {
                            break;
                        }
                        continue;
                    }
                    j += 1;
                }
                if depth == 0 {
                    out.push(i..j);
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// A `<ref>` tag.
#[derive(Debug, Clone, PartialEq)]
pub struct Ref {
    pub range: Range<usize>,
    pub name: Option<String>,
    pub group: String,
    /// `None` for self-closing `<ref name="x" />`.
    pub content: Option<String>,
}

fn attr(attrs: &str, key: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"(?i)\b(name|group)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'/>]+))"#).unwrap());
    re.captures_iter(attrs)
        .flatten()
        .find(|c| c[1].eq_ignore_ascii_case(key))
        .map(|c| c.get(2).or(c.get(3)).or(c.get(4)).map_or(String::new(), |m| m.as_str().trim().to_owned()))
}

/// All `<ref>` tags outside `<references>…</references>`.
pub fn refs(text: &str) -> Vec<Ref> {
    static RE: OnceLock<Regex> = OnceLock::new();
    static LIST: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?is)<ref\b((?:[^>/]|/(?!>))*)(?:/>|>(.*?)</ref\s*>)").unwrap());
    let list = LIST.get_or_init(|| Regex::new(r"(?is)<references\b[^>]*>.*?</references\s*>").unwrap());
    let lists: Vec<Range<usize>> = list.find_iter(text).flatten().map(|m| m.range()).collect();
    re.captures_iter(text)
        .flatten()
        .filter_map(|c| {
            let m = c.get(0)?;
            if lists.iter().any(|l| l.contains(&m.start())) {
                return None;
            }
            let attrs = c.get(1).map_or("", |a| a.as_str());
            Some(Ref {
                range: m.range(),
                name: attr(attrs, "name").filter(|n| !n.is_empty()),
                group: attr(attrs, "group").unwrap_or_default(),
                content: c.get(2).map(|x| x.as_str().to_owned()),
            })
        })
        .collect()
}

/// Apply replacements (sorted by start, non-overlapping).
pub fn splice(text: &str, edits: &[(Range<usize>, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (r, new) in edits {
        if r.start < last {
            continue;
        }
        out.push_str(&text[last..r.start]);
        out.push_str(new);
        last = r.end;
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_respecting_nesting() {
        assert_eq!(split_top_level("a|b{{x|y}}|[[c|d]]|e", '|'), vec!["a", "b{{x|y}}", "[[c|d]]", "e"]);
    }

    #[test]
    fn template_roundtrip_and_parts() {
        let raw = "{{Citar web |url=http://x |título= A = B |acessodata=1 }}";
        let mut t = Template::parse(raw).unwrap();
        assert_eq!(t.to_string(), raw);
        assert_eq!(t.name(), "Citar web");
        assert_eq!(t.part("título").unwrap().value(), " A = B ");
        t.part_mut("acessodata").unwrap().set_value("2");
        t.part_mut("url").unwrap().rename("urlx");
        assert_eq!(t.to_string(), "{{Citar web |urlx=http://x |título= A = B |acessodata=2 }}");
        assert!(Template::parse("{{{1}}}").is_none());
        assert!(Template::parse("{{#if:a|b}}").is_none());
    }

    #[test]
    fn maps_nested_templates() {
        let out = map_templates("{{A|x={{B|y}}}} {{C}}", &mut |t| Some(format!("<{}>", t.name())));
        assert_eq!(out, "<A> <C>");
        let out = map_templates("{{A|x={{B}}}}", &mut |t| (t.name() == "B").then(|| "b".into()));
        assert_eq!(out, "{{A|x=b}}");
    }

    #[test]
    fn finds_refs() {
        let t = r#"a<ref name="x">c</ref> b<ref name=x /> <ref group=n>d</ref><references><ref name="y">z</ref></references>"#;
        let r = refs(t);
        assert_eq!(r.len(), 3);
        assert_eq!((r[0].name.as_deref(), r[0].content.as_deref()), (Some("x"), Some("c")));
        assert_eq!((r[1].name.as_deref(), r[1].content.as_deref()), (Some("x"), None));
        assert_eq!(r[2].group, "n");
    }

    #[test]
    fn file_links_with_nested_captions() {
        let t = "a [[Ficheiro:X.jpg|thumb|legenda com [[link]]]] b";
        let s = file_link_spans(t, &["ficheiro".into()]);
        assert_eq!(&t[s[0].clone()], "[[Ficheiro:X.jpg|thumb|legenda com [[link]]]]");
    }
}
