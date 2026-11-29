use crate::models::ThemeMode;
use std::process::{Command, Stdio};

/// Detects the user's Linux desktop color-scheme preference (`Some(true)` for dark,
/// `Some(false)` for light, or `None` when indeterminate so CSS `prefers-color-scheme` can apply).
pub fn detect_system_dark() -> Option<bool> {
    if let Ok(gtk_theme) = std::env::var("GTK_THEME") {
        let lower = gtk_theme.to_lowercase();
        if lower.contains(":dark") || lower.ends_with("-dark") {
            return Some(true);
        }
    }

    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let val = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if val.contains("prefer-dark") {
                return Some(true);
            }
            if val.contains("prefer-light") || val.contains("default") {
                return Some(false);
            }
        }
    }

    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let val = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if val.contains("dark") {
                return Some(true);
            }
        }
    }

    None
}

/// Resolves `ThemeMode` into a `data-theme` attribute string (`"light"`, `"dark"`, or `"system"`).
pub fn resolve_theme_attr(theme: ThemeMode) -> &'static str {
    match theme {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
        ThemeMode::System => match detect_system_dark() {
            Some(true) => "dark",
            Some(false) => "light",
            None => "system",
        },
    }
}

/// Returns whether the effective visual mode is currently dark.
pub fn is_effective_dark(theme: ThemeMode) -> bool {
    match theme {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        ThemeMode::System => detect_system_dark().unwrap_or(false),
    }
}
