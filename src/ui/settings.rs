use crate::models::{
    AccentColor, AppExclusion, CardSize, DuplicateHandling, HistoryStats, LayoutDensity,
    SensitiveHandling, ThemeMode, UserSettings,
};
use crate::ui::format_bytes;
use crate::ui::shortcuts_ui::{KeycapList, ShortcutCaptureModal};
use dioxus::prelude::*;

fn format_update_datetime(value: Option<&str>) -> String {
    value
        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
        .map(|datetime| {
            datetime
                .with_timezone(&chrono::Local)
                .format("%d %B %Y, %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "Not checked".to_string())
}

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
    on_check_updates: EventHandler<()>,
    on_open_release: EventHandler<String>,
    checking_updates: bool,
    update_check_error: Option<String>,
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
    let mut show_release_notes = use_signal(|| false);
    let mut show_update_instructions = use_signal(|| false);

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
    let s_updates = settings.clone();

    let installed_version = env!("CARGO_PKG_VERSION");
    let latest_version = settings.update_latest_version.clone();
    let update_available = latest_version
        .as_deref()
        .and_then(|latest| crate::system::update::is_newer_version(installed_version, latest).ok())
        .unwrap_or(false);
    let update_status = if update_available {
        "A newer stable version is available"
    } else if latest_version.is_some() {
        "No newer stable version found"
    } else {
        "Not checked yet"
    };
    let last_checked = format_update_datetime(settings.update_last_checked_at.as_deref());
    let release_date = format_update_datetime(settings.update_latest_published_at.as_deref());
    let update_dismissed = latest_version
        .as_ref()
        .is_some_and(|version| settings.update_dismissed_version.as_deref() == Some(version));

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Settings & Privacy" }
                    p { class: "editorial-subtitle", "Manage updates, privacy, appearance, clipboard history, and local backups." }
                }
            }

            div { class: "settings-grid",
                div { class: "settings-card",
                    div { class: "settings-card-heading",
                        h3 { "Updates" }
                        p { class: "settings-card-description", "Manage automatic checks and review stable releases." }
                    }

                    div { class: "setting-row",
                        div {
                            div { "Automatically check for updates" }
                            div { class: "setting-desc",
                                "Check for stable versions at app startup, no more than once every 24 hours. Checks never install packages."
                            }
                        }
                        button {
                            class: "toggle-row-switch update-check-toggle",
                            role: "switch",
                            "aria-label": "Automatically check for updates",
                            "aria-checked": if settings.automatic_update_checks_enabled { "true" } else { "false" },
                            onclick: move |_| {
                                let mut next = s_updates.clone();
                                next.automatic_update_checks_enabled = !next.automatic_update_checks_enabled;
                                on_save.call(next);
                            },
                            span {
                                class: if settings.automatic_update_checks_enabled {
                                    "switch-track is-on"
                                } else {
                                    "switch-track"
                                },
                                span { class: "switch-thumb" }
                            }
                        }
                    }

                    div { class: "update-status",
                        div {
                            span { class: "update-status-label", "Installed version" }
                            span { "v{installed_version}" }
                        }
                        div {
                            span { class: "update-status-label", "Latest known version" }
                            if let Some(version) = latest_version.as_deref() {
                                span { "v{version}" }
                            } else {
                                span { "Unknown" }
                            }
                        }
                        div {
                            span { class: "update-status-label", "Last checked" }
                            span { "{last_checked}" }
                        }
                        div {
                            span { class: "update-status-label", "Update status" }
                            span { "{update_status}" }
                        }
                    }

                    if update_available && !update_dismissed {
                        div { class: "setting-desc",
                            "{settings.update_latest_title.as_deref().unwrap_or(\"Stable update available\")}"
                            if settings.update_latest_published_at.is_some() {
                                " · released {release_date}"
                            }
                        }
                        div { style: "display: flex; flex-wrap: wrap; gap: 8px;",
                            button {
                                class: "btn",
                                "aria-pressed": if *show_release_notes.read() { "true" } else { "false" },
                                onclick: move |_| {
                                    let is_visible = *show_release_notes.read();
                                    show_release_notes.set(!is_visible);
                                },
                                if *show_release_notes.read() { "Hide Release Notes" } else { "View Release Notes" }
                            }
                            button {
                                class: "btn",
                                onclick: {
                                    let version = latest_version.clone().unwrap_or_default();
                                    move |_| on_open_release.call(version.clone())
                                },
                                "Open Official Release"
                            }
                            button {
                                class: "btn",
                                "aria-pressed": if *show_update_instructions.read() { "true" } else { "false" },
                                onclick: move |_| {
                                    let is_visible = *show_update_instructions.read();
                                    show_update_instructions.set(!is_visible);
                                },
                                "Package Manager Instructions"
                            }
                            button {
                                class: "btn",
                                onclick: {
                                    let version = latest_version.clone().unwrap_or_default();
                                    let mut next = settings.clone();
                                    move |_| {
                                        next.update_dismissed_version = Some(version.clone());
                                        on_save.call(next.clone());
                                    }
                                },
                                "Dismiss"
                            }
                        }
                        if *show_release_notes.read() {
                            pre { class: "update-release-notes",
                                "{settings.update_latest_notes.as_deref().unwrap_or(\"No release notes were published.\")}"
                            }
                        }
                        if *show_update_instructions.read() {
                            div { class: "settings-subheading", "Update without automatic installation" }
                            match crate::system::update::detect_installation_source() {
                                crate::system::update::InstallationSource::OfficialRpmRepository => rsx! {
                                    div { class: "update-release-notes",
                                        strong { "Update through Fedora DNF" }
                                        pre { "sudo dnf upgrade --refresh clipcraft" }
                                        p { class: "setting-desc", "Run this command only in your terminal. ClipCraft never executes or elevates package commands." }
                                    }
                                },
                                crate::system::update::InstallationSource::OfficialAptRepository => rsx! {
                                    div { class: "update-release-notes",
                                        strong { "Update through APT" }
                                        pre { "sudo apt update\nsudo apt install --only-upgrade clipcraft" }
                                        p { class: "setting-desc", "Run these commands only in your terminal. ClipCraft never executes or elevates package commands." }
                                    }
                                },
                                crate::system::update::InstallationSource::StandaloneRpm => rsx! {
                                    div { class: "update-release-notes",
                                        p { "ClipCraft appears to be installed without the official DNF repository." }
                                        p { "Download the verified package below, verify SHA256SUMS and its detached signature using the published ClipCraft signing-key fingerprint, then run:" }
                                        pre {
                                            if let Some(name) = settings.update_rpm_asset_name.as_deref() {
                                                "sudo dnf install ./"
                                                "{name}"
                                            } else {
                                                "sudo dnf install ./clipcraft-VERSION.x86_64.rpm"
                                            }
                                        }
                                    }
                                },
                                crate::system::update::InstallationSource::StandaloneDeb => rsx! {
                                    div { class: "update-release-notes",
                                        p { "ClipCraft appears to be installed without the official APT repository." }
                                        p { "Download the verified package below, verify SHA256SUMS and its detached signature using the published ClipCraft signing-key fingerprint, then run:" }
                                        pre {
                                            if let Some(name) = settings.update_deb_asset_name.as_deref() {
                                                "sudo apt install ./"
                                                "{name}"
                                            } else {
                                                "sudo apt install ./clipcraft_VERSION_amd64.deb"
                                            }
                                        }
                                    }
                                },
                                crate::system::update::InstallationSource::Unknown => rsx! {
                                    div { class: "update-release-notes",
                                        p { "Installation source could not be determined. Choose the appropriate update method for your system." }
                                        strong { "RPM / Fedora" }
                                        pre { "sudo dnf upgrade --refresh clipcraft" }
                                        strong { "DEB / Debian or Ubuntu" }
                                        pre { "sudo apt update\nsudo apt install --only-upgrade clipcraft" }
                                    }
                                },
                            }
                            if settings.update_checksums_asset_name.is_some() {
                                div { class: "setting-desc",
                                    "Verification files: "
                                    if let Some(checksums) = settings.update_checksums_asset_name.as_deref() {
                                        span { "{checksums}" }
                                    }
                                    if let Some(signature) = settings.update_checksums_signature_asset_name.as_deref() {
                                        " and {signature}"
                                    }
                                }
                            }
                        }
                        if update_available && update_dismissed {
                            div { style: "display: flex; align-items: center; gap: 8px;",
                                span { class: "setting-desc", "This update was dismissed." }
                                button {
                                    class: "btn",
                                    onclick: {
                                        let mut next = settings.clone();
                                        move |_| {
                                            next.update_dismissed_version = None;
                                            on_save.call(next.clone());
                                        }
                                    },
                                    "View Update Again"
                                }
                            }
                        }
                    }

                    if let Some(error) = update_check_error.as_deref() {
                        p { class: "update-error", "{error}" }
                    }

                    div { class: "setting-row",
                        div { class: "setting-desc", "Manual checks work even when automatic checks are disabled." }
                        button {
                            class: "btn btn-primary",
                            disabled: checking_updates,
                            onclick: move |_| on_check_updates.call(()),
                            if checking_updates { "Checking…" } else { "Check for Updates" }
                        }
                    }
                }

                div { class: "settings-card",
                    div { class: "settings-card-heading",
                        h3 { "Privacy & Security" }
                        p { class: "settings-card-description", "Protect sensitive data and control what gets recorded." }
                    }

                    div { class: "setting-row",
                        div {
                            div { "Private Mode" }
                            div { class: "setting-desc", "Pause all clipboard recording immediately." }
                        }
                        button {
                            class: "toggle-row-switch",
                            role: "switch",
                            "aria-label": "Private Mode",
                            "aria-checked": if settings.private_mode { "true" } else { "false" },
                            onclick: move |_| {
                                let mut next = s_private.clone();
                                next.private_mode = !next.private_mode;
                                on_save.call(next);
                            },
                            span {
                                class: if settings.private_mode { "switch-track is-on" } else { "switch-track" },
                                span { class: "switch-thumb" }
                            }
                        }
                    }

                    div { class: "setting-row",
                        div {
                            div { "Terminal Paste Guard" }
                            div { class: "setting-desc", "Warn before copying multiline or risky shell commands." }
                        }
                        button {
                            class: "toggle-row-switch",
                            role: "switch",
                            "aria-label": "Terminal Paste Guard",
                            "aria-checked": if settings.paste_guard_enabled { "true" } else { "false" },
                            onclick: move |_| {
                                let mut next = s_paste_guard.clone();
                                next.paste_guard_enabled = !next.paste_guard_enabled;
                                on_save.call(next);
                            },
                            span {
                                class: if settings.paste_guard_enabled { "switch-track is-on" } else { "switch-track" },
                                span { class: "switch-thumb" }
                            }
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
                        div { class: "settings-subheading", "Excluded Applications" }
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
                    div { class: "settings-card-heading",
                        h3 { "Storage & Retention" }
                        p { class: "settings-card-description", "Choose how long history is kept and manage image storage." }
                    }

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

                    div { class: "settings-subheading", "Clear stored data" }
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
                    div { class: "settings-card-heading",
                        h3 { "Appearance & Layout" }
                        p { class: "settings-card-description", "Choose a theme and adjust how clipboard items are displayed." }
                    }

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
                    div { class: "settings-card-heading",
                        h3 { "Desktop & Shortcuts" }
                        p { class: "settings-card-description", "Set startup behavior, notifications, and keyboard controls." }
                    }

                    div { class: "setting-row",
                        div { "Launch on Startup" }
                        button {
                            class: "toggle-row-switch",
                            role: "switch",
                            "aria-label": "Launch on Startup",
                            "aria-checked": if settings.launch_on_startup { "true" } else { "false" },
                            onclick: move |_| {
                                let mut next = s_autostart.clone();
                                next.launch_on_startup = !next.launch_on_startup;
                                on_save.call(next);
                            },
                            span {
                                class: if settings.launch_on_startup { "switch-track is-on" } else { "switch-track" },
                                span { class: "switch-thumb" }
                            }
                        }
                    }

                    div { class: "setting-row",
                        div { "Start Minimized" }
                        button {
                            class: "toggle-row-switch",
                            role: "switch",
                            "aria-label": "Start Minimized",
                            "aria-checked": if settings.start_minimized { "true" } else { "false" },
                            onclick: move |_| {
                                let mut next = s_min.clone();
                                next.start_minimized = !next.start_minimized;
                                on_save.call(next);
                            },
                            span {
                                class: if settings.start_minimized { "switch-track is-on" } else { "switch-track" },
                                span { class: "switch-thumb" }
                            }
                        }
                    }

                    div { class: "setting-row",
                        div { "Run in Background" }
                        button {
                            class: "toggle-row-switch",
                            role: "switch",
                            "aria-label": "Run in Background",
                            "aria-checked": if settings.run_in_background { "true" } else { "false" },
                            onclick: move |_| {
                                let mut next = s_bg.clone();
                                next.run_in_background = !next.run_in_background;
                                on_save.call(next);
                            },
                            span {
                                class: if settings.run_in_background { "switch-track is-on" } else { "switch-track" },
                                span { class: "switch-thumb" }
                            }
                        }
                    }

                    div { class: "setting-row",
                        div { "Notifications" }
                        button {
                            class: "toggle-row-switch",
                            role: "switch",
                            "aria-label": "Notifications",
                            "aria-checked": if settings.show_notifications { "true" } else { "false" },
                            onclick: move |_| {
                                let mut next = s_notif.clone();
                                next.show_notifications = !next.show_notifications;
                                on_save.call(next);
                            },
                            span {
                                class: if settings.show_notifications { "switch-track is-on" } else { "switch-track" },
                                span { class: "switch-thumb" }
                            }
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
                    div { class: "settings-card-heading",
                        h3 { "Backups & Data" }
                        p { class: "settings-card-description", "Export workspace data or create a local database backup." }
                    }
                    div { class: "settings-subheading", "Export & Import" }
                    div { class: "settings-field-label", "Export file path" }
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

                    div { class: "settings-subheading", "Backup & Restore" }
                    div { class: "setting-desc",
                        "Backups are stored locally and never overwrite existing files."
                    }
                    div { class: "settings-field-label", "Database backup path" }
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
                        role: "dialog",
                        "aria-modal": "true",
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
