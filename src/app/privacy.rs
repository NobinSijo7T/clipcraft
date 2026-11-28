use crate::clipboard::detector::is_sensitive_content;
use crate::models::{AppExclusion, SensitiveHandling};
use std::process::{Command, Stdio};

pub fn detect_active_app() -> Option<String> {
    if let Ok(display) = std::env::var("DISPLAY") {
        if !display.is_empty() {
            if let Some(app) = detect_x11_active_app() {
                return Some(app);
            }
        }
    }
    None
}

fn detect_x11_active_app() -> Option<String> {
    let output = Command::new("xprop")
        .args(["-root", "_NET_ACTIVE_WINDOW"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let win_id = stdout.split('#').nth(1)?.trim();
    if win_id == "0x0" || win_id.is_empty() {
        return None;
    }

    let wm_class = Command::new("xprop")
        .args(["-id", win_id, "WM_CLASS"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !wm_class.status.success() {
        return None;
    }
    let class_str = String::from_utf8_lossy(&wm_class.stdout);
    let last_quoted = class_str.rsplit('"').nth(1)?;
    if last_quoted.is_empty() {
        None
    } else {
        Some(last_quoted.to_string())
    }
}

pub fn is_app_excluded(active_app: Option<&str>, exclusions: &[AppExclusion]) -> bool {
    let Some(app) = active_app else {
        return false;
    };
    let app_lower = app.to_lowercase();
    exclusions
        .iter()
        .any(|ex| app_lower.contains(&ex.app_name.to_lowercase()))
}

pub enum SensitiveAction {
    Skip,
    StoreFlagged,
    StoreNormal,
}

pub fn evaluate_text_sensitivity(text: &str, handling: SensitiveHandling) -> SensitiveAction {
    if text.trim().is_empty() {
        return SensitiveAction::Skip;
    }
    if !is_sensitive_content(text) {
        return SensitiveAction::StoreNormal;
    }
    match handling {
        SensitiveHandling::Ignore => SensitiveAction::Skip,
        SensitiveHandling::Warn => SensitiveAction::StoreFlagged,
        SensitiveHandling::Allow => SensitiveAction::StoreNormal,
    }
}
