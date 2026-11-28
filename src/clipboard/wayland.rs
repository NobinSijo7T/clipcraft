use crate::clipboard::{ClipboardAdapter, ClipboardError, ClipboardPayload};
use std::io::Write;
use std::process::{Command, Stdio};

const IMAGE_MIMES: &[&str] = &[
    "image/png",
    "image/x-png",
    "image/jpeg",
    "image/jpg",
    "image/webp",
    "image/bmp",
    "image/x-bmp",
    "image/x-ms-bmp",
    "image/gif",
];

const TEXT_MIMES: &[&str] = &[
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
];

pub struct WaylandAdapter;

impl WaylandAdapter {
    pub fn new() -> Self {
        Self
    }

    pub fn is_available() -> bool {
        Command::new("which")
            .arg("wl-paste")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn list_types(&self) -> Result<Vec<String>, ClipboardError> {
        let output = Command::new("wl-paste")
            .arg("--list-types")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(stdout
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect())
    }

    fn read_binary_type(&self, mime: &str) -> Result<Vec<u8>, ClipboardError> {
        let output = Command::new("wl-paste")
            .arg("--type")
            .arg(mime)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()?;

        if !output.status.success() {
            return Err(ClipboardError::Protocol(format!(
                "wl-paste failed for mime {}",
                mime
            )));
        }
        Ok(output.stdout)
    }

    fn read_text_type(&self, mime: &str) -> Result<Vec<u8>, ClipboardError> {
        let output = Command::new("wl-paste")
            .arg("--no-newline")
            .arg("--type")
            .arg(mime)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()?;

        if !output.status.success() {
            return Err(ClipboardError::Protocol(format!(
                "wl-paste failed for mime {}",
                mime
            )));
        }
        Ok(output.stdout)
    }
}

impl ClipboardAdapter for WaylandAdapter {
    fn backend_name(&self) -> &'static str {
        "Wayland (wl-clipboard)"
    }

    fn read(&self) -> Result<Option<ClipboardPayload>, ClipboardError> {
        let types = self.list_types()?;
        if types.is_empty() {
            return Ok(None);
        }

        // Ignore password-manager / sensitive hints if compositor/app advertises them
        if types.iter().any(|t| t == "x-kde-passwordManagerHint") {
            return Ok(None);
        }

        // Check known image MIME types first (without --no-newline so binary PNG/JPEG bytes aren't altered)
        for &img_mime in IMAGE_MIMES {
            if let Some(exact) = types.iter().find(|t| {
                let base = t.split(';').next().unwrap_or(t).trim();
                base.eq_ignore_ascii_case(img_mime)
            }) {
                if let Ok(bytes) = self.read_binary_type(exact) {
                    if !bytes.is_empty() {
                        return Ok(Some(ClipboardPayload::Image {
                            bytes,
                            mime: img_mime.to_string(),
                        }));
                    }
                }
            }
        }

        // Also check any other image/* MIME type advertised by screenshot tools
        for t in &types {
            let lower = t.to_lowercase();
            if lower.starts_with("image/") && !lower.contains("svg") {
                if let Ok(bytes) = self.read_binary_type(t) {
                    if !bytes.is_empty() {
                        return Ok(Some(ClipboardPayload::Image {
                            bytes,
                            mime: t.clone(),
                        }));
                    }
                }
            }
        }

        if types
            .iter()
            .any(|t| t.eq_ignore_ascii_case("text/uri-list"))
        {
            if let Ok(bytes) = self.read_text_type("text/uri-list") {
                let uris = String::from_utf8_lossy(&bytes).trim().to_string();
                if !uris.is_empty() {
                    return Ok(Some(ClipboardPayload::Files {
                        uris,
                        mime: "text/uri-list".to_string(),
                    }));
                }
            }
        }

        for &txt_mime in TEXT_MIMES {
            if types.iter().any(|t| t.eq_ignore_ascii_case(txt_mime)) {
                if let Ok(bytes) = self.read_text_type(txt_mime) {
                    let text = String::from_utf8_lossy(&bytes).to_string();
                    if !text.trim().is_empty() {
                        return Ok(Some(ClipboardPayload::Text {
                            text,
                            mime: txt_mime.to_string(),
                        }));
                    }
                }
            }
        }

        Ok(None)
    }

    fn write(&self, payload: &ClipboardPayload) -> Result<(), ClipboardError> {
        let (mime_opt, bytes): (Option<&str>, &[u8]) = match payload {
            ClipboardPayload::Text { text, .. } => (None, text.as_bytes()),
            ClipboardPayload::Files { uris, .. } => (Some("text/uri-list"), uris.as_bytes()),
            ClipboardPayload::Image { bytes, mime } => (Some(mime.as_str()), bytes.as_slice()),
        };

        let mut cmd = Command::new("wl-copy");
        if let Some(mime) = mime_opt {
            cmd.arg("--type").arg(mime);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(bytes)?;
        }

        let status = child.wait()?;
        if !status.success() {
            return Err(ClipboardError::Protocol("wl-copy exited with error".into()));
        }
        Ok(())
    }
}
