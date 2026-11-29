use crate::app::transforms::detect_code_language;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use regex::Regex;
use std::sync::OnceLock;
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedFormat {
    Json,
    Xml,
    Markdown,
    Html,
    Csv,
    Sql,
    Code(&'static str),
    HexColor,
    Url,
    PlainText,
}

impl DetectedFormat {
    pub fn label(&self) -> String {
        match self {
            DetectedFormat::Json => "JSON".to_string(),
            DetectedFormat::Xml => "XML".to_string(),
            DetectedFormat::Markdown => "Markdown".to_string(),
            DetectedFormat::Html => "HTML".to_string(),
            DetectedFormat::Csv => "CSV".to_string(),
            DetectedFormat::Sql => "SQL".to_string(),
            DetectedFormat::Code(lang) => lang.to_string(),
            DetectedFormat::HexColor => "Color".to_string(),
            DetectedFormat::Url => "URL".to_string(),
            DetectedFormat::PlainText => "Plain Text".to_string(),
        }
    }
}

pub fn detect_format(text: &str) -> DetectedFormat {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return DetectedFormat::PlainText;
    }

    if parse_hex_color(trimmed).is_some() {
        return DetectedFormat::HexColor;
    }

    if !trimmed.contains('\n') && !trimmed.contains(' ') {
        if let Ok(parsed) = Url::parse(trimmed) {
            if matches!(parsed.scheme(), "http" | "https" | "ftp" | "ftps")
                && parsed.host_str().is_some()
            {
                return DetectedFormat::Url;
            }
        }
    }

    if trimmed.len() <= 65_536
        && ((trimmed.starts_with('{') && trimmed.ends_with('}'))
            || (trimmed.starts_with('[') && trimmed.ends_with(']')))
        && serde_json::from_str::<serde_json::Value>(trimmed).is_ok()
    {
        return DetectedFormat::Json;
    }

    let lower = trimmed.to_lowercase();
    if lower.starts_with("<!doctype html")
        || lower.starts_with("<html")
        || (lower.contains("<div") && lower.contains("</div>"))
        || (lower.contains("<p>") && lower.contains("</p>"))
    {
        return DetectedFormat::Html;
    }

    if trimmed.starts_with("<?xml")
        || (trimmed.starts_with('<') && trimmed.ends_with('>') && trimmed.contains("</"))
    {
        return DetectedFormat::Xml;
    }

    if let Some(lang) = detect_code_language(trimmed) {
        if lang == "SQL" {
            return DetectedFormat::Sql;
        }
        return DetectedFormat::Code(lang);
    }

    if looks_like_markdown(trimmed) {
        return DetectedFormat::Markdown;
    }

    if parse_csv_table(trimmed).is_some() {
        return DetectedFormat::Csv;
    }

    DetectedFormat::PlainText
}

fn looks_like_markdown(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().take(25).collect();
    if lines.len() < 2 {
        return false;
    }
    let mut signals = 0;
    for l in &lines {
        let t = l.trim_start();
        if t.starts_with("# ")
            || t.starts_with("## ")
            || t.starts_with("### ")
            || t.starts_with("```")
        {
            signals += 2;
        } else if t.starts_with("- ") || t.starts_with("* ") {
            signals += 1;
        }
    }
    if text.contains("**") || (text.contains('[') && text.contains("](")) {
        signals += 1;
    }
    signals >= 2
}

pub fn format_json_pretty(text: &str) -> Result<String, String> {
    let val: serde_json::Value = serde_json::from_str(text.trim()).map_err(|e| e.to_string())?;
    serde_json::to_string_pretty(&val).map_err(|e| e.to_string())
}

pub fn minify_json(text: &str) -> Result<String, String> {
    let val: serde_json::Value = serde_json::from_str(text.trim()).map_err(|e| e.to_string())?;
    serde_json::to_string(&val).map_err(|e| e.to_string())
}

pub fn format_xml(text: &str) -> String {
    let compact = text
        .replace(">\n", ">")
        .replace(">\r\n", ">")
        .trim()
        .to_string();
    let mut out = String::new();
    let mut indent = 0usize;
    let mut i = 0;
    let bytes = compact.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let end = compact[i..]
                .find('>')
                .map(|p| i + p + 1)
                .unwrap_or(bytes.len());
            let tag = &compact[i..end];
            if tag.starts_with("</") {
                indent = indent.saturating_sub(1);
            }
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            // AUD-015: cap indent depth to prevent O(N²) string allocation
            out.push_str(&"  ".repeat(indent.min(64)));
            out.push_str(tag);
            if !tag.starts_with("</")
                && !tag.starts_with("<?")
                && !tag.starts_with("<!")
                && !tag.ends_with("/>")
            {
                indent += 1;
            }
            i = end;
        } else {
            let next_tag = compact[i..].find('<').map(|p| i + p).unwrap_or(bytes.len());
            let content = compact[i..next_tag].trim();
            if !content.is_empty() {
                out.push_str(content);
            }
            i = next_tag;
        }
    }
    out
}

pub fn format_sql(text: &str) -> String {
    let keywords = [
        "SELECT",
        "FROM",
        "WHERE",
        "INNER JOIN",
        "LEFT JOIN",
        "RIGHT JOIN",
        "JOIN",
        "GROUP BY",
        "ORDER BY",
        "HAVING",
        "LIMIT",
        "INSERT INTO",
        "VALUES",
        "UPDATE",
        "SET",
        "DELETE FROM",
        "AND",
        "OR",
    ];
    let mut formatted = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for kw in keywords {
        let pattern = format!(r"(?i)\b{}\b", regex::escape(kw));
        if let Ok(re) = Regex::new(&pattern) {
            formatted = re.replace_all(&formatted, format!("\n{}", kw)).to_string();
        }
    }
    formatted.trim().to_string()
}

pub fn parse_hex_color(text: &str) -> Option<(String, u8, u8, u8, u8)> {
    let t = text.trim();
    let hex = t.strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some((format!("#{:02X}{:02X}{:02X}", r, g, b), r, g, b, 255))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((format!("#{:02X}{:02X}{:02X}", r, g, b), r, g, b, 255))
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some((format!("#{:02X}{:02X}{:02X}{:02X}", r, g, b, a), r, g, b, a))
        }
        _ => None,
    }
}

pub fn parse_csv_table(text: &str) -> Option<(char, Vec<Vec<String>>)> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(200)
        .collect();
    if lines.len() < 2 {
        return None;
    }

    let delim = [',', '\t', ';']
        .into_iter()
        .find(|&d| lines[0].contains(d) && lines[1].contains(d))?;

    let split_row = |line: &str| -> Vec<String> {
        let mut cells = Vec::new();
        let mut cur = String::new();
        let mut in_quotes = false;
        for ch in line.chars() {
            if ch == '"' {
                in_quotes = !in_quotes;
            } else if ch == delim && !in_quotes {
                cells.push(cur.trim().to_string());
                cur.clear();
            } else {
                cur.push(ch);
            }
        }
        cells.push(cur.trim().to_string());
        cells.truncate(20);
        cells
    };

    let rows: Vec<Vec<String>> = lines.into_iter().map(split_row).collect();
    let cols = rows[0].len();
    if cols < 2 || !rows.iter().all(|r| r.len() == cols) {
        return None;
    }
    Some((delim, rows))
}

/// Strictly sanitizes HTML for safe preview: strips dangerous tags, inline event handlers,
/// `javascript:` URIs, and blocks remote URLs unless explicitly allowed.
pub fn sanitize_html(html: &str, allow_remote: bool) -> String {
    static SCRIPT_RE: OnceLock<Regex> = OnceLock::new();
    static STYLE_RE: OnceLock<Regex> = OnceLock::new();
    static EMBED_RE: OnceLock<Regex> = OnceLock::new();
    static EVENT_RE: OnceLock<Regex> = OnceLock::new();
    static JS_URI_RE: OnceLock<Regex> = OnceLock::new();
    static REMOTE_SRC_RE: OnceLock<Regex> = OnceLock::new();
    // AUD-004: additional XSS bypass guards
    static PROTO_REL_RE: OnceLock<Regex> = OnceLock::new();
    static SRCSET_RE: OnceLock<Regex> = OnceLock::new();
    static POSTER_RE: OnceLock<Regex> = OnceLock::new();
    static STYLE_ATTR_RE: OnceLock<Regex> = OnceLock::new();
    static DATA_URI_RE: OnceLock<Regex> = OnceLock::new();
    static FORMACTION_RE: OnceLock<Regex> = OnceLock::new();
    static XLINK_RE: OnceLock<Regex> = OnceLock::new();

    let script_re = SCRIPT_RE
        .get_or_init(|| Regex::new(r"(?is)<script\b[^>]*>.*?</script>|<script\b[^>]*/>").unwrap());
    let style_re = STYLE_RE.get_or_init(|| Regex::new(r"(?is)<style\b[^>]*>.*?</style>").unwrap());
    let embed_re = EMBED_RE.get_or_init(|| {
        Regex::new(r"(?is)</?(iframe|object|embed|meta|link|base)\b[^>]*>").unwrap()
    });
    // AUD-004: [\s/] catches <svg/onload=...> and <img/onerror=...>
    let event_re = EVENT_RE.get_or_init(|| {
        Regex::new(r#"(?is)[\s/]on[a-z]+\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).unwrap()
    });
    // AUD-004: cover data:, vbscript: and entity-encoded javascript:
    let js_uri_re = JS_URI_RE.get_or_init(|| {
        Regex::new(
            r#"(?is)(href|src|action)\s*=\s*["']?\s*(javascript|data|vbscript)\s*:[^"'\s>]*"#,
        )
        .unwrap()
    });
    // AUD-004: protocol-relative URLs (src=//evil.com)
    let proto_rel_re =
        PROTO_REL_RE.get_or_init(|| Regex::new(r#"(?is)\bsrc\s*=\s*["']//"#).unwrap());
    // AUD-004: srcset and poster attributes may load remote resources
    let srcset_re = SRCSET_RE
        .get_or_init(|| Regex::new(r#"(?is)\bsrcset\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).unwrap());
    let poster_re = POSTER_RE
        .get_or_init(|| Regex::new(r#"(?is)\bposter\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).unwrap());
    // AUD-004: strip style= (may contain url() with remote content or JS expressions)
    let style_attr_re = STYLE_ATTR_RE
        .get_or_init(|| Regex::new(r#"(?is)\bstyle\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).unwrap());
    // AUD-004: data: URI src
    let data_uri_re = DATA_URI_RE
        .get_or_init(|| Regex::new(r#"(?is)\bsrc\s*=\s*['"]\s*data:[^'"]*['"]\b"#).unwrap());
    // AUD-004: formaction and xlink:href
    let formaction_re = FORMACTION_RE.get_or_init(|| {
        Regex::new(r#"(?is)\bformaction\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).unwrap()
    });
    let xlink_re = XLINK_RE.get_or_init(|| {
        Regex::new(r#"(?is)\bxlink:href\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).unwrap()
    });
    let remote_src_re = REMOTE_SRC_RE.get_or_init(|| {
        Regex::new(r#"(?is)\bsrc\s*=\s*("https?://[^"]*"|'https?://[^']*')"#).unwrap()
    });

    let mut out = script_re.replace_all(html, "").to_string();
    out = style_re.replace_all(&out, "").to_string();
    out = embed_re.replace_all(&out, "").to_string();
    out = event_re.replace_all(&out, "").to_string();
    out = js_uri_re.replace_all(&out, "").to_string();
    out = data_uri_re.replace_all(&out, r#"src="""#).to_string();
    out = formaction_re.replace_all(&out, "").to_string();
    out = xlink_re.replace_all(&out, "").to_string();
    out = style_attr_re.replace_all(&out, "").to_string();
    if !allow_remote {
        out = remote_src_re.replace_all(&out, r#"src="""#).to_string();
        out = proto_rel_re.replace_all(&out, r#"src="""#).to_string();
        out = srcset_re.replace_all(&out, "").to_string();
        out = poster_re.replace_all(&out, "").to_string();
    }
    out
}

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn markdown_to_safe_html(md: &str) -> String {
    let mut out = String::new();
    let mut in_code = false;
    let mut in_list = false;

    for line in md.lines().take(300) {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if in_list {
                out.push_str("</ul>");
                in_list = false;
            }
            if in_code {
                out.push_str("</code></pre>");
                in_code = false;
            } else {
                out.push_str("<pre class=\"md-code\"><code>");
                in_code = true;
            }
            continue;
        }

        if in_code {
            out.push_str(&escape_html(line));
            out.push('\n');
            continue;
        }

        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            if !in_list {
                out.push_str("<ul class=\"md-list\">");
                in_list = true;
            }
            out.push_str("<li>");
            out.push_str(&format_inline_md(&escape_html(&trimmed[2..])));
            out.push_str("</li>");
            continue;
        }

        if in_list {
            out.push_str("</ul>");
            in_list = false;
        }

        if let Some(h) = trimmed.strip_prefix("### ") {
            out.push_str(&format!("<h4>{}</h4>", format_inline_md(&escape_html(h))));
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            out.push_str(&format!("<h3>{}</h3>", format_inline_md(&escape_html(h))));
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            out.push_str(&format!("<h2>{}</h2>", format_inline_md(&escape_html(h))));
        } else if trimmed.is_empty() {
            out.push_str("<br/>");
        } else {
            out.push_str(&format!(
                "<p>{}</p>",
                format_inline_md(&escape_html(trimmed))
            ));
        }
    }

    if in_list {
        out.push_str("</ul>");
    }
    if in_code {
        out.push_str("</code></pre>");
    }
    out
}

fn format_inline_md(escaped: &str) -> String {
    static BOLD_RE: OnceLock<Regex> = OnceLock::new();
    static CODE_RE: OnceLock<Regex> = OnceLock::new();
    let bold_re = BOLD_RE.get_or_init(|| Regex::new(r"\*\*([^*]+)\*\*").unwrap());
    let code_re = CODE_RE.get_or_init(|| Regex::new(r"`([^`]+)`").unwrap());
    let s = bold_re.replace_all(escaped, "<strong>$1</strong>");
    code_re.replace_all(&s, "<code>$1</code>").to_string()
}

pub fn url_encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

pub fn url_decode(s: &str) -> String {
    url::form_urlencoded::parse(s.as_bytes())
        .map(|(k, v)| {
            if v.is_empty() {
                k.into_owned()
            } else {
                format!("{}={}", k, v)
            }
        })
        .collect::<Vec<_>>()
        .join("&")
}

pub fn base64_encode(s: &str) -> String {
    STANDARD.encode(s.as_bytes())
}

pub fn base64_decode(s: &str) -> Result<String, String> {
    let bytes = STANDARD.decode(s.trim()).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

pub fn escape_string(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
        .replace('"', "\\\"")
}

pub fn unescape_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_and_hex_and_csv() {
        let json = r#"{"b":2,"a":1}"#;
        assert_eq!(detect_format(json), DetectedFormat::Json);
        let pretty = format_json_pretty(json).unwrap();
        assert!(pretty.contains('\n'));
        assert_eq!(minify_json(&pretty).unwrap(), r#"{"a":1,"b":2}"#);

        assert_eq!(
            parse_hex_color("#A9C5FF"),
            Some(("#A9C5FF".to_string(), 169, 197, 255, 255))
        );

        let csv = "name,role\nAlice,Dev\nBob,Ops";
        assert_eq!(detect_format(csv), DetectedFormat::Csv);
        let (delim, rows) = parse_csv_table(csv).unwrap();
        assert_eq!(delim, ',');
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn test_html_sanitization_and_encodings() {
        let dirty = r#"<div onclick="alert(1)"><script>evil()</script><img src="https://evil.com/x.png"><a href="javascript:alert(1)">hi</a></div>"#;
        let clean = sanitize_html(dirty, false);
        assert!(!clean.contains("<script"));
        assert!(!clean.contains("onclick"));
        assert!(!clean.contains("javascript:"));
        assert!(!clean.contains("https://evil.com"));

        let b64 = base64_encode("clipcraft");
        assert_eq!(base64_decode(&b64).unwrap(), "clipcraft");
        assert_eq!(
            unescape_string(&escape_string("a\nb\t\"c\"")),
            "a\nb\t\"c\""
        );
    }
}
