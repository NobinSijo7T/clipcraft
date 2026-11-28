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
            Regex::new(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----").unwrap(),
            Regex::new(r"\b(ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9_]{20,}\b").unwrap(),
            Regex::new(r"\bgithub_pat_[A-Za-z0-9_]{20,}\b").unwrap(),
            Regex::new(r"\bAKIA[0-9A-Z]{16}\b").unwrap(),
            Regex::new(r"\b(sk|pk)_(live|test)_[A-Za-z0-9]{16,}\b").unwrap(),
            Regex::new(r"\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b")
                .unwrap(),
            Regex::new(
                r"(?i)^\s*(password|passwd|secret|api_key|apikey|token)\s*[:=]\s*\S{6,}\s*$",
            )
            .unwrap(),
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
