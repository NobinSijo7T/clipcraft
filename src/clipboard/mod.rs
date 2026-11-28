pub mod detector;
pub mod wayland;
pub mod x11;

use crate::models::ContentType;
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardPayload {
    Text { text: String, mime: String },
    Image { bytes: Vec<u8>, mime: String },
    Files { uris: String, mime: String },
}

impl ClipboardPayload {
    pub fn content_hash(&self) -> String {
        let mut hasher = Sha256::new();
        match self {
            ClipboardPayload::Text { text, .. } => {
                hasher.update(b"text:");
                hasher.update(text.as_bytes());
            }
            ClipboardPayload::Image { bytes, .. } => {
                hasher.update(b"image:");
                hasher.update(bytes);
            }
            ClipboardPayload::Files { uris, .. } => {
                hasher.update(b"files:");
                hasher.update(uris.as_bytes());
            }
        }
        hex::encode(hasher.finalize())
    }

    pub fn detected_type(&self) -> ContentType {
        match self {
            ClipboardPayload::Image { .. } => ContentType::Image,
            ClipboardPayload::Files { .. } => ContentType::File,
            ClipboardPayload::Text { text, mime } => detector::detect_text_type(text, mime),
        }
    }
}

#[derive(Debug, Error)]
pub enum ClipboardError {
    #[error("Clipboard backend unavailable: {0}")]
    Unavailable(String),
    #[error("Clipboard IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Clipboard protocol error: {0}")]
    Protocol(String),
}

pub trait ClipboardAdapter: Send + Sync {
    fn backend_name(&self) -> &'static str;
    fn read(&self) -> Result<Option<ClipboardPayload>, ClipboardError>;
    fn write(&self, payload: &ClipboardPayload) -> Result<(), ClipboardError>;
}

/// Hybrid Wayland + XWayland/X11 adapter: tries Wayland first when available,
/// and falls back to X11/XWayland when an app (e.g. Flameshot) only sets X11 CLIPBOARD.
pub struct HybridWaylandAdapter {
    wayland: wayland::WaylandAdapter,
    x11: x11::X11Adapter,
    has_x11: bool,
}

impl ClipboardAdapter for HybridWaylandAdapter {
    fn backend_name(&self) -> &'static str {
        "Wayland + XWayland"
    }

    fn read(&self) -> Result<Option<ClipboardPayload>, ClipboardError> {
        if let Ok(Some(payload)) = self.wayland.read() {
            return Ok(Some(payload));
        }
        if self.has_x11 {
            if let Ok(Some(payload)) = self.x11.read() {
                return Ok(Some(payload));
            }
        }
        self.wayland.read()
    }

    fn write(&self, payload: &ClipboardPayload) -> Result<(), ClipboardError> {
        let wl_res = self.wayland.write(payload);
        if wl_res.is_ok() {
            return Ok(());
        }
        if self.has_x11 {
            return self.x11.write(payload);
        }
        wl_res
    }
}

pub fn create_adapter() -> Box<dyn ClipboardAdapter> {
    let session_type = std::env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .to_lowercase();
    let has_wayland = std::env::var("WAYLAND_DISPLAY")
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    let has_x11 = std::env::var("DISPLAY")
        .map(|v| !v.is_empty())
        .unwrap_or(false);

    if (session_type == "wayland" || has_wayland) && wayland::WaylandAdapter::is_available() {
        Box::new(HybridWaylandAdapter {
            wayland: wayland::WaylandAdapter::new(),
            x11: x11::X11Adapter::new(),
            has_x11,
        })
    } else if has_x11 {
        Box::new(x11::X11Adapter::new())
    } else if wayland::WaylandAdapter::is_available() {
        Box::new(wayland::WaylandAdapter::new())
    } else {
        Box::new(x11::X11Adapter::new())
    }
}
