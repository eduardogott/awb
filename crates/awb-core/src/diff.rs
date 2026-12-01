//! Line diffs with word-level emphasis, shaped for rendering in a UI.

use serde::Serialize;
use similar::{Algorithm, ChangeTag, TextDiff};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    Equal,
    Insert,
    Delete,
}

/// A run of text inside a line; `emphasized` marks the words that changed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Segment {
    pub text: String,
    pub emphasized: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: LineKind,
    /// 1-based line numbers.
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub segments: Vec<Segment>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    pub old_start: usize,
    pub new_start: usize,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffStats {
    pub lines_added: usize,
    pub lines_removed: usize,
    /// Size change in bytes, as MediaWiki reports it.
    pub bytes_delta: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Diff {
    pub hunks: Vec<Hunk>,
    pub stats: DiffStats,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.hunks.is_empty()
    }
}

/// Diff two texts, keeping `context` unchanged lines around each change.
pub fn diff(old: &str, new: &str, context: usize) -> Diff {
    let mut stats = DiffStats { bytes_delta: new.len() as i64 - old.len() as i64, ..DiffStats::default() };
    if old == new {
        return Diff { hunks: Vec::new(), stats };
    }
    let td = TextDiff::configure().algorithm(Algorithm::Patience).timeout(Duration::from_secs(2)).diff_lines(old, new);

    let mut hunks = Vec::new();
    for group in td.grouped_ops(context) {
        let (Some(first), Some(_)) = (group.first(), group.last()) else { continue };
        let mut hunk =
            Hunk { old_start: first.old_range().start + 1, new_start: first.new_range().start + 1, lines: Vec::new() };
        for op in &group {
            for change in td.iter_inline_changes(op) {
                let kind = match change.tag() {
                    ChangeTag::Equal => LineKind::Equal,
                    ChangeTag::Insert => {
                        stats.lines_added += 1;
                        LineKind::Insert
                    }
                    ChangeTag::Delete => {
                        stats.lines_removed += 1;
                        LineKind::Delete
                    }
                };
                let mut segments: Vec<Segment> = Vec::new();
                for (emphasized, text) in change.iter_strings_lossy() {
                    // Merge adjacent runs with the same emphasis.
                    match segments.last_mut() {
                        Some(last) if last.emphasized == emphasized => last.text.push_str(&text),
                        _ => segments.push(Segment { text: text.into_owned(), emphasized }),
                    }
                }
                if let Some(last) = segments.last_mut() {
                    if last.text.ends_with('\n') {
                        last.text.pop();
                        if last.text.ends_with('\r') {
                            last.text.pop();
                        }
                    }
                    if last.text.is_empty() && segments.len() > 1 {
                        segments.pop();
                    }
                }
                hunk.lines.push(DiffLine {
                    kind,
                    old_line: change.old_index().map(|i| i + 1),
                    new_line: change.new_index().map(|i| i + 1),
                    segments,
                });
            }
        }
        hunks.push(hunk);
    }
    Diff { hunks, stats }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_texts_have_no_hunks() {
        assert!(diff("a\nb\n", "a\nb\n", 3).is_empty());
    }

    #[test]
    fn word_level_emphasis_and_stats() {
        let d = diff("one\nteh cat sat\nthree\n", "one\nthe cat sat\nthree\n", 1);
        assert_eq!(d.hunks.len(), 1);
        assert_eq!(d.stats.lines_added, 1);
        assert_eq!(d.stats.lines_removed, 1);
        assert_eq!(d.stats.bytes_delta, 0);
        let inserted = d.hunks[0].lines.iter().find(|l| l.kind == LineKind::Insert).unwrap();
        assert_eq!(inserted.new_line, Some(2));
        let emph: Vec<_> = inserted.segments.iter().filter(|s| s.emphasized).map(|s| s.text.as_str()).collect();
        assert_eq!(emph, vec!["the"]);
        let joined: String = inserted.segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(joined, "the cat sat");
    }

    #[test]
    fn context_limits_hunks() {
        let old: String = (0..20).map(|i| format!("l{i}\n")).collect();
        let new = old.replace("l2\n", "x\n").replace("l17\n", "y\n");
        let d = diff(&old, &new, 2);
        assert_eq!(d.hunks.len(), 2);
        assert_eq!(d.hunks[1].old_start, 16);
    }
}
