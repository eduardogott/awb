//! The individual general fixes. See `docs` of each function for behaviour;
//! they follow AjustesPlus's wikitext fixes.

use super::urls::{clean_trackers, google_books as books_url, map_urls};
use super::wikitext::{Template, file_link_spans, map_links, map_templates, refs, splice};
use super::{FixContext, Out};
use crate::scope::{heading_of, template_spans};
use fancy_regex::Regex;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::OnceLock;

type R = (String, usize);

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).unwrap())
}

/// Same title as MediaWiki compares them: spaces for underscores, first letter case-insensitive.
fn same_title(a: &str, b: &str) -> bool {
    normalize_title(a) == normalize_title(b)
}

fn normalize_title(s: &str) -> String {
    let s = s.replace('_', " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

fn is_language_code(prefix: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    re(&RE, r"^[a-z]{2,3}(?:-[a-z]{2,8})*$").is_match(prefix).unwrap_or(false)
}

/// Namespace of a link target: `Main`, `Other` (namespace or interwiki) or `Interlanguage`.
#[derive(PartialEq)]
enum LinkNs {
    Main,
    Other,
    Interlanguage,
}

fn link_ns(target: &str, cx: &FixContext) -> LinkNs {
    let t = target.trim_start();
    if t.starts_with(':') {
        return LinkNs::Other;
    }
    let Some((prefix, _)) = t.split_once(':') else { return LinkNs::Main };
    let p = prefix.trim().replace('_', " ").to_lowercase();
    if cx.namespace_prefixes.contains(&p) {
        LinkNs::Other
    } else if is_language_code(&p) {
        LinkNs::Interlanguage
    } else if [
        "w",
        "wikt",
        "wiktionary",
        "commons",
        "c",
        "m",
        "meta",
        "s",
        "q",
        "b",
        "n",
        "v",
        "d",
        "mw",
        "species",
        "voy",
    ]
    .contains(&p.as_str())
    {
        LinkNs::Other
    } else {
        LinkNs::Main
    }
}

// ---------- templates ----------

/// The same parameter twice in a template: identical or empty copies go,
/// keeping the last filled one; different values only raise a notice.
pub fn duplicate_params(text: &str, _: &FixContext, out: &mut Out) -> R {
    let mut count = 0;
    let new = map_templates(text, &mut |t: &mut Template| {
        let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, p) in t.parts.iter().enumerate() {
            if let Some(n) = &p.name {
                by_name.entry(n.clone()).or_default().push(i);
            }
        }
        let mut remove = Vec::new();
        for (name, idx) in by_name.iter().filter(|(_, v)| v.len() > 1) {
            let filled: Vec<usize> = idx.iter().copied().filter(|&i| !t.parts[i].value().trim().is_empty()).collect();
            let mut distinct: Vec<&str> = filled.iter().map(|&i| t.parts[i].value().trim()).collect();
            distinct.dedup();
            distinct.sort();
            distinct.dedup();
            if distinct.len() > 1 {
                out.notice("paramDiffers", format!("{name} — {{{{{}}}}}", t.name()));
                continue;
            }
            let keep = filled.last().copied().unwrap_or(*idx.last().unwrap());
            remove.extend(idx.iter().copied().filter(|&i| i != keep));
        }
        if remove.is_empty() {
            return None;
        }
        count += remove.len();
        remove.sort_unstable();
        for i in remove.into_iter().rev() {
            t.parts.remove(i);
        }
        Some(t.to_string())
    });
    (new, count)
}

fn is_citation(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("citar") || n.starts_with("cite") || n.starts_with("citation") || n.starts_with("citação")
}

/// `urlmorta`/`deadurl`/`url-status`: values the pt.wiki citation module
/// understands (`sim`/`não`).
pub fn urlmorta(text: &str, _: &FixContext, out: &mut Out) -> R {
    fn normalize(v: &str) -> Option<&'static str> {
        match v.trim().to_lowercase().as_str() {
            "yes" | "y" | "true" | "dead" | "sim" | "s" => Some("sim"),
            "no" | "n" | "false" | "live" | "não" | "nao" => Some("não"),
            _ => None,
        }
    }
    let mut count = 0;
    let new = map_templates(text, &mut |t: &mut Template| {
        if !is_citation(&t.name()) {
            return None;
        }
        let before = t.to_string();
        let dead_name = ["urlmorta", "deadurl", "dead-url"].into_iter().find(|n| t.part(n).is_some());
        if let Some(n) = dead_name {
            let p = t.part_mut(n).unwrap();
            if let Some(v) = normalize(p.value())
                && v != p.value().trim()
            {
                p.set_value(v);
            }
            if n != "urlmorta" {
                p.rename("urlmorta");
            }
        }
        if let Some(status_idx) = t.parts.iter().position(|p| p.name.as_deref() == Some("url-status")) {
            let v = t.parts[status_idx].value().trim().to_lowercase();
            let equiv = match v.as_str() {
                "live" => Some("não"),
                "dead" => Some("sim"),
                _ => None,
            };
            if let Some(equiv) = equiv {
                match t.part("urlmorta").map(|p| p.value().trim().to_owned()) {
                    None => {
                        let p = &mut t.parts[status_idx];
                        p.rename("urlmorta");
                        p.set_value(equiv);
                    }
                    Some(existing) if existing == equiv => {
                        t.parts.remove(status_idx);
                    }
                    Some(existing) => out.notice("urlmortaConflict", format!("urlmorta={existing}, url-status={v}")),
                }
            }
        }
        let after = t.to_string();
        (after != before).then(|| {
            count += 1;
            after
        })
    });
    (new, count)
}

/// Maintenance templates and their {{Multitag}} codes (pt.wiki).
const MAINTENANCE: &[&str] = &[
    "Sem cat",
    "Sem categoria",
    "Sem fontes",
    "Sem notas",
    "Mais fontes",
    "Mais notas",
    "Sem-fontes-bpv",
    "Mais notas-bpv",
    "Fontes primárias",
    "Revisão",
    "Reciclagem",
    "Wikificação",
    "Formatar referências",
    "Parcial",
    "Pesquisa inédita",
    "Publicidade",
    "Técnico",
    "Não enciclopédico",
    "Corrigir",
    "Corrigir variante",
    "Má tradução",
    "Má introdução",
    "Contextualizar",
    "Contextualizar2",
    "Links ambíguos",
    "Global",
    "Global/Brasil",
    "Global/Portugal",
    "Global/Lusofonia",
    "Expandir2",
    "Expandir",
    "Fontes secundárias",
    "Atualizar",
    "Desatualizado",
    "Tradução",
    "Órfão",
    "Sem infocaixa",
    "Conflito de interesse",
    "Factual",
    "Neutralidade",
    "Controverso",
    "Sem imagem",
    "Ligações externas",
    "Matéria de fato",
    "Fontes não fiáveis",
    "Mais notas de rodapé",
    "Cópia",
    "Promocional",
    "Curiosidades",
    "Excesso de citações",
    "Ver também",
];

/// Three or more maintenance templates at the top become
/// `{{Múltiplos problemas|…}}`; loose ones next to an existing wrapper join it.
pub fn multiple_issues(text: &str, _: &FixContext, _: &mut Out) -> R {
    let spans = template_spans(text);
    let mut tags: Vec<(Range<usize>, Template)> = Vec::new();
    let mut wrapper: Option<(Range<usize>, Template)> = None;
    let mut pos = 0;
    for span in spans {
        if !text[pos..span.start].chars().all(|c| c.is_whitespace() || ('\u{E000}'..='\u{E0FF}').contains(&c)) {
            break;
        }
        let Some(t) = Template::parse(&text[span.clone()]) else { break };
        let name = t.name();
        let lname = name.to_lowercase();
        if ["múltiplos problemas", "multiple issues", "problemas múltiplos"].contains(&lname.as_str()) {
            wrapper = Some((span.clone(), t));
        } else if lname == "multitag" {
            return (text.to_owned(), 0);
        } else if MAINTENANCE.iter().any(|m| m.to_lowercase() == lname) {
            tags.push((span.clone(), t));
        } else if !tags.is_empty() || wrapper.is_some() {
            break;
        }
        pos = span.end;
    }
    if tags.is_empty() || (wrapper.is_none() && tags.len() < 3) {
        return (text.to_owned(), 0);
    }
    let start = tags.iter().map(|t| t.0.start).chain(wrapper.iter().map(|w| w.0.start)).min().unwrap();
    let end = tags.iter().map(|t| t.0.end).chain(wrapper.iter().map(|w| w.0.end)).max().unwrap();
    let mut lines: Vec<String> = Vec::new();
    if let Some((_, w)) = &wrapper
        && let Some(first) = w.parts.iter().find(|p| p.name.is_none() || p.name.as_deref() == Some("1"))
    {
        let inner = first.value().trim();
        if !inner.is_empty() {
            lines.push(inner.to_owned());
        }
    }
    lines.extend(tags.iter().map(|(_, t)| t.to_string()));
    let new = format!("{{{{Múltiplos problemas|\n{}\n}}}}", lines.join("\n"));
    if new == text[start..end] {
        return (text.to_owned(), 0);
    }
    (format!("{}{}{}", &text[..start], new, &text[end..]), tags.len())
}

/// Notice: `{{Esboço…}}` on an article with a lot of prose.
pub fn stub_size(text: &str, _: &FixContext, out: &mut Out) -> R {
    static STUB: OnceLock<Regex> = OnceLock::new();
    if !re(&STUB, r"(?i)\{\{\s*(?:[^{}|:]+:)?\s*esbo[çc]o").is_match(text).unwrap_or(false) {
        return (text.to_owned(), 0);
    }
    let prose = prose_length(text);
    if prose > 5000 {
        out.notice("stubLarge", prose.to_string());
    }
    (text.to_owned(), 0)
}

/// Characters of running prose: no templates, refs, tables, files, headings or lists.
pub fn prose_length(text: &str) -> usize {
    let spans = template_spans(text);
    let no_tpl = splice(text, &spans.into_iter().map(|r| (r, String::new())).collect::<Vec<_>>());
    static REFS: OnceLock<Regex> = OnceLock::new();
    static TABLES: OnceLock<Regex> = OnceLock::new();
    static TAGS: OnceLock<Regex> = OnceLock::new();
    let t = re(&REFS, r"(?is)<ref\b(?:[^>/]|/(?!>))*(?:/>|>.*?</ref\s*>)").replace_all(&no_tpl, "");
    let t = re(&TABLES, r"(?ms)^\{\|.*?^\|\}").replace_all(&t, "");
    let t = re(&TAGS, r"<[^>]+>").replace_all(&t, "");
    let t: String = t
        .lines()
        .filter(|l| {
            let l = l.trim_start();
            !(l.starts_with(['=', '*', '#', ':', ';', '|', '!']) || l.starts_with("{|") || l.starts_with("__"))
        })
        .collect::<Vec<_>>()
        .join(" ");
    t.replace("'''", "").replace("''", "").split_whitespace().collect::<Vec<_>>().join(" ").chars().count()
}

// ---------- URLs ----------

pub fn trackers(text: &str, _: &FixContext, _: &mut Out) -> R {
    map_urls(text, &clean_trackers)
}

pub fn google_books(text: &str, _: &FixContext, _: &mut Out) -> R {
    map_urls(text, &books_url)
}

// ---------- links ----------

fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = (b[i + 1] as char).to_digit(16)?;
            let l = (b[i + 2] as char).to_digit(16)?;
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `[[Fo%C3%A3o]]` → `[[Foão]]`.
pub fn encoded_links(text: &str, cx: &FixContext, _: &mut Out) -> R {
    static PCT: OnceLock<Regex> = OnceLock::new();
    let pct = re(&PCT, "%[0-9A-Fa-f]{2}");
    let mut count = 0;
    let new = map_links(text, &mut |l| {
        if !pct.is_match(&l.target).unwrap_or(false) || link_ns(&l.target, cx) == LinkNs::Interlanguage {
            return None;
        }
        let dec = percent_decode(&l.target)?;
        if dec.chars().any(|c| "[]{}|<>".contains(c) || c.is_control()) {
            return None;
        }
        count += 1;
        Some(match &l.label {
            Some(lbl) => format!("[[{dec}|{lbl}]]"),
            None => format!("[[{dec}]]"),
        })
    });
    (new, count)
}

/// Simplify links: `[[Foo|Foo]]` → `[[Foo]]`, `[[Foo|Foos]]` → `[[Foo]]s`,
/// `[[Foo_bar|x]]` → `[[Foo bar|x]]`, self-links become text and external
/// links to the wiki itself become internal (outside refs).
pub fn links(text: &str, cx: &FixContext, _: &mut Out) -> R {
    let mut count = 0;
    let mut text = text.to_owned();

    // 1. [https://<host>/wiki/Foo label] → [[Foo|label]]
    if !cx.host.is_empty() {
        let mobile = cx.host.replacen('.', ".m.", 1);
        let pattern = format!(
            r"(?i)\[https?://(?:{}|{})/wiki/([^\s\]?#]+)(#[^\s\]]*)?(?:\s+([^\]\n]*))?\]",
            fancy_regex::escape(&cx.host),
            fancy_regex::escape(&mobile)
        );
        if let Ok(ext) = Regex::new(&pattern) {
            let ref_ranges: Vec<Range<usize>> = refs(&text).into_iter().map(|r| r.range).collect();
            let mut edits = Vec::new();
            for c in ext.captures_iter(text.as_str()).flatten() {
                let m = c.get(0).unwrap();
                if ref_ranges.iter().any(|r| r.contains(&m.start())) {
                    continue;
                }
                let Some(target) = percent_decode(&c[1]).map(|t| t.replace('_', " ")) else { continue };
                if target.chars().any(|ch| "[]{}|<>".contains(ch)) {
                    continue;
                }
                let anchor = c.get(2).and_then(|a| percent_decode(a.as_str())).unwrap_or_default().replace('_', " ");
                let full = format!("{target}{anchor}");
                let label = c.get(3).map(|l| l.as_str().trim()).filter(|l| !l.is_empty());
                let new = match label {
                    Some(l) if !same_title(l, &full) => format!("[[{full}|{l}]]"),
                    _ => format!("[[{full}]]"),
                };
                edits.push((m.range(), new));
            }
            count += edits.len();
            text = splice(&text, &edits);
        }
    }

    // 2. Internal links.
    static TRAIL: OnceLock<Regex> = OnceLock::new();
    let trail = re(&TRAIL, r"^[a-záâãàéêẽíóôõúüç]+$");
    let title = normalize_title(&cx.title);
    let new = map_links(&text, &mut |l| {
        if link_ns(&l.target, cx) != LinkNs::Main {
            return None;
        }
        let clean = l.target.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
        let has_anchor = clean.contains('#');
        let new = if !title.is_empty() && !has_anchor && same_title(&clean, &title) {
            Some(l.label.as_deref().filter(|x| !x.trim().is_empty()).unwrap_or(&clean).to_owned())
        } else {
            match &l.label {
                None => (clean != l.target).then(|| format!("[[{clean}]]")),
                Some(lbl) if lbl.trim().is_empty() || lbl.contains('\n') => None,
                Some(lbl) if !has_anchor && same_title(&clean, lbl) && lbl == lbl.trim() => Some(format!("[[{lbl}]]")),
                Some(lbl)
                    if !has_anchor
                        && lbl.len() > clean.len()
                        && lbl.is_char_boundary(clean.len())
                        && same_title(&lbl[..clean.len()], &clean)
                        && trail.is_match(&lbl[clean.len()..]).unwrap_or(false) =>
                {
                    Some(format!("[[{}]]{}", &lbl[..clean.len()], &lbl[clean.len()..]))
                }
                Some(lbl) => (clean != l.target).then(|| format!("[[{clean}|{lbl}]]")),
            }
        };
        let raw_len = l.range.len();
        new.filter(|n| n.len() != raw_len || *n != text[l.range.clone()]).inspect(|_| count += 1)
    });
    (new, count)
}

// ---------- structure ----------

fn clean_heading(t: &str) -> String {
    static BOLDITAL: OnceLock<Regex> = OnceLock::new();
    static BOLD: OnceLock<Regex> = OnceLock::new();
    static LINK: OnceLock<Regex> = OnceLock::new();
    static COLON: OnceLock<Regex> = OnceLock::new();
    let lead = &t[..t.len() - t.trim_start().len()];
    let trail = &t[t.trim_end().len()..];
    let mid = t.trim();
    let mid = re(&BOLDITAL, r"'''''([^']+)'''''").replace_all(mid, "''$1''");
    let mid = re(&BOLD, r"'''([^']+?)'''").replace_all(&mid, "$1");
    let mid = re(
        &LINK,
        r"(?i)\[\[(?!\s*(?:ficheiro|arquivo|imagem|file|image|categoria|category)\s*:)(?:[^\]|]*\|)?([^\]]*)\]\]",
    )
    .replace_all(&mid, "$1");
    let mid = re(&COLON, r"\s*:\s*$").replace(&mid, "");
    format!("{lead}{mid}{trail}")
}

/// Headings: no bold, links or trailing colon; balanced `=`; an empty
/// section repeating another's heading is removed. Level 1: notice.
pub fn headings(text: &str, _: &FixContext, out: &mut Out) -> R {
    let mut count = 0;
    let mut out_text = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let eol = &line[body.len()..];
        let trimmed = body.trim_end();
        let rest = &body[trimmed.len()..];
        if let Some((level, _)) = heading_of(trimmed) {
            let lead = trimmed.bytes().take_while(|&b| b == b'=').count();
            let tail = trimmed.bytes().rev().take_while(|&b| b == b'=').count();
            let inner = &trimmed[level..trimmed.len() - level];
            // When the counts differ, MediaWiki shows the extra "=" signs as text: drop them.
            let inner = if lead != tail { inner.trim_matches('=') } else { inner };
            let cleaned = clean_heading(inner);
            if level == 1 {
                out.notice("headingLevel1", cleaned.trim().to_owned());
            }
            let marks = "=".repeat(level);
            let new = format!("{marks}{cleaned}{marks}{rest}");
            if new != body && !cleaned.trim().is_empty() {
                count += 1;
                out_text.push_str(&new);
                out_text.push_str(eol);
                continue;
            }
        }
        out_text.push_str(line);
    }

    // Empty sections repeating another heading of the same level.
    let secs = crate::scope::sections(&out_text);
    let mut seen: HashMap<(usize, String), usize> = HashMap::new();
    let mut remove: Vec<(Range<usize>, String)> = Vec::new();
    let secs: Vec<_> = secs.into_iter().filter(|s| s.level > 0).collect();
    for (i, s) in secs.iter().enumerate() {
        let key = (s.level, s.heading.trim().to_lowercase());
        *seen.entry(key).or_default() += 1;
        let _ = i;
    }
    let mut kept: HashMap<(usize, String), bool> = HashMap::new();
    for s in &secs {
        let key = (s.level, s.heading.trim().to_lowercase());
        if seen[&key] < 2 {
            continue;
        }
        let body_start = out_text[s.range.clone()].find('\n').map_or(s.range.end, |i| s.range.start + i + 1);
        let body = &out_text[body_start..s.range.end];
        let empty = body.chars().all(|c| c.is_whitespace() || ('\u{E000}'..='\u{E0FF}').contains(&c));
        let has_full = secs.iter().any(|o| {
            (o.level, o.heading.trim().to_lowercase()) == key && {
                let bs = out_text[o.range.clone()].find('\n').map_or(o.range.end, |i| o.range.start + i + 1);
                !out_text[bs..o.range.end].trim().is_empty()
            }
        });
        if empty && (has_full || *kept.get(&key).unwrap_or(&false)) {
            remove.push((s.range.clone(), String::new()));
            count += 1;
        } else {
            kept.insert(key, true);
        }
    }
    if !remove.is_empty() {
        out_text = splice(&out_text, &remove);
    }
    (out_text, count)
}

/// The same category twice: the copy goes (keeping a sort key if only one has it).
pub fn duplicate_categories(text: &str, cx: &FixContext, out: &mut Out) -> R {
    let re_link = super::wikitext::link_regex();
    let mut seen: HashMap<String, (Range<usize>, String, String)> = HashMap::new(); // name -> (range, key, target)
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for c in re_link.captures_iter(text).flatten() {
        let m = c.get(0).unwrap();
        let target = c[1].to_owned();
        let Some((prefix, name)) = target.split_once(':') else { continue };
        if !cx.category_prefixes.contains(&prefix.trim().to_lowercase()) || target.trim_start().starts_with(':') {
            continue;
        }
        let name = normalize_title(name);
        let key = c.get(2).map_or(String::new(), |k| k.as_str().trim().to_owned());
        match seen.get_mut(&name) {
            None => {
                seen.insert(name, (m.range(), key, target));
            }
            Some((first_range, first_key, first_target)) => {
                if !key.is_empty() && !first_key.is_empty() && key != *first_key {
                    out.notice("categorySortKeys", format!("{name}: {first_key} / {key}"));
                    continue;
                }
                if !key.is_empty() && first_key.is_empty() {
                    edits.push((first_range.clone(), format!("[[{first_target}|{key}]]")));
                    *first_key = key.clone();
                }
                // Remove the duplicate together with its line if the line is left empty.
                let line_start = text[..m.start()].rfind('\n').map_or(0, |i| i + 1);
                let line_end = text[m.end()..].find('\n').map_or(text.len(), |i| m.end() + i);
                let alone = text[line_start..m.start()].trim().is_empty() && text[m.end()..line_end].trim().is_empty();
                let range = if alone && line_end < text.len() { line_start..line_end + 1 } else { m.range() };
                edits.push((range, String::new()));
            }
        }
    }
    let count = edits.iter().filter(|e| e.1.is_empty()).count();
    edits.sort_by_key(|e| e.0.start);
    (splice(text, &edits), count)
}

const IMAGE_WORDS: &[(&str, &[&str])] = &[
    ("thumbnail", &["miniaturadaimagem", "miniatura", "thumb", "thumbnail"]),
    ("right", &["direita", "right"]),
    ("left", &["esquerda", "left"]),
    ("none", &["nenhum", "none"]),
    ("center", &["centro", "center", "centre"]),
    ("framed", &["commoldura", "comborda", "frame", "framed", "enframed"]),
    ("frameless", &["semmoldura", "frameless"]),
    ("border", &["borda", "border", "moldura"]),
    ("upright", &["superiordireito", "upright"]),
    ("baseline", &["linhadebase", "baseline"]),
    ("sub", &["sub"]),
    ("super", &["super", "sup"]),
    ("top", &["acima", "top"]),
    ("text-top", &["text-top"]),
    ("middle", &["meio", "middle"]),
    ("bottom", &["abaixo", "bottom"]),
    ("text-bottom", &["text-bottom"]),
];
const IMAGE_PARAMS: &[(&str, &[&str])] = &[
    ("upright", &["superiordireito", "upright"]),
    ("link", &["ligação", "link"]),
    ("alt", &["alt"]),
    ("class", &["class"]),
    ("lang", &["lang"]),
    ("page", &["página", "page"]),
    ("thumbnail", &["miniaturadaimagem", "miniatura", "thumb", "thumbnail"]),
];

fn group_of(id: &str) -> &str {
    match id {
        "thumbnail" | "framed" | "frameless" => "format",
        "right" | "left" | "none" | "center" => "horizontal",
        "baseline" | "sub" | "super" | "top" | "text-top" | "middle" | "bottom" | "text-bottom" => "vertical",
        other => other,
    }
}

fn classify_image_option(o: &str) -> Option<(String, String)> {
    static WIDTH: OnceLock<Regex> = OnceLock::new();
    let o = o.trim();
    if let Some(c) = re(&WIDTH, r"^(\d*(?:x\d+)?)px$").captures(o).ok().flatten() {
        return Some(("width".into(), c[1].to_owned()));
    }
    let lower = o.to_lowercase();
    for (id, words) in IMAGE_WORDS {
        if words.contains(&lower.as_str()) {
            return Some(((*id).into(), String::new()));
        }
    }
    if let Some((k, v)) = o.split_once('=') {
        let k = k.trim().to_lowercase();
        for (id, words) in IMAGE_PARAMS {
            if words.contains(&k.as_str()) {
                return Some(((*id).into(), v.trim().to_owned()));
            }
        }
    }
    None
}

/// File links: `250 px` → `250px`, repeated or empty options removed;
/// contradicting or unknown options before the caption raise a notice.
pub fn image_options(text: &str, cx: &FixContext, out: &mut Out) -> R {
    static SPACED: OnceLock<Regex> = OnceLock::new();
    static DOUBLED: OnceLock<Regex> = OnceLock::new();
    let mut edits = Vec::new();
    for span in file_link_spans(text, &cx.file_prefixes) {
        let raw = &text[span.clone()];
        let inner = &raw[2..raw.len() - 2];
        let parts = super::wikitext::split_top_level(inner, '|');
        if parts.len() < 2 {
            continue;
        }
        let opts = &parts[1..];
        let mut seen: Vec<String> = Vec::new();
        let mut groups: HashMap<String, String> = HashMap::new();
        let mut kept: Vec<String> = Vec::new();
        let mut conflict = false;
        for (i, op) in opts.iter().enumerate() {
            let last = i == opts.len() - 1;
            let fixed = re(&SPACED, r"(?i)^(\s*)(\d+(?:x\d+)?|x\d+)\s+px(\s*)$").replace(op, "$1${2}px$3").into_owned();
            let fixed = re(&DOUBLED, r"(?i)^(\s*)(\d+(?:x\d+)?|x\d+)\s*(?:px\s*){2,}$")
                .replace(&fixed, "$1${2}px")
                .into_owned();
            if fixed.trim().is_empty() && !last {
                continue;
            }
            match classify_image_option(&fixed) {
                Some((id, value)) => {
                    let key = format!("{id}={value}");
                    if seen.contains(&key) {
                        continue;
                    }
                    let g = group_of(&id).to_owned();
                    if groups.get(&g).is_some_and(|k| *k != key) {
                        conflict = true;
                    }
                    groups.entry(g).or_insert(key.clone());
                    seen.push(key);
                }
                None if !last && !fixed.trim().is_empty() => conflict = true,
                None => {}
            }
            kept.push(fixed);
        }
        let new = format!("[[{}{}]]", parts[0], kept.iter().map(|o| format!("|{o}")).collect::<String>());
        if conflict {
            out.notice("imageOptions", parts[0].trim().to_owned());
        }
        if new != raw {
            edits.push((span, new));
        }
    }
    let count = edits.len();
    (splice(text, &edits), count)
}

// ---------- references ----------

fn content_key(c: &str) -> String {
    c.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn ref_identity(r: &super::wikitext::Ref) -> String {
    match &r.name {
        Some(n) => format!("{}\u{1}n:{n}", r.group),
        None => format!("{}\u{1}c:{}", r.group, content_key(r.content.as_deref().unwrap_or(""))),
    }
}

/// Runs of refs separated only by spaces on the same line.
fn ref_runs(text: &str, list: &[super::wikitext::Ref]) -> Vec<Vec<usize>> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for (i, r) in list.iter().enumerate() {
        let joined = i > 0 && {
            let between = &text[list[i - 1].range.end..r.range.start];
            between.trim().is_empty() && !between.contains('\n')
        };
        if joined {
            runs.last_mut().unwrap().push(i);
        } else {
            runs.push(vec![i]);
        }
    }
    runs
}

/// `texto<ref name="a" /><ref name="a" />` → `texto<ref name="a" />`.
pub fn duplicate_refs(text: &str, _: &FixContext, _: &mut Out) -> R {
    let list = refs(text);
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for run in ref_runs(text, &list) {
        let mut first: HashMap<String, usize> = HashMap::new();
        for i in run {
            let r = &list[i];
            let id = ref_identity(r);
            match first.get(&id) {
                None => {
                    first.insert(id, i);
                }
                Some(&k) => {
                    let kept = &list[k];
                    if r.content.is_some() && kept.content.is_none() {
                        // Move the content to the ref that stays.
                        edits.push((kept.range.clone(), text[r.range.clone()].to_owned()));
                    }
                    let start = text[..r.range.start].trim_end_matches([' ', '\t']).len().max(kept.range.end);
                    edits.push((start..r.range.end, String::new()));
                }
            }
        }
    }
    edits.sort_by_key(|e| e.0.start);
    let count = edits.iter().filter(|e| e.1.is_empty()).count();
    (splice(text, &edits), count)
}

/// `texto <ref>` → `texto<ref>` (not after `=`/`|`, at list starts or in preformatted lines).
pub fn space_before_ref(text: &str, _: &FixContext, _: &mut Out) -> R {
    static RE: OnceLock<Regex> = OnceLock::new();
    let r = re(&RE, r"(?i)([^\s=|!])((?:[ \t]|&nbsp;)+)(<ref\b)");
    let mut edits = Vec::new();
    for c in r.captures_iter(text).flatten() {
        let ws = c.get(2).unwrap();
        let line_start = text[..ws.start()].rfind('\n').map_or(0, |i| i + 1);
        let before = &text[line_start..ws.start()];
        if text[line_start..].starts_with(' ') || before.chars().all(|ch| "*#:;".contains(ch)) {
            continue;
        }
        edits.push((ws.range(), String::new()));
    }
    let count = edits.len();
    (splice(text, &edits), count)
}

/// `[3][1]` → `[1][3]`, using MediaWiki's numbering (first appearance per group).
pub fn order_refs(text: &str, _: &FixContext, _: &mut Out) -> R {
    let list = refs(text);
    let mut numbers: Vec<usize> = Vec::with_capacity(list.len());
    let mut counters: HashMap<String, usize> = HashMap::new();
    let mut named: HashMap<(String, String), usize> = HashMap::new();
    for r in &list {
        let c = counters.entry(r.group.clone()).or_default();
        let n = match &r.name {
            Some(name) => *named.entry((r.group.clone(), name.clone())).or_insert_with(|| {
                *c += 1;
                *c
            }),
            None => {
                *c += 1;
                *c
            }
        };
        numbers.push(n);
    }
    let mut edits = Vec::new();
    for run in ref_runs(text, &list) {
        if run.len() < 2 || run.iter().any(|&i| list[i].group != list[run[0]].group) {
            continue;
        }
        let mut sorted = run.clone();
        sorted.sort_by_key(|&i| (numbers[i], list[i].range.start));
        if sorted == run {
            continue;
        }
        let start = list[run[0]].range.start;
        let end = list[*run.last().unwrap()].range.end;
        let mut new = String::new();
        for (k, &i) in run.iter().enumerate() {
            new.push_str(&text[list[sorted[k]].range.clone()]);
            if k + 1 < run.len() {
                new.push_str(&text[list[i].range.end..list[run[k + 1]].range.start]);
            }
        }
        edits.push((start..end, new));
    }
    let count = edits.len();
    (splice(text, &edits), count)
}

// ---------- whitespace ----------

/// Trailing spaces at line ends and runs of 3+ blank lines (off by default).
pub fn whitespace(text: &str, _: &FixContext, _: &mut Out) -> R {
    static TRAIL: OnceLock<Regex> = OnceLock::new();
    static BLANK: OnceLock<Regex> = OnceLock::new();
    let a = re(&TRAIL, r"(?m)[ \t]+$").replace_all(text, "");
    let b = re(&BLANK, r"\n{3,}").replace_all(&a, "\n\n").into_owned();
    let count = usize::from(b != text);
    (b, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cx() -> FixContext {
        FixContext {
            title: "São Paulo".into(),
            lang: "pt".into(),
            host: "pt.wikipedia.org".into(),
            ..FixContext::default()
        }
        .with_defaults()
    }

    fn run(f: fn(&str, &FixContext, &mut Out) -> R, text: &str) -> (String, usize, Vec<String>) {
        let mut out = Out { notices: Vec::new(), fix: "t" };
        let (t, n) = f(text, &cx(), &mut out);
        (t, n, out.notices.into_iter().map(|n| n.code).collect())
    }

    #[test]
    fn duplicate_parameters() {
        let (t, n, notes) = run(duplicate_params, "{{Info/X | nome = A | nome = A | imagem = | imagem = B.jpg}}");
        assert_eq!(t, "{{Info/X | nome = A | imagem = B.jpg}}");
        assert_eq!((n, notes.len()), (2, 0));
        let (t, _, notes) = run(duplicate_params, "{{X|a=1|a=2}}");
        assert_eq!((t.as_str(), notes), ("{{X|a=1|a=2}}", vec!["paramDiffers".to_string()]));
    }

    #[test]
    fn urlmorta_values() {
        assert_eq!(run(urlmorta, "{{citar web |url=x |urlmorta=yes}}").0, "{{citar web |url=x |urlmorta=sim}}");
        assert_eq!(run(urlmorta, "{{citar web |url=x |deadurl=no}}").0, "{{citar web |url=x |urlmorta=não}}");
        assert_eq!(run(urlmorta, "{{cite web |url=x |url-status=live}}").0, "{{cite web |url=x |urlmorta=não}}");
        assert_eq!(run(urlmorta, "{{citar web|urlmorta=não|url-status=live}}").0, "{{citar web|urlmorta=não}}");
        assert_eq!(run(urlmorta, "{{Outra|urlmorta=yes}}").1, 0);
    }

    #[test]
    fn multiple_issue_tags() {
        let t = "{{Sem fontes|data=a}}\n{{Wikificação|data=b}}\n{{Revisão|data=c}}\n'''X''' é.";
        let (out, n, _) = run(multiple_issues, t);
        assert_eq!(n, 3);
        assert_eq!(
            out,
            "{{Múltiplos problemas|\n{{Sem fontes|data=a}}\n{{Wikificação|data=b}}\n{{Revisão|data=c}}\n}}\n'''X''' é."
        );
        assert_eq!(run(multiple_issues, "{{Sem fontes}}{{Revisão}}\ntexto").1, 0); // only two
        assert_eq!(run(multiple_issues, "texto {{Sem fontes}}{{Revisão}}{{Wikificação}}").1, 0); // not at the top
        let wrapped = "{{Múltiplos problemas|\n{{Sem fontes}}\n{{Revisão}}\n}}\n{{Wikificação}}\ntexto";
        assert_eq!(
            run(multiple_issues, wrapped).0,
            "{{Múltiplos problemas|\n{{Sem fontes}}\n{{Revisão}}\n{{Wikificação}}\n}}\ntexto"
        );
    }

    #[test]
    fn url_fixes() {
        assert_eq!(run(trackers, "[https://x.com/a?id=5&utm_source=tw x]").0, "[https://x.com/a?id=5 x]");
        assert_eq!(
            run(google_books, "https://books.google.com.br/books?id=AbC&pg=PA10&dq=x").0,
            "https://books.google.com.br/books?id=AbC&pg=PA10"
        );
    }

    #[test]
    fn link_fixes() {
        assert_eq!(run(encoded_links, "[[Fo%C3%A3o]] [[en:A%20B]]").0, "[[Foão]] [[en:A%20B]]");
        assert_eq!(
            run(links, "[[Foo|Foo]] [[Foo|Foos]] [[Foo_bar|x]] [https://pt.wikipedia.org/wiki/Foo Foo]").0,
            "[[Foo]] [[Foo]]s [[Foo bar|x]] [[Foo]]"
        );
        assert_eq!(run(links, "[[São Paulo]] é [[são_Paulo|a cidade]]").0, "São Paulo é a cidade");
        assert_eq!(
            run(links, "[[Foo|]] [[Foo#A|Foo]] [[Categoria:X|X]] [[Foo|foo]]").0,
            "[[Foo|]] [[Foo#A|Foo]] [[Categoria:X|X]] [[foo]]"
        );
        assert_eq!(run(links, "x<ref>[https://pt.wikipedia.org/wiki/Foo Foo]</ref>").1, 0);
    }

    #[test]
    fn heading_fixes() {
        assert_eq!(run(headings, "== '''História:''' ==\n").0, "== História ==\n");
        assert_eq!(run(headings, "=== [[X|Y]] ====\n").0, "=== Y ===\n");
        let (_, _, notes) = run(headings, "= Título =\ntexto");
        assert_eq!(notes, vec!["headingLevel1"]);
        assert_eq!(
            run(headings, "== Referências ==\n{{Reflist}}\n== Referências ==\n\n== Ver também ==\nx\n").0,
            "== Referências ==\n{{Reflist}}\n== Ver também ==\nx\n"
        );
    }

    #[test]
    fn category_and_image_fixes() {
        assert_eq!(run(duplicate_categories, "x\n[[Categoria:A]]\n[[Categoria:A|z]]\n").0, "x\n[[Categoria:A|z]]\n");
        let (_, _, notes) = run(duplicate_categories, "[[Categoria:A|x]] [[Categoria:A|y]]");
        assert_eq!(notes, vec!["categorySortKeys"]);
        assert_eq!(
            run(image_options, "[[Ficheiro:A.jpg|thumb|thumb||250 px|legenda]]").0,
            "[[Ficheiro:A.jpg|thumb|250px|legenda]]"
        );
        let (_, _, notes) = run(image_options, "[[File:A.jpg|left|right|x]]");
        assert_eq!(notes, vec!["imageOptions"]);
        assert_eq!(run(image_options, "[[Ficheiro:A.jpg|thumb|legenda com [[link]]]]").1, 0);
    }

    #[test]
    fn reference_fixes() {
        assert_eq!(run(duplicate_refs, r#"texto<ref name="a" /><ref name="a" />"#).0, r#"texto<ref name="a" />"#);
        assert_eq!(run(duplicate_refs, r#"t<ref name="a" /> <ref name="a">c</ref>"#).0, r#"t<ref name="a">c</ref>"#);
        assert_eq!(run(duplicate_refs, "a<ref>x</ref> b<ref>x</ref>").1, 0);
        assert_eq!(
            run(space_before_ref, "texto <ref>a</ref> |x= <ref>b</ref>").0,
            "texto<ref>a</ref> |x= <ref>b</ref>"
        );
        assert_eq!(run(space_before_ref, "* <ref>a</ref>").1, 0);
        let t = r#"a<ref name="p">1</ref> b<ref name="q">2</ref> c<ref name="q" /><ref name="p" />"#;
        assert_eq!(
            run(order_refs, t).0,
            r#"a<ref name="p">1</ref> b<ref name="q">2</ref> c<ref name="p" /><ref name="q" />"#
        );
    }

    #[test]
    fn stub_and_whitespace() {
        let long = format!("{{{{Esboço}}}}\n{}", "Palavra ".repeat(800));
        assert_eq!(run(stub_size, &long).2, vec!["stubLarge"]);
        assert!(run(stub_size, "{{Esboço}} curto").2.is_empty());
        assert_eq!(run(whitespace, "a  \n\n\n\nb").0, "a\n\nb");
    }
}
