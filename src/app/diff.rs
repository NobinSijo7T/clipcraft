use std::collections::HashSet;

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

const MAX_DIFF_LINES: usize = 400;

/// Lightweight LCS line-based diff. Caps comparison at 400 lines per side to keep memory bounded.
pub fn compute_line_diff(old_text: &str, new_text: &str, ignore_whitespace: bool) -> Vec<DiffLine> {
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
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if old_norm[i] == new_norm[j] {
            out.push(DiffLine {
                kind: DiffKind::Unchanged,
                old_line_no: Some(i + 1),
                new_line_no: Some(j + 1),
                text: new_lines[j].to_string(),
            });
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(DiffLine {
                kind: DiffKind::Removed,
                old_line_no: Some(i + 1),
                new_line_no: None,
                text: old_lines[i].to_string(),
            });
            i += 1;
        } else {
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
        out.push(DiffLine {
            kind: DiffKind::Removed,
            old_line_no: Some(i + 1),
            new_line_no: None,
            text: old_lines[i].to_string(),
        });
        i += 1;
    }

    while j < m {
        out.push(DiffLine {
            kind: DiffKind::Added,
            old_line_no: None,
            new_line_no: Some(j + 1),
            text: new_lines[j].to_string(),
        });
        j += 1;
    }

    out
}

/// Lightweight deterministic Jaccard token similarity (0.0..=1.0), bounded to 4 KB.
pub fn text_similarity_score(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let a_slice: String = a.chars().take(4096).collect();
    let b_slice: String = b.chars().take(4096).collect();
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
        let diff = compute_line_diff(old, new, false);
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

        let score = text_similarity_score(
            "Install dependencies using DNF",
            "Install dependencies using DNF on Fedora",
        );
        assert!(score > 0.5);
        assert!(text_similarity_score("Install dependencies", "SELECT * FROM users") < 0.2);
    }
}
