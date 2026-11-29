use crate::models::ContentType;
use regex::Regex;
use std::sync::OnceLock;
use url::Url;

pub fn detect_text_type(text: &str, mime: &str) -> ContentType {
    let trimmed = text.trim();
    if mime.eq_ignore_ascii_case("text/uri-list") || trimmed.starts_with("file://") {
        return ContentType::File;
    }

    if !trimmed.contains('\n') && !trimmed.contains(' ') {
        if let Ok(parsed) = Url::parse(trimmed) {
            let scheme = parsed.scheme();
            if matches!(scheme, "http" | "https" | "ftp" | "ftps" | "mailto")
                && parsed.host_str().is_some()
            {
                return ContentType::Url;
            }
        }
    }

    ContentType::Text
}

pub fn is_sensitive_content(text: &str) -> bool {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    let patterns = PATTERNS.get_or_init(|| {
        vec![
            // PEM private keys incl. PGP (AUD-008)
            Regex::new(r"-----BEGIN [A-Z0-9 ]*(PRIVATE KEY|ENCRYPTED)[- ]*-----").unwrap(),
            // GitHub tokens
            Regex::new(r"\b(ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9_]{20,}\b").unwrap(),
            Regex::new(r"\bgithub_pat_[A-Za-z0-9_]{20,}\b").unwrap(),
            // AWS static and STS temporary keys (AUD-008)
            Regex::new(r"\bAKIA[0-9A-Z]{16}\b").unwrap(),
            Regex::new(r"\bASIA[A-Z2-7]{16}\b").unwrap(),
            // Stripe keys
            Regex::new(r"\b(sk|pk)_(live|test)_[A-Za-z0-9]{16,}\b").unwrap(),
            // JWT
            Regex::new(r"\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b")
                .unwrap(),
            // Generic key=value credentials with (?m) for multiline (AUD-008)
            Regex::new(
                r"(?im)^\s*(password|passwd|secret|api_key|apikey|token|db_password|pgpassword|aws_secret_access_key)\s*[:=]\s*\S{6,}\s*$",
            )
            .unwrap(),
            // Authorization Bearer tokens (AUD-008)
            Regex::new(r"(?i)\bBearer\s+[A-Za-z0-9\-._~+/]{20,}=*\b").unwrap(),
            // Credential URLs user:pass@host (AUD-008)
            Regex::new(r"https?://[^:/?#\s]{1,100}:[^@\s]{6,}@[^\s]{4,}").unwrap(),
            // AI service API keys (AUD-008)
            Regex::new(r"\bsk-ant-[A-Za-z0-9\-]{20,}\b").unwrap(),
            Regex::new(r"\bAIza[0-9A-Za-z\-_]{35}\b").unwrap(),
            // Slack tokens (AUD-008)
            Regex::new(r"\bxox[bpa]-[A-Za-z0-9\-]{16,}\b").unwrap(),
            // GitLab personal access tokens (AUD-008)
            Regex::new(r"\bglpat-[A-Za-z0-9\-_]{20,}\b").unwrap(),
        ]
    });

    patterns.iter().any(|re| re.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_types() {
        assert_eq!(
            detect_text_type("https://rust-lang.org", "text/plain"),
            ContentType::Url
        );
        assert_eq!(
            detect_text_type("file:///home/user/doc.pdf", "text/uri-list"),
            ContentType::File
        );
        assert_eq!(
            detect_text_type("Just some notes", "text/plain"),
            ContentType::Text
        );
    }

    #[test]
    fn test_sensitive_detection() {
        assert!(is_sensitive_content(
            "-----BEGIN OPENSSH PRIVATE KEY-----\nabc"
        ));
        assert!(is_sensitive_content("AKIAIOSFODNN7EXAMPLE"));
        assert!(is_sensitive_content("password=SuperSecret123"));
        assert!(!is_sensitive_content("Hello, welcome to ClipCraft!"));
    }
}
