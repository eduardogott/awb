//! Shield regions of wikitext (comments, `<nowiki>`, `<pre>`, code, math…)
//! from find-and-replace rules.
//!
//! Each protected region is swapped for an opaque token built from Unicode
//! private-use characters before rules run, and swapped back afterwards. If a
//! rule deletes or mangles a token, [`Masked::restore`] refuses to produce
//! output instead of silently losing content.

use fancy_regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const DIGIT_BASE: u32 = 0xE010;

/// A pair of private-use delimiters. Different layers of masking (protected
/// regions, then rule scopes) use different pairs so they can nest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sentinel {
    open: char,
    close: char,
}

impl Sentinel {
    /// Comments, nowiki, code and math.
    pub const PROTECT: Sentinel = Sentinel { open: '\u{E000}', close: '\u{E001}' };
    /// Regions hidden by a rule's scope (e.g. templates).
    pub const SCOPE: Sentinel = Sentinel { open: '\u{E002}', close: '\u{E003}' };
    /// Regions hidden by general fixes.
    pub const FIX: Sentinel = Sentinel { open: '\u{E004}', close: '\u{E005}' };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProtectOptions {
    /// `<!-- ... -->`
    pub comments: bool,
    /// `<nowiki>`, `<pre>`
    pub nowiki: bool,
    /// `<syntaxhighlight>`, `<source>`, `<code>`
    pub code: bool,
    /// `<math>`, `<chem>`, `<ce>`
    pub math: bool,
}

impl Default for ProtectOptions {
    fn default() -> Self {
        ProtectOptions { comments: true, nowiki: true, code: true, math: true }
    }
}

impl ProtectOptions {
    pub const NONE: ProtectOptions = ProtectOptions { comments: false, nowiki: false, code: false, math: false };

    fn is_empty(&self) -> bool {
        *self == Self::NONE
    }
}

fn tag_regex(tags: &[&str]) -> String {
    // <tag ...>...</tag>, or a self-closing <tag ... />. Lazy so adjacent
    // blocks stay separate; unterminated tags are left alone.
    let names = tags.join("|");
    format!(r"<({names})(?:\s[^>]*)?(?:/>|(?<!/)>[\s\S]*?</\1\s*>)")
}

fn regex_for(opts: ProtectOptions) -> Regex {
    let mut alts: Vec<String> = Vec::new();
    if opts.comments {
        alts.push(r"<!--[\s\S]*?(?:-->|$)".into());
    }
    let mut tags = Vec::new();
    if opts.nowiki {
        tags.extend(["nowiki", "pre"]);
    }
    if opts.code {
        tags.extend(["syntaxhighlight", "source", "code"]);
    }
    if opts.math {
        tags.extend(["math", "chem", "ce"]);
    }
    if !tags.is_empty() {
        alts.push(tag_regex(&tags));
    }
    // Backreferences inside an alternation need numbered groups to line up;
    // the comment branch has no groups, so `\1` refers to the tag name.
    Regex::new(&format!("(?i){}", alts.join("|"))).expect("protect regex is valid")
}

fn cached_regex(opts: ProtectOptions) -> &'static Regex {
    static CACHE: OnceLock<Vec<Regex>> = OnceLock::new();
    let all = CACHE.get_or_init(|| {
        (0u8..16)
            .map(|bits| {
                regex_for(ProtectOptions {
                    comments: bits & 1 != 0,
                    nowiki: bits & 2 != 0,
                    code: bits & 4 != 0,
                    math: bits & 8 != 0,
                })
            })
            .collect()
    });
    let idx =
        opts.comments as usize | (opts.nowiki as usize) << 1 | (opts.code as usize) << 2 | (opts.math as usize) << 3;
    &all[idx]
}

fn token(index: usize, sentinel: Sentinel) -> String {
    let mut s = String::new();
    s.push(sentinel.open);
    for nibble in format!("{index:x}").chars() {
        let v = nibble.to_digit(16).unwrap();
        s.push(char::from_u32(DIGIT_BASE + v).unwrap());
    }
    s.push(sentinel.close);
    s
}

/// Text with its protected regions replaced by tokens.
#[derive(Debug, Clone)]
pub struct Masked {
    pub text: String,
    regions: Vec<String>,
    sentinel: Sentinel,
}

impl Masked {
    /// Mask `text`. Returns the text untouched (with no regions) if protection
    /// is off or the text already contains our sentinel characters.
    pub fn new(text: &str, opts: ProtectOptions) -> Self {
        if opts.is_empty() {
            return Masked::unchanged(text, Sentinel::PROTECT);
        }
        let ranges: Vec<std::ops::Range<usize>> =
            cached_regex(opts).find_iter(text).map_while(Result::ok).map(|m| m.range()).collect();
        Masked::from_ranges(text, &ranges, Sentinel::PROTECT)
    }

    fn unchanged(text: &str, sentinel: Sentinel) -> Self {
        Masked { text: text.to_owned(), regions: Vec::new(), sentinel }
    }

    /// Mask the given byte ranges (sorted, non-overlapping) with `sentinel`.
    /// Returns the text unchanged if it already contains that sentinel.
    pub fn from_ranges(text: &str, ranges: &[std::ops::Range<usize>], sentinel: Sentinel) -> Self {
        if ranges.is_empty() || text.contains(sentinel.open) || text.contains(sentinel.close) {
            return Masked::unchanged(text, sentinel);
        }
        let mut regions = Vec::with_capacity(ranges.len());
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for r in ranges {
            if r.start < last || r.end > text.len() {
                continue;
            }
            out.push_str(&text[last..r.start]);
            out.push_str(&token(regions.len(), sentinel));
            regions.push(text[r.clone()].to_owned());
            last = r.end;
        }
        out.push_str(&text[last..]);
        Masked { text: out, regions, sentinel }
    }

    pub fn region_count(&self) -> usize {
        self.regions.len()
    }

    /// Put the protected regions back into `edited`. Fails if any token was
    /// removed, duplicated or altered by the rules.
    pub fn restore(&self, edited: &str) -> Result<String, String> {
        if self.regions.is_empty() {
            return Ok(edited.to_owned());
        }
        let mut out = String::with_capacity(edited.len() + 64);
        let mut seen = vec![false; self.regions.len()];
        let mut rest = edited;
        let (open, close) = (self.sentinel.open, self.sentinel.close);
        while let Some(start) = rest.find(open) {
            out.push_str(&rest[..start]);
            let after = &rest[start + open.len_utf8()..];
            let end = after.find(close).ok_or("a protected region was damaged by a rule")?;
            let mut index = 0usize;
            for c in after[..end].chars() {
                let v = (c as u32).checked_sub(DIGIT_BASE).filter(|v| *v < 16);
                let v = v.ok_or("a protected region was damaged by a rule")?;
                index = index * 16 + v as usize;
            }
            let region = self.regions.get(index).ok_or("a protected region was damaged by a rule")?;
            if std::mem::replace(&mut seen[index], true) {
                return Err("a rule duplicated a protected region".into());
            }
            out.push_str(region);
            rest = &after[end + close.len_utf8()..];
        }
        out.push_str(rest);
        if rest.contains(close) {
            return Err("a protected region was damaged by a rule".into());
        }
        if let Some(missing) = seen.iter().position(|s| !s) {
            let preview: String = self.regions[missing].chars().take(40).collect();
            return Err(format!("a rule removed a protected region: {preview}…"));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_and_restores() {
        let text = "teh <!-- teh --> teh <nowiki>teh</nowiki> <math>teh</math> <pre class=x>teh</pre> teh";
        let m = Masked::new(text, ProtectOptions::default());
        assert_eq!(m.region_count(), 4);
        assert_eq!(m.text.matches("teh").count(), 3);
        let edited = m.text.replace("teh", "the");
        assert_eq!(
            m.restore(&edited).unwrap(),
            "the <!-- teh --> the <nowiki>teh</nowiki> <math>teh</math> <pre class=x>teh</pre> the"
        );
    }

    #[test]
    fn respects_options() {
        let text = "<!-- a --> <nowiki>a</nowiki>";
        let m = Masked::new(text, ProtectOptions { comments: false, ..ProtectOptions::default() });
        assert_eq!(m.region_count(), 1);
        assert!(m.text.starts_with("<!-- a -->"));
        assert_eq!(Masked::new(text, ProtectOptions::NONE).region_count(), 0);
    }

    #[test]
    fn self_closing_and_mismatched_tags() {
        let m = Masked::new("<nowiki/> x <pre>a</nowiki>", ProtectOptions::default());
        assert_eq!(m.region_count(), 1); // the unterminated <pre> is left alone
        // A spaced self-closing tag must not swallow text up to a later close tag.
        let m = Masked::new("<nowiki /> teh <nowiki>x</nowiki>", ProtectOptions::default());
        assert_eq!(m.region_count(), 2);
        assert!(m.text.contains(" teh "));
    }

    #[test]
    fn detects_deleted_region() {
        let m = Masked::new("a <!-- keep --> b", ProtectOptions::default());
        let edited = fancy_regex::Regex::new("a.*b").unwrap().replace_all(&m.text, "x");
        assert!(m.restore(&edited).is_err());
    }

    #[test]
    fn many_regions_roundtrip() {
        let text: String = (0..40).map(|i| format!("w{i} <!--c{i}--> ")).collect();
        let m = Masked::new(&text, ProtectOptions::default());
        assert_eq!(m.region_count(), 40);
        assert_eq!(m.restore(&m.text).unwrap(), text);
    }
}
