//! URL fixes: tracking parameters and Google Books links.

use fancy_regex::Regex;
use std::sync::OnceLock;

fn trackers() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^(?:utm_[a-z0-9_]+|fbclid|gclid|gclsrc|dclid|gbraid|wbraid|msclkid|yclid|twclid|ttclid|mc_cid|mc_eid|igshid|igsh|_ga|_gl|_hsenc|_hsmi|__hstc|__hssc|__hsfp|hsctatracking|mkt_tok|ref_src|ref_url|cmpid|xtor|ocid|ns_campaign|ns_mchannel|ns_source|ns_linkname|ns_fee|wt\.mc_id|wt_mc_id|at_medium|at_campaign|at_custom\d|sr_share|mibextid|__tn__|__cft__\[\d+\]|rdid|share_id|vero_id|oly_enc_id|oly_anon_id|rb_clickid|s_cid|ito|spm_id_from|vd_source|share_source|share_medium)$").unwrap()
    })
}

struct SiteRule {
    domains: &'static [&'static str],
    params: &'static str,
}

const SITE_RULES: &[SiteRule] = &[
    SiteRule { domains: &["youtube.com", "youtu.be", "music.youtube.com"], params: r"(?i)^(?:si|pp|ab_channel)$" },
    SiteRule { domains: &["open.spotify.com", "spotify.link"], params: r"(?i)^(?:si|context|nd)$" },
    SiteRule {
        domains: &["twitter.com", "x.com", "mobile.twitter.com"],
        params: r"(?i)^(?:s|t|ref_src|ref_url|lang)$",
    },
    SiteRule { domains: &["instagram.com"], params: r"(?i)^(?:igshid|igsh|img_index|hl)$" },
    SiteRule {
        domains: &["facebook.com", "m.facebook.com", "fb.watch"],
        params: r"(?i)^(?:mibextid|rdid|share_url|sfnsn|refsrc|_rdr|fref|ref|hc_ref|__xts__\[\d+\])$",
    },
    SiteRule {
        domains: &["tiktok.com"],
        params: r"(?i)^(?:is_from_webapp|sender_device|sender_web_id|_r|_t|is_copy_url|web_id|lang)$",
    },
    SiteRule { domains: &["linkedin.com"], params: r"(?i)^(?:trk|trkinfo|lipi|originalsubdomain|trackingid|refid)$" },
    SiteRule {
        domains: &[
            "amazon.com",
            "amazon.com.br",
            "amazon.co.uk",
            "amazon.de",
            "amazon.es",
            "amazon.fr",
            "amazon.it",
            "amazon.ca",
            "amazon.co.jp",
        ],
        params: r"(?i)^(?:ref|ref_|pd_rd_[a-z]+|pf_rd_[a-z]+|psc|qid|sr|keywords|dib|dib_tag|crid|sprefix|content-id|linkcode|tag|camp|creative|creativeasin|linkid)$",
    },
];

const ARCHIVES: &[&str] = &[
    "web.archive.org",
    "archive.org",
    "wayback.archive.org",
    "arquivo.pt",
    "archive.today",
    "archive.ph",
    "archive.is",
    "archive.li",
    "archive.md",
    "archive.vn",
    "archive.fo",
    "webcitation.org",
    "ghostarchive.org",
    "perma.cc",
    "webarchive.org.uk",
    "webarchive.loc.gov",
    "wikiwix.com",
    "archive-it.org",
    "timetravel.mementoweb.org",
];

/// Host in lowercase, without `www.`.
pub fn host(url: &str) -> String {
    let rest = url.split_once("//").map_or(url, |(_, r)| r);
    let h = rest.split(['/', '?', '#', ':']).next().unwrap_or("").to_lowercase();
    let trimmed = h
        .strip_prefix("www")
        .map(|r| r.trim_start_matches(|c: char| c.is_ascii_digit()))
        .and_then(|r| r.strip_prefix('.'));
    trimmed.map(str::to_owned).unwrap_or(h)
}

pub fn host_is(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

pub fn is_archive(url: &str) -> bool {
    let h = host(url);
    ARCHIVES.iter().any(|d| host_is(&h, d)) && !url.to_lowercase().contains("archive.org/details/")
}

struct Parts {
    base: String,
    query: Option<Vec<String>>,
    fragment: Option<String>,
}

fn split(url: &str) -> Parts {
    let (no_frag, fragment) = match url.split_once('#') {
        Some((a, f)) => (a, Some(f.to_owned())),
        None => (url, None),
    };
    let (base, query) = match no_frag.split_once('?') {
        Some((b, q)) => (b.to_owned(), Some(q.split('&').map(str::to_owned).collect())),
        None => (no_frag.to_owned(), None),
    };
    Parts { base, query, fragment }
}

fn join(p: &Parts) -> String {
    let q: Vec<&String> = p.query.iter().flatten().filter(|x| !x.is_empty()).collect();
    let mut out = p.base.clone();
    if !q.is_empty() {
        out.push('?');
        out.push_str(&q.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("&"));
    }
    if let Some(f) = p.fragment.as_ref().filter(|f| !f.is_empty()) {
        out.push('#');
        out.push_str(f);
    }
    out
}

fn decode(s: &str) -> String {
    let b = s.replace('+', " ");
    let bytes = b.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = ((bytes[i + 1] as char).to_digit(16), (bytes[i + 2] as char).to_digit(16))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Remove tracking parameters; `None` if nothing changed.
pub fn clean_trackers(url: &str) -> Option<String> {
    let h = host(url);
    let site: Vec<Regex> = SITE_RULES
        .iter()
        .filter(|r| r.domains.iter().any(|d| host_is(&h, d)))
        .map(|r| Regex::new(r.params).unwrap())
        .collect();
    let mut p = split(url);
    let mut changed = false;
    if let Some(q) = p.query.take() {
        let kept: Vec<String> = q
            .into_iter()
            .filter(|par| {
                let key = decode(par.split('=').next().unwrap_or(""));
                let out = trackers().is_match(&key).unwrap_or(false)
                    || site.iter().any(|r| r.is_match(&key).unwrap_or(false));
                changed |= out;
                !out
            })
            .collect();
        p.query = Some(kept);
    }
    if let Some(f) = p.fragment.clone() {
        static TEXT: OnceLock<Regex> = OnceLock::new();
        static TRACK: OnceLock<Regex> = OnceLock::new();
        let f2 = TEXT.get_or_init(|| Regex::new(":~:text=.*$").unwrap()).replace(&f, "").into_owned();
        let f2 = TRACK
            .get_or_init(|| Regex::new("(?i)^(?:xtor|utm_[a-z]+|Echobox)=.*$").unwrap())
            .replace(&f2, "")
            .into_owned();
        if f2 != f {
            changed = true;
            p.fragment = (!f2.is_empty()).then_some(f2);
        }
    }
    changed.then(|| join(&p))
}

/// Reduce a Google Books URL to id, page and in-book search.
pub fn google_books(url: &str) -> Option<String> {
    let h = host(url);
    let p = split(url);
    if h.starts_with("books.google.") {
        let base_ok = p.base.ends_with("/books") || p.base.ends_with("/books/") || p.base.ends_with('/');
        if !base_ok {
            return None;
        }
        let mut id = None;
        let mut pg = None;
        for par in p.query.iter().flatten() {
            match par.split_once('=') {
                Some(("id", v)) => id = Some(v.to_owned()),
                Some(("pg", v)) => pg = Some(v.to_owned()),
                _ => {}
            }
        }
        let id = id?;
        let q =
            p.fragment.as_deref().and_then(|f| f.split('&').find_map(|kv| kv.strip_prefix("q=").map(str::to_owned)));
        let mut out = format!("https://{h}/books?id={id}");
        if let Some(pg) = pg {
            out.push_str(&format!("&pg={pg}"));
        }
        if let Some(q) = q {
            out.push_str(&format!("#v=onepage&q={q}&f=false"));
        }
        return (out != url).then_some(out);
    }
    if h.starts_with("google.") {
        static ED: OnceLock<Regex> = OnceLock::new();
        let re = ED.get_or_init(|| Regex::new(r"/books/edition/[^/?#]*/([A-Za-z0-9_-]{8,})").unwrap());
        let caps = re.captures(url).ok()??;
        let id = &caps[1];
        let pg = p.query.iter().flatten().find_map(|kv| kv.strip_prefix("pg=").map(str::to_owned));
        let mut out = format!("https://books.google.com/books?id={id}");
        if let Some(pg) = pg {
            out.push_str(&format!("&pg={pg}"));
        }
        return Some(out);
    }
    None
}

/// Apply `f` to every http(s) URL in the text, except archive URLs.
pub fn map_urls(text: &str, f: &dyn Fn(&str) -> Option<String>) -> (String, usize) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"(?i)\bhttps?://[^\s<>\[\]{}|"\x7f\x{E000}-\x{E0FF}]+"#).unwrap());
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut count = 0;
    for m in re.find_iter(text).flatten() {
        let mut u = m.as_str();
        // Trailing punctuation, italics and unbalanced ")" aren't part of the URL.
        loop {
            let before = u;
            u = u.trim_end_matches('\'');
            u = u.trim_end_matches(['.', ',', ';', ':', '!', '?', '’']);
            if u.ends_with(')') && u.matches('(').count() < u.matches(')').count() {
                u = &u[..u.len() - 1];
            }
            if u == before {
                break;
            }
        }
        if is_archive(u) {
            continue;
        }
        if let Some(new) = f(u).filter(|n| n != u) {
            out.push_str(&text[last..m.start()]);
            out.push_str(&new);
            last = m.start() + u.len();
            count += 1;
        }
    }
    out.push_str(&text[last..]);
    (out, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_trackers() {
        assert_eq!(
            clean_trackers("https://x.com/a?id=5&utm_source=tw&fbclid=AbC").as_deref(),
            Some("https://x.com/a?id=5")
        );
        assert_eq!(
            clean_trackers("https://g1.globo.com/a.html#:~:text=foo").as_deref(),
            Some("https://g1.globo.com/a.html")
        );
        assert_eq!(
            clean_trackers("https://www.youtube.com/watch?v=abc&si=XYZ").as_deref(),
            Some("https://www.youtube.com/watch?v=abc")
        );
        assert_eq!(clean_trackers("https://example.com/?si=1"), None); // si only tracks on YouTube/Spotify
        assert_eq!(clean_trackers("https://example.com/a?id=1"), None);
    }

    #[test]
    fn google_books_links() {
        assert_eq!(
            google_books(
                "https://books.google.com.br/books?id=AbC&pg=PA10&dq=x&hl=pt-BR&sa=X&ved=1#v=onepage&q=termo&f=false"
            )
            .as_deref(),
            Some("https://books.google.com.br/books?id=AbC&pg=PA10#v=onepage&q=termo&f=false")
        );
        assert_eq!(
            google_books("https://www.google.com/books/edition/Titulo/AbCdEfGh12?gbpv=1&pg=PA12").as_deref(),
            Some("https://books.google.com/books?id=AbCdEfGh12&pg=PA12")
        );
        assert_eq!(google_books("https://books.google.com/books?id=AbC"), None);
    }

    #[test]
    fn maps_urls_but_not_archives() {
        let t = "ver https://x.com/a?utm_source=x. e https://web.archive.org/web/2020/https://x.com/a?utm_source=x";
        let (out, n) = map_urls(t, &clean_trackers);
        assert_eq!(n, 1);
        assert_eq!(out, "ver https://x.com/a. e https://web.archive.org/web/2020/https://x.com/a?utm_source=x");
    }
}
