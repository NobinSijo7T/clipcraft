use crate::models::{
    AccentColor, AppExclusion, CardSize, DuplicateHandling, HistoryStats, LayoutDensity,
    SensitiveHandling, ThemeMode, UserSettings,
};
use crate::ui::format_bytes;
use crate::ui::shortcuts_ui::{KeycapList, ShortcutCaptureModal};
use dioxus::prelude::*;

#[component]
pub fn SettingsView(
    settings: UserSettings,
    exclusions: Vec<AppExclusion>,
    stats: HistoryStats,
    active_workspace_name: String,
    on_save: EventHandler<UserSettings>,
    on_add_exclusion: EventHandler<String>,
    on_remove_exclusion: EventHandler<i64>,
    on_clear_history: EventHandler<bool>,
    on_clear_images: EventHandler<bool>,
    on_export: EventHandler<(String, bool, Option<i64>)>,
    on_import: EventHandler<String>,
    on_backup: EventHandler<String>,
    on_restore: EventHandler<String>,
    on_replay_onboarding: EventHandler<()>,
) -> Element {
    let mut new_app = use_signal(String::new);
    let mut capture_target = use_signal(|| Option::<(&'static str, &'static str, String)>::None);
    let mut shortcut_search = use_signal(String::new);
    let mut export_workspace_only = use_signal(|| true);
    let mut export_path = use_signal(|| {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        format!("{}/clipcraft-export.json", home)
    });
    let mut backup_path = use_signal(|| {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        format!("{}/clipcraft-backup.db", home)
    });
    let mut confirm_action = use_signal(|| Option::<(&'static str, bool)>::None);

    let s_private = settings.clone();
    let s_sensitive = settings.clone();
    let s_dup = settings.clone();
    let s_autostart = settings.clone();
    let s_min = settings.clone();
    let s_bg = settings.clone();
    let s_notif = settings.clone();
    let s_theme = settings.clone();
    let s_accent = settings.clone();
    let s_density = settings.clone();
    let s_card_size = settings.clone();
    let s_retention = settings.clone();
    let s_img_limit = settings.clone();
    let s_paste_guard = settings.clone();
    let s_shortcuts = settings.clone();

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Settings & Privacy" }
                    p { class: "editorial-subtitle", "Configure privacy, shortcuts, appearance, retention, and local backups." }
                }
            }

            div { class: "settings-grid",
                div { class: "settings-card",
                    h3 { "Privacy & Security" }

                    div { class: "setting-row",
                        div {
                            div { "Private Mode" }
                            div { class: "setting-desc", "Pause all clipboard recording immediately." }
                        }
                        button {
                            class: if settings.private_mode { "btn btn-primary" } else { "btn" },
                            onclick: move |_| {
                                let mut next = s_private.clone();
                                next.private_mode = !next.private_mode;
                                on_save.call(next);
                            },
                            if settings.private_mode { "Enabled" } else { "Disabled" }
                        }
                    }

                    div { class: "setting-row",
                        div {
                            div { "Terminal Paste Guard" }
                            div { class: "setting-desc", "Warn before copying multiline or risky shell commands." }
                        }
                        button {
                            class: if settings.paste_guard_enabled { "btn btn-primary" } else { "btn" },
                            onclick: move |_| {
                                let mut next = s_paste_guard.clone();
                                next.paste_guard_enabled = !next.paste_guard_enabled;
                                on_save.call(next);
                            },
                            if settings.paste_guard_enabled { "Enabled" } else { "Disabled" }
                        }
                    }

                    div { class: "setting-row",
                        div {
                            div { "Sensitive Content" }
                            div { class: "setting-desc", "Passwords, private keys, JWTs, API tokens." }
                        }
                        select {
                            class: "select-pill",
                            onchange: move |ev| {
                                let mut next = s_sensitive.clone();
                                next.sensitive_handling = SensitiveHandling::from_str(&ev.value());
                                on_save.call(next);
                            },
                            option { value: "ignore", selected: settings.sensitive_handling == SensitiveHandling::Ignore, "Ignore" }
                            option { value: "warn", selected: settings.sensitive_handling == SensitiveHandling::Warn, "Warn & Flag" }
                            option { value: "allow", selected: settings.sensitive_handling == SensitiveHandling::Allow, "Allow" }
                        }
                    }

                    div { class: "setting-row",
                        div {
                            div { "Duplicate Handling" }
                            div { class: "setting-desc", "When copying identical content again:" }
                        }
                        select {
                            class: "select-pill",
                            onchange: move |ev| {
                                let mut next = s_dup.clone();
                                next.duplicate_handling = DuplicateHandling::from_str(&ev.value());
                                on_save.call(next);
                            },
                            option { value: "update", selected: settings.duplicate_handling == DuplicateHandling::UpdateTimestamp, "Move to Top" }
                            option { value: "ignore", selected: settings.duplicate_handling == DuplicateHandling::Ignore, "Ignore" }
                            option { value: "keep", selected: settings.duplicate_handling == DuplicateHandling::KeepBoth, "Keep Both" }
                        }
                    }

                    div {
                        div { style: "margin-bottom: 6px;", "Excluded Applications" }
                        div { style: "display: flex; gap: 8px; margin-bottom: 10px;",
                            input {
                                class: "text-input",
                                style: "flex: 1;",
                                r#type: "text",
                                placeholder: "e.g. keepassxc, 1password",
                                value: "{new_app}",
                                oninput: move |ev| new_app.set(ev.value()),
                            }
                            button {
                                class: "btn btn-primary",
                                onclick: move |_| {
                                    let val = new_app.read().clone();
                                    if !val.trim().is_empty() {
                                        on_add_exclusion.call(val);
                                        new_app.set(String::new());
                                    }
                                },
                                "Add"
                            }
                        }
                        div { class: "exclusion-list",
                            for ex in exclusions {
                                span { class: "exclusion-tag", key: "ex-{ex.id}",
                                    "{ex.app_name}"
                                    button {
                                        class: "btn-icon",
                                        style: "padding: 0 4px;",
                                        onclick: move |_| on_remove_exclusion.call(ex.id),
                                        "×"
                                    }
                                }
                            }
                        }
                    }
                }

                div { class: "settings-card",
                    h3 { "Retention & Image Storage" }

                    div { class: "setting-row",
                        div {
                            div { "History Retention" }
                            div { class: "setting-desc", "Keep pinned items protected." }
                        }
                        select {
                            class: "select-pill",
                            onchange: move |ev| {
                                if let Ok(days) = ev.value().parse::<u32>() {
                                    let mut next = s_retention.clone();
                                    next.retention_days = days;
                                    on_save.call(next);
                                }
                            },
                            option { value: "7", selected: settings.retention_days == 7, "7 days" }
                            option { value: "30", selected: settings.retention_days == 30, "30 days" }
                            option { value: "90", selected: settings.retention_days == 90, "90 days" }
                            option { value: "0", selected: settings.retention_days == 0, "Forever" }
                        }
                    }

                    div { class: "setting-row",
                        div {
                            div { "Max Image Storage" }
                            div { class: "setting-desc",
                                "{format_bytes(stats.image_storage_bytes)} across {stats.image_count} images."
                            }
                        }
                        select {
                            class: "select-pill",
                            onchange: move |ev| {
                                if let Ok(mb) = ev.value().parse::<u64>() {
                                    let mut next = s_img_limit.clone();
                                    next.max_image_storage_mb = mb;
                                    on_save.call(next);
                                }
                            },
                            option { value: "100", selected: settings.max_image_storage_mb == 100, "100 MB" }
                            option { value: "250", selected: settings.max_image_storage_mb == 250, "250 MB" }
                            option { value: "500", selected: settings.max_image_storage_mb == 500, "500 MB" }
                            option { value: "1024", selected: settings.max_image_storage_mb == 1024, "1 GB" }
                        }
                    }

                    div { class: "setting-row",
                        button {
                            class: "btn btn-danger",
                            onclick: move |_| confirm_action.set(Some(("images", true))),
                            "Clear Unpinned Images"
                        }
                        button {
                            class: "btn btn-danger",
                            onclick: move |_| confirm_action.set(Some(("history", false))),
                            "Clear All History"
                        }
                    }
                }

                div { class: "settings-card",
                    h3 { "Appearance & Layout" }

                    div { class: "setting-row",
                        div { "Theme" }
                        select {
                            class: "select-pill",
                            onchange: move |ev| {
                                let mut next = s_theme.clone();
                                next.theme = ThemeMode::from_str(&ev.value());
                                on_save.call(next);
                            },
                            option { value: "light", selected: settings.theme == ThemeMode::Light, "Light (Paper)" }
                            option { value: "dark", selected: settings.theme == ThemeMode::Dark, "Dark" }
                            option { value: "system", selected: settings.theme == ThemeMode::System, "System (Auto)" }
                        }
                    }

                    div { class: "setting-row",
                        div { "Accent Color" }
                        select {
                            class: "select-pill",
                            onchange: move |ev| {
                                let mut next = s_accent.clone();
                                next.accent_color = AccentColor::from_str(&ev.value());
                                on_save.call(next);
                            },
                            option { value: "blue", selected: settings.accent_color == AccentColor::Blue, "Pastel Blue" }
                            option { value: "yellow", selected: settings.accent_color == AccentColor::Yellow, "Pastel Yellow" }
                            option { value: "green", selected: settings.accent_color == AccentColor::Green, "Pastel Green" }
                            option { value: "peach", selected: settings.accent_color == AccentColor::Peach, "Peach" }
                        }
                    }

                    div { class: "setting-row",
                        div { "Layout Density" }
                        select {
                            class: "select-pill",
                            onchange: move |ev| {
                                let mut next = s_density.clone();
                                next.layout_density = LayoutDensity::from_str(&ev.value());
                                on_save.call(next);
                            },
                            option { value: "comfortable", selected: settings.layout_density == LayoutDensity::Comfortable, "Comfortable" }
                            option { value: "compact", selected: settings.layout_density == LayoutDensity::Compact, "Compact" }
                        }
                    }

                    div { class: "setting-row",
                        div { "Card Size" }
                        select {
                            class: "select-pill",
                            onchange: move |ev| {
                                let mut next = s_card_size.clone();
                                next.card_size = CardSize::from_str(&ev.value());
                                on_save.call(next);
                            },
                            option { value: "small", selected: settings.card_size == CardSize::Small, "Small" }
                            option { value: "medium", selected: settings.card_size == CardSize::Medium, "Medium" }
                            option { value: "large", selected: settings.card_size == CardSize::Large, "Large" }
                        }
                    }
                }

                div { class: "settings-card",
                    h3 { "Desktop & Global Shortcuts" }

                    div { class: "setting-row",
                        div { "Launch on Startup" }
                        button {
                            class: if settings.launch_on_startup { "btn btn-primary" } else { "btn" },
                            onclick: move |_| {
                                let mut next = s_autostart.clone();
                                next.launch_on_startup = !next.launch_on_startup;
                                on_save.call(next);
                            },
                            if settings.launch_on_startup { "Enabled" } else { "Disabled" }
                        }
                    }

                    div { class: "setting-row",
                        div { "Start Minimized" }
                        button {
                            class: if settings.start_minimized { "btn btn-primary" } else { "btn" },
                            onclick: move |_| {
                                let mut next = s_min.clone();
                                next.start_minimized = !next.start_minimized;
                                on_save.call(next);
                            },
                            if settings.start_minimized { "On" } else { "Off" }
                        }
                    }

                    div { class: "setting-row",
                        div { "Run in Background" }
                        button {
                            class: if settings.run_in_background { "btn btn-primary" } else { "btn" },
                            onclick: move |_| {
                                let mut next = s_bg.clone();
                                next.run_in_background = !next.run_in_background;
                                on_save.call(next);
                            },
                            if settings.run_in_background { "On" } else { "Off" }
                        }
                    }

                    div { class: "setting-row",
                        div { "Notifications" }
                        button {
                            class: if settings.show_notifications { "btn btn-primary" } else { "btn" },
                            onclick: move |_| {
                                let mut next = s_notif.clone();
                                next.show_notifications = !next.show_notifications;
                                on_save.call(next);
                            },
                            if settings.show_notifications { "On" } else { "Off" }
                        }
                    }

                    div { class: "setting-row",
                        div {
                            div { "Setup Guide" }
                            div { class: "setting-desc", "Review clipboard permissions, privacy, and theme selection." }
                        }
                        button {
                            class: "btn",
                            onclick: move |_| on_replay_onboarding.call(()),
                            "Replay Onboarding"
                        }
                    }

                    div { class: "shortcut-list",
                        div { class: "shortcut-group-title", "Keyboard Shortcuts (click to rebind)" }
                        input {
                            class: "text-input",
                            style: "margin-bottom: 6px; padding: 6px 10px; font-size: 12px;",
                            r#type: "text",
                            placeholder: "Search shortcuts...",
                            value: "{shortcut_search}",
                            oninput: move |ev| shortcut_search.set(ev.value()),
                        }
                        {
                            let filter = shortcut_search.read().to_lowercase();
                            let items = [
                                ("global", "Open ClipCraft", settings.global_shortcut.clone()),
                                ("popup", "Quick Clipboard Popup", settings.popup_shortcut.clone()),
                                ("palette", "Command Palette", settings.palette_shortcut.clone()),
                                ("private", "Toggle Private Mode", settings.private_shortcut.clone()),
                                ("pause", "Pause Monitoring", settings.pause_shortcut.clone()),
                            ];
                            rsx! {
                                for (key_id, title, binding) in items {
                                    if filter.is_empty() || title.to_lowercase().contains(&filter) {
                                        button {
                                            key: "sc-{key_id}",
                                            class: "shortcut-row",
                                            onclick: move |_| {
                                                capture_target.set(Some((key_id, title, binding.clone())));
                                            },
                                            span { "{title}" }
                                            KeycapList { binding: binding.clone() }
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "shortcut-group-title", "Navigation" }
                        div { class: "shortcut-row", style: "cursor: default;",
                            span { "Next / previous items" }
                            span { class: "keycap-group",
                                kbd { class: "keycap", "↓" }
                                kbd { class: "keycap", "↑" }
                            }
                        }
                        div { class: "shortcut-row", style: "cursor: default;",
                            span { "Copy selected item" }
                            kbd { class: "keycap", "return" }
                        }
                        div { class: "shortcut-row", style: "cursor: default;",
                            span { "Close popup / preview" }
                            kbd { class: "keycap", "esc" }
                        }
                    }
                }

                div { class: "settings-card",
                    h3 { "Export, Import & Safe Backup" }
                    div { class: "setting-desc",
                        "Files are written locally and never overwrite existing backups."
                    }
                    input {
                        class: "text-input",
                        value: "{export_path}",
                        oninput: move |ev| export_path.set(ev.value()),
                    }
                    div { style: "display: flex; align-items: center; justify-content: space-between; font-size: 12px;",
                        span { "Export scope:" }
                        select {
                            class: "select-pill",
                            onchange: move |ev| export_workspace_only.set(ev.value() == "current"),
                            option { value: "current", selected: *export_workspace_only.read(), "Workspace: {active_workspace_name}" }
                            option { value: "all", selected: !*export_workspace_only.read(), "All Workspaces" }
                        }
                    }
                    div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
                        button {
                            class: "btn btn-primary",
                            onclick: move |_| {
                                let ws_filter = if *export_workspace_only.read() {
                                    Some(settings.active_workspace_id)
                                } else {
                                    None
                                };
                                on_export.call((export_path.read().clone(), true, ws_filter));
                            },
                            "Export JSON"
                        }
                        button {
                            class: "btn",
                            onclick: move |_| on_import.call(export_path.read().clone()),
                            "Import JSON"
                        }
                    }

                    div { class: "menu-divider" }

                    input {
                        class: "text-input",
                        value: "{backup_path}",
                        oninput: move |ev| backup_path.set(ev.value()),
                    }
                    div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
                        button {
                            class: "btn btn-primary",
                            onclick: move |_| on_backup.call(backup_path.read().clone()),
                            "Backup SQLite"
                        }
                        button {
                            class: "btn",
                            onclick: move |_| {
                                let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
                                let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
                                on_backup.call(format!("{}/clipcraft-snapshot-{}.db", home, ts));
                            },
                            "Timestamped Snapshot"
                        }
                        button {
                            class: "btn",
                            onclick: move |_| on_restore.call(backup_path.read().clone()),
                            "Restore SQLite"
                        }
                    }
                }
            }

            if let Some((key_id, title, initial_binding)) = capture_target.read().clone() {
                ShortcutCaptureModal {
                    label: title.to_string(),
                    initial_binding: initial_binding,
                    on_apply: move |new_binding: String| {
                        let mut next = s_shortcuts.clone();
                        match key_id {
                            "global" => next.global_shortcut = new_binding,
                            "popup" => next.popup_shortcut = new_binding,
                            "palette" => next.palette_shortcut = new_binding,
                            "private" => next.private_shortcut = new_binding,
                            "pause" => next.pause_shortcut = new_binding,
                            _ => {}
                        }
                        on_save.call(next);
                    },
                    on_close: move |_| capture_target.set(None),
                }
            }

            if let Some((kind, keep_pinned)) = *confirm_action.read() {
                div {
                    class: "modal-backdrop",
                    onclick: move |_| confirm_action.set(None),
                    div {
                        class: "modal-panel",
                        style: "max-width: 420px;",
                        onclick: move |ev| ev.stop_propagation(),
                        div { class: "modal-header",
                            h3 { "Confirm Deletion" }
                        }
                        div { class: "modal-body",
                            p {
                                if kind == "images" {
                                    "Are you sure you want to delete all unpinned images and thumbnails?"
                                } else {
                                    "Are you sure you want to permanently clear all clipboard history?"
                                }
                            }
                        }
                        div { class: "modal-footer",
                            button {
                                class: "btn",
                                onclick: move |_| confirm_action.set(None),
                                "Cancel"
                            }
                            button {
                                class: "btn btn-danger",
                                onclick: move |_| {
                                    if kind == "images" {
                                        on_clear_images.call(keep_pinned);
                                    } else {
                                        on_clear_history.call(keep_pinned);
                                    }
                                    confirm_action.set(None);
                                },
                                "Confirm"
                            }
                        }
                    }
                }
            }
        }
    }
}
