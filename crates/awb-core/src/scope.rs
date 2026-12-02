//! Locating structure in wikitext: templates and sections.
//!
//! Used by rule scopes ("only inside templates", "only in section X") and by
//! general fixes. These are deliberately small, forgiving scanners rather
//! than a full parser: unbalanced markup is left alone.

use std::ops::Range;

/// Byte ranges of the outermost `{{…}}` templates (nested ones are inside
/// their parent's range). Parser functions and template parameters
/// (`{{{1}}}`) count as templates too. Unclosed braces are ignored.
pub fn template_spans(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'{' && bytes[i + 1] == b'{' {
            stack.push(i);
            i += 2;
        } else if bytes[i] == b'}' && bytes[i + 1] == b'}' && !stack.is_empty() {
            let start = stack.pop().unwrap();
            if stack.is_empty() {
                spans.push(start..i + 2);
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    spans
}

/// A section of the page: the lead (before the first heading) or a heading
/// and everything up to the next heading of the same or a higher level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Heading text without the `=` signs; empty for the lead.
    pub heading: String,
    /// 0 for the lead, otherwise the number of `=` signs.
    pub level: usize,
    /// From the start of the heading line to the end of the section.
    pub range: Range<usize>,
}

/// Parse a line as a heading: `(level, title)`.
pub fn heading_of(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_end();
    let lead = t.bytes().take_while(|&b| b == b'=').count();
    let trail = t.bytes().rev().take_while(|&b| b == b'=').count();
    if lead == 0 || trail == 0 || t.len() < lead + trail || lead > 6 {
        return None;
    }
    let level = lead.min(trail);
    let inner = t[level..t.len() - level].trim();
    (!inner.is_empty()).then_some((level, inner))
}

/// All sections, in order, starting with the lead.
pub fn sections(text: &str) -> Vec<Section> {
    let mut headings: Vec<(usize, usize, String)> = Vec::new(); // (start, level, title)
    let mut pos = 0;
    for line in text.split_inclusive('\n') {
        if let Some((level, title)) = heading_of(line.trim_end_matches(['\n', '\r'])) {
            headings.push((pos, level, title.to_owned()));
        }
        pos += line.len();
    }
    let lead_end = headings.first().map_or(text.len(), |h| h.0);
    let mut out = vec![Section { heading: String::new(), level: 0, range: 0..lead_end }];
    for (i, (start, level, title)) in headings.iter().enumerate() {
        let end = headings[i + 1..].iter().find(|h| h.1 <= *level).map_or(text.len(), |h| h.0);
        out.push(Section { heading: title.clone(), level: *level, range: *start..end });
    }
    out
}

/// Merge overlapping/adjacent ranges (input in any order).
pub fn merge_ranges(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|r| r.start);
    let mut out: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for r in ranges {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_outermost_templates() {
        let t = "a {{Info|x={{b}}|y}} c {{d}} {{unclosed";
        let spans: Vec<&str> = template_spans(t).into_iter().map(|r| &t[r]).collect();
        assert_eq!(spans, vec!["{{Info|x={{b}}|y}}", "{{d}}"]);
        assert_eq!(template_spans("{{{1|x}}}").len(), 1);
    }

    #[test]
    fn headings() {
        assert_eq!(heading_of("== História =="), Some((2, "História")));
        assert_eq!(heading_of("===A==="), Some((3, "A")));
        assert_eq!(heading_of("=== x ===="), Some((3, "x =")));
        assert_eq!(heading_of("== =="), None);
        assert_eq!(heading_of("text"), None);
        assert_eq!(heading_of("a == b =="), None);
    }

    #[test]
    fn splits_sections_with_subsections() {
        let t = "lead\n== A ==\na\n=== A1 ===\na1\n== B ==\nb\n";
        let s = sections(t);
        let view: Vec<(&str, usize, &str)> =
            s.iter().map(|s| (s.heading.as_str(), s.level, &t[s.range.clone()])).collect();
        assert_eq!(
            view,
            vec![
                ("", 0, "lead\n"),
                ("A", 2, "== A ==\na\n=== A1 ===\na1\n"),
                ("A1", 3, "=== A1 ===\na1\n"),
                ("B", 2, "== B ==\nb\n"),
            ]
        );
    }

    #[test]
    fn merging() {
        assert_eq!(merge_ranges(vec![5..8, 0..2, 1..3, 8..9]), vec![0..3, 5..9]);
    }
}
