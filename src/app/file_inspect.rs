use chrono::{DateTime, Utc};
use std::path::Path;
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectedFile {
    pub raw_uri: String,
    pub display_path: String,
    pub file_name: String,
    pub extension: Option<String>,
    pub mime_guess: &'static str,
    pub exists: bool,
    pub is_dir: bool,
    pub byte_size: Option<u64>,
    pub modified: Option<String>,
}

pub fn mime_from_extension(ext: Option<&str>) -> &'static str {
    match ext.map(|e| e.to_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("json") => "application/json",
        Some("xml") => "application/xml",
        Some("csv") => "text/csv",
        Some("md") | Some("markdown") => "text/markdown",
        Some("html") | Some("htm") => "text/html",
        Some("rs") | Some("py") | Some("js") | Some("ts") | Some("sh") | Some("txt")
        | Some("log") | Some("toml") | Some("yaml") | Some("yml") => "text/plain",
        Some("pdf") => "application/pdf",
        Some("zip") | Some("tar") | Some("gz") | Some("xz") | Some("rpm") | Some("deb") => {
            "application/octet-stream"
        }
        _ => "application/octet-stream",
    }
}

/// Inspects metadata only via `symlink_metadata` (never opens or reads file contents).
pub fn inspect_single_file_uri(raw: &str) -> InspectedFile {
    let trimmed = raw.trim();
    let display_path = if let Ok(parsed) = Url::parse(trimmed) {
        if parsed.scheme() == "file" {
            parsed
                .to_file_path()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|_| trimmed.to_string())
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };

    let path = Path::new(&display_path);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| display_path.clone());
    let extension = path.extension().map(|e| e.to_string_lossy().into_owned());
    let mime_guess = mime_from_extension(extension.as_deref());

    let meta = std::fs::symlink_metadata(path).ok();
    let exists = meta.is_some();
    let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
    let byte_size = meta
        .as_ref()
        .and_then(|m| if m.is_file() { Some(m.len()) } else { None });
    let modified = meta.and_then(|m| m.modified().ok()).map(|st| {
        let dt: DateTime<Utc> = st.into();
        dt.format("%Y-%m-%d %H:%M:%S UTC").to_string()
    });

    InspectedFile {
        raw_uri: trimmed.to_string(),
        display_path,
        file_name,
        extension,
        mime_guess,
        exists,
        is_dir,
        byte_size,
        modified,
    }
}

pub fn parse_file_uris(raw: &str) -> Vec<InspectedFile> {
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .take(50)
        .map(inspect_single_file_uri)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_metadata_inspection_without_reading_contents() {
        let tmp = std::env::temp_dir().join("clipcraft_file_inspect_test.json");
        std::fs::write(&tmp, b"{\"secret\":\"not-read\"}").unwrap();
        let uri = format!("file://{}", tmp.display());
        let list = parse_file_uris(&uri);
        assert_eq!(list.len(), 1);
        assert!(list[0].exists);
        assert!(!list[0].is_dir);
        assert_eq!(list[0].extension.as_deref(), Some("json"));
        assert_eq!(list[0].mime_guess, "application/json");
        assert_eq!(list[0].byte_size, Some(21));
        let _ = std::fs::remove_file(tmp);
    }
}
