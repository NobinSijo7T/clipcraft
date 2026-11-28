use crate::models::UserSettings;
use std::process::{Command, Stdio};

pub fn register_all_gnome_shortcuts(settings: &UserSettings) -> Result<(), String> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();
    if !desktop.contains("gnome") {
        return Ok(());
    }

    let settings_clone = settings.clone();
    std::thread::spawn(move || {
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.to_str().map(|s| s.to_string()))
            .filter(|s| !s.contains("target/debug") && std::path::Path::new(s).exists())
            .unwrap_or_else(|| "clipcraft".to_string());

        let entries = [
            (
                "clipcraft",
                "Open ClipCraft",
                exe.clone(),
                settings_clone.global_shortcut,
            ),
            (
                "clipcraft-popup",
                "ClipCraft Quick Popup",
                format!("{} --popup", exe),
                settings_clone.popup_shortcut,
            ),
            (
                "clipcraft-private",
                "ClipCraft Toggle Private Mode",
                format!("{} --toggle-private", exe),
                settings_clone.private_shortcut,
            ),
            (
                "clipcraft-pause",
                "ClipCraft Pause Monitoring",
                format!("{} --toggle-pause", exe),
                settings_clone.pause_shortcut,
            ),
        ];

        for (slug, name, cmd, binding) in entries {
            register_single_gnome_shortcut(slug, name, &cmd, &binding);
        }
    });

    Ok(())
}

fn register_single_gnome_shortcut(slug: &str, name: &str, command: &str, binding: &str) {
    let binding = binding.trim();
    let path = format!(
        "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/{}/",
        slug
    );
    let schema_path = format!(
        "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:{}",
        path
    );

    let _ = Command::new("gsettings")
        .args(["set", &schema_path, "name", name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    let _ = Command::new("gsettings")
        .args(["set", &schema_path, "command", command])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    let _ = Command::new("gsettings")
        .args(["set", &schema_path, "binding", binding])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if binding.is_empty() {
        return;
    }

    if let Ok(out) = Command::new("gsettings")
        .args([
            "get",
            "org.gnome.settings-daemon.plugins.media-keys",
            "custom-keybindings",
        ])
        .output()
    {
        let current = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !current.contains(&path) {
            let updated = if current == "@as []" || current == "[]" || current.is_empty() {
                format!("['{}']", path)
            } else if current.ends_with(']') {
                format!("{}, '{}']", &current[..current.len() - 1], path)
            } else {
                format!("['{}']", path)
            };
            let _ = Command::new("gsettings")
                .args([
                    "set",
                    "org.gnome.settings-daemon.plugins.media-keys",
                    "custom-keybindings",
                    &updated,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}
