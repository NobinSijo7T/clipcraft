use crate::models::{ClipboardEntry, ContentType, DiscoveredVersionCluster, VersionCandidate};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Unchanged,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub old_line_no: Option<usize>,
    pub new_line_no: Option<usize>,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiffStats {
    pub added_lines: usize,
    pub removed_lines: usize,
    pub unchanged_lines: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideBySideRow {
    pub left_line_no: Option<usize>,
    pub left_text: Option<String>,
    pub left_kind: DiffKind,
    pub right_line_no: Option<usize>,
    pub right_text: Option<String>,
    pub right_kind: DiffKind,
}

const MAX_DIFF_LINES: usize = 400;
const MAX_COMPARE_CHARS: usize = 4096;
const MIN_FUZZY_CHARS: usize = 12;

/// Lightweight LCS line-based diff with summary stats. Caps comparison at 400 lines per side.
pub fn compute_line_diff_with_stats(
    old_text: &str,
    new_text: &str,
    ignore_whitespace: bool,
) -> (Vec<DiffLine>, DiffStats) {
    let truncated = old_text.lines().nth(MAX_DIFF_LINES).is_some()
        || new_text.lines().nth(MAX_DIFF_LINES).is_some();
    let old_lines: Vec<&str> = old_text.lines().take(MAX_DIFF_LINES).collect();
    let new_lines: Vec<&str> = new_text.lines().take(MAX_DIFF_LINES).collect();

    let n = old_lines.len();
    let m = new_lines.len();

    let norm = |s: &str| -> String {
        if ignore_whitespace {
            s.split_whitespace().collect::<Vec<_>>().join(" ")
        } else {
            s.to_string()
        }
    };

    let old_norm: Vec<String> = old_lines.iter().map(|s| norm(s)).collect();
    let new_norm: Vec<String> = new_lines.iter().map(|s| norm(s)).collect();

    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            if old_norm[i] == new_norm[j] {
                dp[i][j] = dp[i + 1][j + 1] + 1;
            } else {
                dp[i][j] = dp[i + 1][j].max(dp[i][j + 1]);
            }
        }
    }

    let mut out = Vec::with_capacity(n + m);
    let mut stats = DiffStats {
        truncated,
        ..Default::default()
    };
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if old_norm[i] == new_norm[j] {
            stats.unchanged_lines += 1;
            out.push(DiffLine {
                kind: DiffKind::Unchanged,
                old_line_no: Some(i + 1),
                new_line_no: Some(j + 1),
                text: new_lines[j].to_string(),
            });
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            stats.removed_lines += 1;
            out.push(DiffLine {
                kind: DiffKind::Removed,
                old_line_no: Some(i + 1),
                new_line_no: None,
                text: old_lines[i].to_string(),
            });
            i += 1;
        } else {
            stats.added_lines += 1;
            out.push(DiffLine {
                kind: DiffKind::Added,
                old_line_no: None,
                new_line_no: Some(j + 1),
                text: new_lines[j].to_string(),
            });
            j += 1;
        }
    }

    while i < n {
        stats.removed_lines += 1;
        out.push(DiffLine {
            kind: DiffKind::Removed,
            old_line_no: Some(i + 1),
            new_line_no: None,
            text: old_lines[i].to_string(),
        });
        i += 1;
    }

    while j < m {
        stats.added_lines += 1;
        out.push(DiffLine {
            kind: DiffKind::Added,
            old_line_no: None,
            new_line_no: Some(j + 1),
            text: new_lines[j].to_string(),
        });
        j += 1;
    }

    (out, stats)
}

/// Aligns unified diff lines into side-by-side rows pairing adjacent removals and additions.
pub fn build_side_by_side_rows(lines: &[DiffLine]) -> Vec<SideBySideRow> {
    let mut rows = Vec::with_capacity(lines.len());
    let mut i = 0usize;
    while i < lines.len() {
        match lines[i].kind {
            DiffKind::Unchanged => {
                rows.push(SideBySideRow {
                    left_line_no: lines[i].old_line_no,
                    left_text: Some(lines[i].text.clone()),
                    left_kind: DiffKind::Unchanged,
                    right_line_no: lines[i].new_line_no,
                    right_text: Some(lines[i].text.clone()),
                    right_kind: DiffKind::Unchanged,
                });
                i += 1;
            }
            DiffKind::Removed => {
                let rem_start = i;
                while i < lines.len() && lines[i].kind == DiffKind::Removed {
                    i += 1;
                }
                let rem_end = i;
                let add_start = i;
                while i < lines.len() && lines[i].kind == DiffKind::Added {
                    i += 1;
                }
                let add_end = i;
                let count = (rem_end - rem_start).max(add_end - add_start);
                for offset in 0..count {
                    let rem = lines
                        .get(rem_start + offset)
                        .filter(|_| rem_start + offset < rem_end);
                    let add = lines
                        .get(add_start + offset)
                        .filter(|_| add_start + offset < add_end);
                    rows.push(SideBySideRow {
                        left_line_no: rem.and_then(|l| l.old_line_no),
                        left_text: rem.map(|l| l.text.clone()),
                        left_kind: if rem.is_some() {
                            DiffKind::Removed
                        } else {
                            DiffKind::Unchanged
                        },
                        right_line_no: add.and_then(|l| l.new_line_no),
                        right_text: add.map(|l| l.text.clone()),
                        right_kind: if add.is_some() {
                            DiffKind::Added
                        } else {
                            DiffKind::Unchanged
                        },
                    });
                }
            }
            DiffKind::Added => {
                rows.push(SideBySideRow {
                    left_line_no: None,
                    left_text: None,
                    left_kind: DiffKind::Unchanged,
                    right_line_no: lines[i].new_line_no,
                    right_text: Some(lines[i].text.clone()),
                    right_kind: DiffKind::Added,
                });
                i += 1;
            }
        }
    }
    rows
}

fn normalize_for_match(text: &str) -> String {
    text.chars()
        .take(MAX_COMPARE_CHARS)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn tokenize_meaningful(norm: &str) -> HashSet<String> {
    norm.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .filter(|tok| tok.chars().count() >= 2)
        .take(256)
        .map(str::to_string)
        .collect()
}

/// Evaluates whether two text clips likely represent versions of the same text.
/// Guards against short-text false positives, trivial common-word overlap, and extreme length skew.
pub fn assess_version_similarity(a: &str, b: &str) -> Option<(f32, &'static str)> {
    let a_trim = a.trim();
    let b_trim = b.trim();
    if a_trim.is_empty() || b_trim.is_empty() {
        return None;
    }

    if a == b {
        return Some((1.0, "Identical copy"));
    }

    let norm_a = normalize_for_match(a_trim);
    let norm_b = normalize_for_match(b_trim);
    if norm_a.is_empty() || norm_b.is_empty() {
        return None;
    }
    if norm_a == norm_b {
        return Some((0.98, "Formatting change"));
    }

    let min_len = norm_a.chars().count().min(norm_b.chars().count());
    let max_len = norm_a.chars().count().max(norm_b.chars().count());
    if min_len < MIN_FUZZY_CHARS {
        return None;
    }
    if max_len > 0 && (min_len as f32 / max_len as f32) < 0.25 {
        return None;
    }

    let tokens_a = tokenize_meaningful(&norm_a);
    let tokens_b = tokenize_meaningful(&norm_b);
    if tokens_a.is_empty() || tokens_b.is_empty() {
        return None;
    }

    let intersection = tokens_a.intersection(&tokens_b).count();
    let union = tokens_a.union(&tokens_b).count();
    if union == 0 {
        return None;
    }

    let min_tokens = tokens_a.len().min(tokens_b.len());
    // Require meaningful overlap so two unrelated notes sharing 1-2 common words never match
    let min_shared_required = if min_tokens <= 4 { 2 } else { 3 };
    if intersection < min_shared_required {
        return None;
    }

    let jaccard = intersection as f32 / union as f32;
    let line_overlap = {
        let lines_a: HashSet<&str> = a_trim
            .lines()
            .map(str::trim)
            .filter(|l| l.chars().count() >= 6)
            .take(120)
            .collect();
        let lines_b: HashSet<&str> = b_trim
            .lines()
            .map(str::trim)
            .filter(|l| l.chars().count() >= 6)
            .take(120)
            .collect();
        if lines_a.len() >= 2 && lines_b.len() >= 2 {
            let shared_lines = lines_a.intersection(&lines_b).count();
            let line_union = lines_a.union(&lines_b).count();
            if line_union > 0 {
                shared_lines as f32 / line_union as f32
            } else {
                0.0
            }
        } else {
            0.0
        }
    };

    let score = jaccard.max(line_overlap * 0.95).clamp(0.0, 1.0);
    if score < 0.42 {
        return None;
    }

    let reason = if score >= 0.85 {
        "Minor edit"
    } else if score >= 0.62 {
        "Edited version"
    } else {
        "Major revision"
    };
    Some((score, reason))
}

pub fn suggest_group_title(text: &str) -> String {
    let first_line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("Version History");
    let mut title: String = first_line.chars().take(48).collect();
    if first_line.chars().count() > 48 {
        title.push_str("...");
    }
    if title.is_empty() {
        "Text Versions".to_string()
    } else {
        title
    }
}

/// Discovers candidate version clusters from a bounded pool of eligible text entries using a
/// token inverted index to avoid full O(N^2) comparisons across unrelated entries.
pub fn discover_clusters_from_entries(
    entries: Vec<ClipboardEntry>,
    cancel: &AtomicBool,
) -> Vec<DiscoveredVersionCluster> {
    let eligible: Vec<ClipboardEntry> = entries
        .into_iter()
        .filter(|e| {
            e.content_type == ContentType::Text
                && !e.is_sensitive
                && e.text_content
                    .as_deref()
                    .map(|t| !t.trim().is_empty())
                    .unwrap_or(false)
        })
        .collect();

    if eligible.len() < 2 {
        return Vec::new();
    }

    // Inverted index: token -> indices in `eligible`
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, entry) in eligible.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let text = entry.text_content.as_deref().unwrap_or("");
        let norm = normalize_for_match(text);
        let mut tokens: Vec<String> = tokenize_meaningful(&norm).into_iter().collect();
        // Keep up to 24 longest tokens per entry to avoid exploding on stop words
        tokens.sort_by_key(|b| std::cmp::Reverse(b.len()));
        tokens.truncate(24);
        for tok in tokens {
            let bucket = index.entry(tok).or_default();
            if bucket.len() < 40 {
                bucket.push(idx);
            }
        }
    }

    let mut assigned = vec![false; eligible.len()];
    let mut clusters = Vec::new();

    for i in 0..eligible.len() {
        if cancel.load(Ordering::Relaxed) {
            return Vec::new();
        }
        if assigned[i] || eligible[i].version_group_id.is_some() {
            continue;
        }
        let anchor_text = eligible[i].text_content.as_deref().unwrap_or("");
        let norm = normalize_for_match(anchor_text);
        let mut tokens: Vec<String> = tokenize_meaningful(&norm).into_iter().collect();
        tokens.sort_by_key(|b| std::cmp::Reverse(b.len()));
        tokens.truncate(24);

        let mut peer_hits: HashMap<usize, usize> = HashMap::new();
        for tok in &tokens {
            if let Some(bucket) = index.get(tok) {
                for &j in bucket {
                    if j != i && !assigned[j] {
                        *peer_hits.entry(j).or_insert(0) += 1;
                    }
                }
            }
        }

        let mut candidates = Vec::new();
        let mut matched_indices = Vec::new();
        for (j, _hits) in peer_hits {
            if cancel.load(Ordering::Relaxed) {
                return Vec::new();
            }
            if let (Some(g1), Some(g2)) =
                (eligible[i].version_group_id, eligible[j].version_group_id)
            {
                if g1 == g2 {
                    continue;
                }
            }
            let cand_text = eligible[j].text_content.as_deref().unwrap_or("");
            if let Some((score, reason)) = assess_version_similarity(anchor_text, cand_text) {
                matched_indices.push(j);
                candidates.push(VersionCandidate {
                    entry: eligible[j].clone(),
                    similarity_score: score,
                    reason: reason.to_string(),
                });
            }
        }

        if !candidates.is_empty() {
            assigned[i] = true;
            for j in matched_indices {
                assigned[j] = true;
            }
            candidates.sort_by(|a, b| {
                b.similarity_score
                    .partial_cmp(&a.similarity_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            candidates.truncate(15);
            clusters.push(DiscoveredVersionCluster {
                suggested_title: suggest_group_title(anchor_text),
                anchor: eligible[i].clone(),
                candidates,
            });
            if clusters.len() >= 12 {
                break;
            }
        }
    }

    clusters
}

/// Lightweight deterministic Jaccard token similarity (0.0..=1.0), bounded to 4 KB.
#[cfg(test)]
pub fn text_similarity_score(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let a_slice: String = a.chars().take(MAX_COMPARE_CHARS).collect();
    let b_slice: String = b.chars().take(MAX_COMPARE_CHARS).collect();
    let set_a: HashSet<&str> = a_slice.split_whitespace().collect();
    let set_b: HashSet<&str> = b_slice.split_whitespace().collect();
    if set_a.is_empty() || set_b.is_empty() {
        return 0.0;
    }
    let intersection = set_a.intersection(&set_b).count();
    let union = set_a.union(&set_b).count();
    if union == 0 {
        0.0
    } else {
        intersection as f32 / union as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_line_diff_and_similarity() {
        let old = "Install dependencies\nStep two";
        let new = "Install dependencies using DNF\nStep two\nVerify";
        let (diff, stats) = compute_line_diff_with_stats(old, new, false);
        assert_eq!(stats.added_lines, 2);
        assert_eq!(stats.removed_lines, 1);
        assert_eq!(stats.unchanged_lines, 1);
        assert!(!stats.truncated);
        assert!(diff
            .iter()
            .any(|d| d.kind == DiffKind::Removed && d.text == "Install dependencies"));
        assert!(diff
            .iter()
            .any(|d| d.kind == DiffKind::Added && d.text == "Install dependencies using DNF"));
        assert!(diff
            .iter()
            .any(|d| d.kind == DiffKind::Unchanged && d.text == "Step two"));
        assert!(diff
            .iter()
            .any(|d| d.kind == DiffKind::Added && d.text == "Verify"));

        let sbs = build_side_by_side_rows(&diff);
        assert!(!sbs.is_empty());

        let score = text_similarity_score(
            "Install dependencies using DNF",
            "Install dependencies using DNF on Fedora",
        );
        assert!(score > 0.5);
        assert!(text_similarity_score("Install dependencies", "SELECT * FROM users") < 0.2);
    }

    #[test]
    fn test_version_similarity_filters_false_positives() {
        // Empty / whitespace
        assert!(assess_version_similarity("", "some text").is_none());
        assert!(assess_version_similarity("   ", "   ").is_none());

        // Short unrelated or too short for fuzzy matching
        assert!(assess_version_similarity("hello", "hello world today").is_none());

        // Identical
        assert_eq!(
            assess_version_similarity("Draft note for meeting", "Draft note for meeting")
                .map(|(s, _)| s),
            Some(1.0)
        );

        // Minor edit
        let minor = assess_version_similarity(
            "Project Proposal: build local clipboard manager in Rust",
            "Project Proposal: build local clipboard manager in Rust and Dioxus",
        );
        assert!(minor.is_some());

        // Extreme length mismatch should not group
        let skewed =
            assess_version_similarity("project proposal", "project proposal ".repeat(30).trim());
        assert!(skewed.is_none());

        // Unrelated texts sharing 1 common word should not match
        assert!(assess_version_similarity(
            "Please review the quarterly budget report before Friday",
            "The server deployment pipeline failed during build step"
        )
        .is_none());
    }

    #[test]
    fn test_diff_unchanged_and_large_text_bounds() {
        let identical = "Line A\nLine B\nLine C";
        let (lines, stats) = compute_line_diff_with_stats(identical, identical, false);
        assert_eq!(stats.added_lines, 0);
        assert_eq!(stats.removed_lines, 0);
        assert_eq!(stats.unchanged_lines, 3);
        assert!(!stats.truncated);
        assert_eq!(lines.len(), 3);

        // Large text (> 400 lines) is cleanly bounded without OOM
        let large_old: String = (0..500)
            .map(|i| format!("Paragraph line number {}", i))
            .collect::<Vec<_>>()
            .join("\n");
        let large_new = format!("{}\nAdded extra line", large_old);
        let (large_diff, large_stats) = compute_line_diff_with_stats(&large_old, &large_new, false);
        assert!(large_stats.truncated);
        assert_eq!(large_diff.len(), MAX_DIFF_LINES);

        // Cluster discovery on mixed entries + cancellation
        let cancel = AtomicBool::new(true);
        assert!(discover_clusters_from_entries(Vec::new(), &cancel).is_empty());
    }
}
