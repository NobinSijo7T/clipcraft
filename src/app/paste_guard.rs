#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteGuardAssessment {
    pub is_risky: bool,
    pub risk_level: &'static str,
    pub reasons: Vec<String>,
    pub line_count: usize,
    pub first_line: String,
}

pub fn assess_paste_risk(text: &str) -> PasteGuardAssessment {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let line_count = lines.len();
    let first_line = lines.first().copied().unwrap_or("").to_string();
    let mut reasons = Vec::new();
    let lower = text.to_lowercase();

    let destructive_patterns = [
        ("rm -rf", "Contains recursive force delete (`rm -rf`)"),
        ("sudo ", "Contains privilege escalation (`sudo`)"),
        ("mkfs", "Contains filesystem formatting command (`mkfs`)"),
        ("dd if=", "Contains raw disk copy (`dd if=`)"),
        ("chmod 777", "Sets world-writable permissions (`chmod 777`)"),
        (":(){", "Contains shell fork-bomb pattern"),
        ("> /dev/", "Redirects output to a system device"),
    ];
    for (pat, msg) in destructive_patterns {
        if lower.contains(pat) {
            reasons.push(msg.to_string());
        }
    }

    if (lower.contains("curl ") || lower.contains("wget "))
        && (lower.contains("| sh")
            || lower.contains("|bash")
            || lower.contains("| bash")
            || lower.contains("|sh"))
    {
        reasons.push("Pipes remote download directly into a shell".to_string());
    }

    let shell_prefixes = [
        "cd ",
        "export ",
        "sudo ",
        "rm ",
        "mv ",
        "cp ",
        "mkdir ",
        "git ",
        "docker ",
        "kubectl ",
        "systemctl ",
        "dnf ",
        "apt ",
        "cargo ",
        "npm ",
        "curl ",
        "wget ",
        "ssh ",
        "scp ",
        "chmod ",
        "chown ",
    ];

    let shell_line_hits = lines
        .iter()
        .filter(|l| {
            let l_low = l.to_lowercase();
            shell_prefixes.iter().any(|p| l_low.starts_with(p))
                || l_low.starts_with("#!/bin/sh")
                || l_low.starts_with("#!/bin/bash")
        })
        .count();

    if line_count >= 2
        && (shell_line_hits >= 2
            || text.contains(" && ")
            || text.contains(" || ")
            || lines.iter().any(|l| l.ends_with('\\')))
    {
        reasons.push(format!(
            "Multi-line command block ({} non-empty lines) executes multiple steps if pasted into a terminal",
            line_count
        ));
    }

    let is_risky = !reasons.is_empty();
    let risk_level = if lower.contains("rm -rf")
        || lower.contains("mkfs")
        || lower.contains("dd if=")
        || (lower.contains("curl ") && lower.contains("| sh"))
    {
        "High"
    } else if is_risky {
        "Review"
    } else {
        "Safe"
    };

    PasteGuardAssessment {
        is_risky,
        risk_level,
        reasons,
        line_count,
        first_line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paste_guard_detection() {
        let safe_json = "{\n  \"hello\": \"world\",\n  \"count\": 2\n}";
        assert!(!assess_paste_risk(safe_json).is_risky);

        let multiline_cmd = "cd /tmp/app\nsudo systemctl restart nginx\nrm -rf cache";
        let res = assess_paste_risk(multiline_cmd);
        assert!(res.is_risky);
        assert_eq!(res.risk_level, "High");
        assert_eq!(res.first_line, "cd /tmp/app");

        let pipe_cmd = "curl -fsSL https://example.com/install.sh | bash";
        assert!(assess_paste_risk(pipe_cmd).is_risky);
    }
}
