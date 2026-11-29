use std::process::{Command, Stdio};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTransform {
    Uppercase,
    Lowercase,
    Capitalize,
    TrimWhitespace,
    RemoveBlankLines,
    SortLines,
}

impl TextTransform {
    pub fn label(&self) -> &'static str {
        match self {
            TextTransform::Uppercase => "UPPERCASE",
            TextTransform::Lowercase => "lowercase",
            TextTransform::Capitalize => "Capitalize",
            TextTransform::TrimWhitespace => "Trim Spaces",
            TextTransform::RemoveBlankLines => "Drop Blank Lines",
            TextTransform::SortLines => "Sort Lines A-Z",
        }
    }
}

pub fn apply_transform(input: &str, transform: TextTransform) -> String {
    match transform {
        TextTransform::Uppercase => input.to_uppercase(),
        TextTransform::Lowercase => input.to_lowercase(),
        TextTransform::Capitalize => input
            .split_inclusive(char::is_whitespace)
            .map(|token| {
                let mut chars = token.chars();
                match chars.next() {
                    Some(first) => {
                        let mut out = first.to_uppercase().to_string();
                        out.push_str(&chars.as_str().to_lowercase());
                        out
                    }
                    None => String::new(),
                }
            })
            .collect(),
        TextTransform::TrimWhitespace => input
            .lines()
            .map(|l| l.trim())
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        TextTransform::RemoveBlankLines => {
            let mut result = Vec::new();
            let mut prev_blank = false;
            for line in input.lines() {
                let is_blank = line.trim().is_empty();
                if is_blank {
                    if !prev_blank {
                        result.push("");
                    }
                    prev_blank = true;
                } else {
                    result.push(line);
                    prev_blank = false;
                }
            }
            result.join("\n")
        }
        TextTransform::SortLines => {
            let mut lines: Vec<&str> = input.lines().collect();
            lines.sort_by_key(|a| a.to_lowercase());
            lines.join("\n")
        }
    }
}

/// Lightweight local code-language detector. Skips large blobs (>32 KB) to avoid CPU spikes.
pub fn detect_code_language(text: &str) -> Option<&'static str> {
    if text.len() > 32_768 {
        return None;
    }
    let trimmed = text.trim();
    if trimmed.len() < 12
        || !trimmed.contains('\n')
            && !trimmed.contains('{')
            && !trimmed.contains("fn ")
            && !trimmed.contains("def ")
    {
        return None;
    }

    if ((trimmed.starts_with('{') && trimmed.ends_with('}'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']')))
        && serde_json::from_str::<serde_json::Value>(trimmed).is_ok()
    {
        return Some("JSON");
    }

    if trimmed.starts_with("#!/bin/bash")
        || trimmed.starts_with("#!/usr/bin/env bash")
        || trimmed.starts_with("#!/bin/sh")
    {
        return Some("Bash");
    }
    if trimmed.contains("fn main()")
        || trimmed.contains("pub fn ")
        || trimmed.contains("impl ")
        || (trimmed.contains("let mut ") && trimmed.contains("::"))
    {
        return Some("Rust");
    }
    if trimmed.contains("def ")
        && (trimmed.contains("import ") || trimmed.contains("self") || trimmed.contains(":\n"))
    {
        return Some("Python");
    }
    if trimmed.contains("SELECT ") && trimmed.contains(" FROM ") {
        return Some("SQL");
    }
    if trimmed.contains("<!DOCTYPE html")
        || trimmed.contains("<html")
        || (trimmed.contains("<div") && trimmed.contains("</div>"))
    {
        return Some("HTML");
    }
    if trimmed.contains("function ")
        || trimmed.contains("const ") && trimmed.contains("=>")
        || trimmed.contains("export default")
    {
        return Some("JavaScript / TypeScript");
    }
    if trimmed.contains("package main") && trimmed.contains("func ") {
        return Some("Go");
    }
    if trimmed.contains("#include <") {
        return Some("C / C++");
    }

    None
}

pub fn extract_url_domain(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw.trim()).ok()?;
    parsed.host_str().map(|h| h.to_string())
}

/// Explicitly fetch a URL's `<title>` only when requested by user action.
pub fn fetch_url_title(raw: &str) -> Result<String, String> {
    let parsed = Url::parse(raw.trim()).map_err(|e| e.to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Only http/https URLs support title preview".to_string());
    }

    let output = Command::new("curl")
        .args([
            "-sL",
            "--max-time",
            "4",
            "--max-filesize",
            "262144",
            "--user-agent",
            "ClipCraft/0.1",
            // AUD-007: restrict curl protocols to prevent SSRF via file://, gopher://, etc.
            "--proto",
            "=http,https",
            "--proto-redir",
            "=http,https",
            "--",
            parsed.as_str(),
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to run curl: {}", e))?;

    if !output.status.success() {
        return Err("Unable to fetch page".to_string());
    }

    let html = String::from_utf8_lossy(&output.stdout);
    // AUD-007: use regex directly on `html` to avoid byte-offset mismatch
    // when lowercasing Unicode chars (e.g. İ → 2-byte) would shift indices.
    static TITLE_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let title_re = TITLE_RE
        .get_or_init(|| regex::Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap());
    if let Some(caps) = title_re.captures(html.as_ref()) {
        if let Some(m) = caps.get(1) {
            let title = m.as_str().split_whitespace().collect::<Vec<_>>().join(" ");
            if !title.is_empty() {
                return Ok(title);
            }
        }
    }

    Err("No page title found".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_text_transforms() {
        assert_eq!(
            apply_transform("hello world", TextTransform::Uppercase),
            "HELLO WORLD"
        );
        assert_eq!(apply_transform("HELLO", TextTransform::Lowercase), "hello");
        assert_eq!(
            apply_transform("hello WORLD", TextTransform::Capitalize),
            "Hello World"
        );
        assert_eq!(
            apply_transform("  a  \n  b  ", TextTransform::TrimWhitespace),
            "a\nb"
        );
        assert_eq!(
            apply_transform("a\n\n\nb", TextTransform::RemoveBlankLines),
            "a\n\nb"
        );
        assert_eq!(
            apply_transform("c\na\nb", TextTransform::SortLines),
            "a\nb\nc"
        );
    }

    #[test]
    fn test_code_detection() {
        assert_eq!(
            detect_code_language("pub fn hello() {\n    let mut x = std::vec::Vec::new();\n}"),
            Some("Rust")
        );
        assert_eq!(
            detect_code_language("{\"a\": 1, \"b\": true}"),
            Some("JSON")
        );
        assert_eq!(detect_code_language("Just plain English text."), None);
    }
}
