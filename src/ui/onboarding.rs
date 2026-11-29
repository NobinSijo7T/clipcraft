use crate::app::AppService;
use crate::models::{
    AccentColor, AppExclusion, DuplicateHandling, SensitiveHandling, ThemeMode, UserSettings,
};
use crate::system::diagnostics::{collect_diagnostics, ClipboardDiagnostics};
use crate::system::theme::{detect_system_dark, resolve_theme_attr};
use crate::ui::shortcuts_ui::{KeycapList, ShortcutCaptureModal};
use crate::ui::ChevronCapsule;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use dioxus::prelude::*;
use std::sync::OnceLock;

const ONBOARDING_BG_PNG: &[u8] = include_bytes!("../../assets/onboarding/background.png");
const ICON_128_PNG: &[u8] = include_bytes!("../../packaging/icons/clipcraft-128.png");

static ONBOARDING_BG_URI: OnceLock<String> = OnceLock::new();
static ONBOARDING_ICON_URI: OnceLock<String> = OnceLock::new();

fn background_data_uri() -> &'static str {
    ONBOARDING_BG_URI
        .get_or_init(|| {
            format!(
                "data:image/png;base64,{}",
                STANDARD.encode(ONBOARDING_BG_PNG)
            )
        })
        .as_str()
}

fn brand_icon_data_uri() -> &'static str {
    ONBOARDING_ICON_URI
        .get_or_init(|| format!("data:image/png;base64,{}", STANDARD.encode(ICON_128_PNG)))
        .as_str()
}

const STEP_NAMES: [&str; 9] = [
    "Welcome",
    "Features",
    "Clipboard",
    "Privacy",
    "Exclusions",
    "Retention",
    "Shortcuts",
    "Updates",
    "Theme",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ObIcon {
    Bolt,
    Layers,
    Code,
    Shield,
    Check,
    Alert,
    Lock,
    FolderOff,
    Clock,
    Keyboard,
    Sun,
    Moon,
    Monitor,
}

#[component]
fn OnboardingIcon(kind: ObIcon) -> Element {
    rsx! {
        svg {
            "aria-hidden": "true",
            width: "18",
            height: "18",
            view_box: "0 0 18 18",
            fill: "none",
            style: "flex-shrink: 0;",
            match kind {
                ObIcon::Bolt => rsx! {
                    path { d: "M10 2L4.2 10H9L8 16L13.8 8H9L10 2Z", stroke: "currentColor", stroke_width: "1.45", stroke_linejoin: "round" }
                },
                ObIcon::Layers => rsx! {
                    path { d: "M9 2.5L15.5 6L9 9.5L2.5 6L9 2.5Z", stroke: "currentColor", stroke_width: "1.45", stroke_linejoin: "round" }
                    path { d: "M2.5 9.2L9 12.7L15.5 9.2M2.5 12.4L9 15.8L15.5 12.4", stroke: "currentColor", stroke_width: "1.45", stroke_linecap: "round", stroke_linejoin: "round" }
                },
                ObIcon::Code => rsx! {
                    path { d: "M6.5 5.2L2.8 9L6.5 12.8M11.5 5.2L15.2 9L11.5 12.8M10.2 3.8L7.8 14.2", stroke: "currentColor", stroke_width: "1.45", stroke_linecap: "round", stroke_linejoin: "round" }
                },
                ObIcon::Shield => rsx! {
                    path { d: "M9 2.2L14.5 4.5V8.6C14.5 12.1 12.1 14.8 9 15.8C5.9 14.8 3.5 12.1 3.5 8.6V4.5L9 2.2Z", stroke: "currentColor", stroke_width: "1.45", stroke_linejoin: "round" }
                },
                ObIcon::Check => rsx! {
                    circle { cx: "9", cy: "9", r: "6.5", stroke: "currentColor", stroke_width: "1.45" }
                    path { d: "M6 9.2L8.1 11.3L12.2 7", stroke: "currentColor", stroke_width: "1.5", stroke_linecap: "round", stroke_linejoin: "round" }
                },
                ObIcon::Alert => rsx! {
                    circle { cx: "9", cy: "9", r: "6.5", stroke: "currentColor", stroke_width: "1.45" }
                    path { d: "M9 5.8V9.6M9 12.2H9.01", stroke: "currentColor", stroke_width: "1.6", stroke_linecap: "round" }
                },
                ObIcon::Lock => rsx! {
                    rect { x: "3.8", y: "8", width: "10.4", height: "7.5", rx: "2", stroke: "currentColor", stroke_width: "1.45" }
                    path { d: "M6 8V5.8A3 3 0 0 1 12 5.8V8", stroke: "currentColor", stroke_width: "1.45", stroke_linecap: "round" }
                },
                ObIcon::FolderOff => rsx! {
                    path { d: "M2.5 5C2.5 4.2 3.1 3.6 3.9 3.6H7.2L8.8 5.2H14.1C14.9 5.2 15.5 5.8 15.5 6.6V13.4C15.5 14.2 14.9 14.8 14.1 14.8H3.9C3.1 14.8 2.5 14.2 2.5 13.4V5Z", stroke: "currentColor", stroke_width: "1.4" }
                    path { d: "M6.8 10H11.2", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
                },
                ObIcon::Clock => rsx! {
                    circle { cx: "9", cy: "9", r: "6.5", stroke: "currentColor", stroke_width: "1.45" }
                    path { d: "M9 5.2V9.2L11.8 10.8", stroke: "currentColor", stroke_width: "1.45", stroke_linecap: "round" }
                },
                ObIcon::Keyboard => rsx! {
                    rect { x: "2.2", y: "4.5", width: "13.6", height: "9", rx: "2", stroke: "currentColor", stroke_width: "1.45" }
                    path { d: "M5 8H6.5M8.5 8H10M12 8H13M5.5 10.8H12.5", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
                },
                ObIcon::Sun => rsx! {
                    circle { cx: "9", cy: "9", r: "3.2", stroke: "currentColor", stroke_width: "1.45" }
                    path { d: "M9 2.2V3.6M9 14.4V15.8M2.2 9H3.6M14.4 9H15.8M4.2 4.2L5.2 5.2M12.8 12.8L13.8 13.8M13.8 4.2L12.8 5.2M5.2 12.8L4.2 13.8", stroke: "currentColor", stroke_width: "1.45", stroke_linecap: "round" }
                },
                ObIcon::Moon => rsx! {
                    path { d: "M14.2 11.4A5.6 5.6 0 0 1 6.6 3.8A5.8 5.8 0 1 0 14.2 11.4Z", stroke: "currentColor", stroke_width: "1.45", stroke_linejoin: "round" }
                },
                ObIcon::Monitor => rsx! {
                    rect { x: "2.4", y: "3.4", width: "13.2", height: "9.2", rx: "1.6", stroke: "currentColor", stroke_width: "1.45" }
                    path { d: "M6.2 15.2H11.8M9 12.6V15.2", stroke: "currentColor", stroke_width: "1.45", stroke_linecap: "round" }
                },
            }
        }
    }
}

fn exit_cleanly() {
    std::process::exit(0);
}

/// Interactive standalone onboarding window used by `clipcraft --onboarding` so the onboarding
/// flow can be previewed and tested cleanly in isolation from the main workspace.
#[component]
pub fn OnboardingOnlyUi() -> Element {
    let service = use_context::<AppService>();
    let initial_settings = service.get_settings();
    let initial_exclusions = service.list_exclusions();

    let svc_finish = service.clone();
    let svc_add_ex = service.clone();
    let svc_rm_ex = service.clone();
    let initial_theme = initial_settings.theme;

    let mut exclusions_sig = use_signal(|| initial_exclusions);

    use_effect(move || {
        crate::ui::configure_gtk_theme(initial_theme);
        crate::ui::configure_gtk_window_controls();
    });

    rsx! {
        style { "{crate::ui::compiled_stylesheet()}" }
        OnboardingFlow {
            initial_settings: initial_settings,
            exclusions: exclusions_sig.read().clone(),
            standalone: true,
            on_add_exclusion: move |app_name: String| {
                let _ = svc_add_ex.add_exclusion(&app_name);
                exclusions_sig.set(svc_add_ex.list_exclusions());
            },
            on_remove_exclusion: move |id: i64| {
                let _ = svc_rm_ex.remove_exclusion(id);
                exclusions_sig.set(svc_rm_ex.list_exclusions());
            },
            on_complete: move |final_settings: UserSettings| {
                let _ = svc_finish.save_settings(&final_settings);
                exit_cleanly();
            },
            on_skip: move |_| {
                exit_cleanly();
            },
        }
    }
}

fn render_welcome_step(icon_uri: &str) -> Element {
    rsx! {
        div { class: "onboarding-welcome",
            div { class: "onboarding-hero-mark",
                img {
                    class: "onboarding-hero-icon",
                    src: "{icon_uri}",
                    alt: "ClipCraft emblem",
                }
                span { class: "onboarding-jacquard-kicker", "Local Clipboard Workspace" }
            }
            h1 { class: "onboarding-hero-title", "Welcome to ClipCraft" }
            p { class: "onboarding-lead",
                "A fast, local-first clipboard workspace built for Wayland and X11 with organized workspaces, instant recall, image previews, and strong privacy controls."
            }
            div { class: "onboarding-welcome-highlights",
                div { class: "onboarding-mini-pill",
                    OnboardingIcon { kind: ObIcon::Shield }
                    span { "Offline SQLite storage" }
                }
                div { class: "onboarding-mini-pill",
                    OnboardingIcon { kind: ObIcon::Bolt }
                    span { "Quick Paste popup" }
                }
                div { class: "onboarding-mini-pill",
                    OnboardingIcon { kind: ObIcon::Lock }
                    span { "Secret exclusion rules" }
                }
            }
        }
    }
}

fn render_features_step() -> Element {
    rsx! {
        div { class: "onboarding-step-head",
            h2 { class: "onboarding-step-title", "Everything stays in flow" }
            p { class: "onboarding-lead",
                "Designed so your recent clips, snippets, and images stay one keystroke away without leaving your editor."
            }
        }
        div { class: "onboarding-step-body onboarding-feature-grid",
            div { class: "onboarding-feature-tile",
                div { class: "onboarding-tile-icon", OnboardingIcon { kind: ObIcon::Bolt } }
                h3 { class: "onboarding-tile-title", "Quick Paste & Auto-Paste" }
                p { class: "onboarding-tile-copy",
                    "Recall text, URLs, and larger image thumbnails in a compact popup and paste straight into focused windows."
                }
            }
            div { class: "onboarding-feature-tile",
                div { class: "onboarding-tile-icon", OnboardingIcon { kind: ObIcon::Layers } }
                h3 { class: "onboarding-tile-title", "Workspaces & Snippets" }
                p { class: "onboarding-tile-copy",
                    "Separate work contexts, pin priority items, and save single templates or step-by-step paste sequences."
                }
            }
            div { class: "onboarding-feature-tile",
                div { class: "onboarding-tile-icon", OnboardingIcon { kind: ObIcon::Code } }
                h3 { class: "onboarding-tile-title", "Developer Inspector & Diff" }
                p { class: "onboarding-tile-copy",
                    "Format JSON, decode Base64 or JWT claims, inspect file paths, and compare revisions side by side."
                }
            }
            div { class: "onboarding-feature-tile",
                div { class: "onboarding-tile-icon", OnboardingIcon { kind: ObIcon::Shield } }
                h3 { class: "onboarding-tile-title", "Private Mode & Paste Guard" }
                p { class: "onboarding-tile-copy",
                    "Pause capture anytime, filter password managers, and catch multiline shell commands before pasting."
                }
            }
        }
    }
}

#[component]
fn OnboardingPermissionsStep(
    mut diagnostics: Signal<ClipboardDiagnostics>,
    mut probe_result: Signal<Option<Result<String, String>>>,
) -> Element {
    let service = use_context::<AppService>();
    let svc_probe = service.clone();
    let svc_recheck = service.clone();
    let diag = diagnostics.read().clone();
    let wl = diag.wayland_display.as_deref().unwrap_or("none");
    let x11 = diag.x11_display.as_deref().unwrap_or("none");
    let socket_summary = format!("Wayland: {} / X11: {}", wl, x11);
    let session_summary = format!("{} ({})", diag.session_type, diag.desktop_env);

    rsx! {
        div { class: "onboarding-step-head",
            h2 { class: "onboarding-step-title", "Clipboard Access & Permissions" }
            p { class: "onboarding-lead",
                "Live check of your Linux display session, clipboard tools, and click-to-paste capabilities."
            }
        }
        div { class: "onboarding-step-body onboarding-perm-layout",
            div { class: "onboarding-diag-summary",
                div { class: "onboarding-diag-kv",
                    span { class: "onboarding-kv-label", "Display Session" }
                    span { class: "onboarding-kv-value", "{session_summary}" }
                }
                div { class: "onboarding-diag-kv",
                    span { class: "onboarding-kv-label", "Active Backend" }
                    span { class: "onboarding-kv-value", "{diag.backend_name}" }
                }
                div { class: "onboarding-diag-kv",
                    span { class: "onboarding-kv-label", "Display Sockets" }
                    span { class: "onboarding-kv-value", "{socket_summary}" }
                }
            }

            div { class: "onboarding-probe-list",
                for probe in diag.clipboard_tools.iter().chain(diag.paste_tools.iter()).chain(diag.integration_tools.iter()) {
                    div {
                        key: "probe-{probe.name}",
                        class: if probe.available { "onboarding-probe-row is-ok" } else { "onboarding-probe-row is-warn" },
                        div { class: "onboarding-probe-left",
                            span { class: "onboarding-probe-badge",
                                if probe.available {
                                    OnboardingIcon { kind: ObIcon::Check }
                                } else {
                                    OnboardingIcon { kind: ObIcon::Alert }
                                }
                            }
                            div {
                                div { class: "onboarding-probe-name", "{probe.name}" }
                                div { class: "onboarding-probe-role", "{probe.role}" }
                            }
                        }
                        span { class: "onboarding-probe-state",
                            if probe.available { "Detected" } else { "Not found" }
                        }
                    }
                }
            }

            div { class: "onboarding-probe-actions",
                button {
                    class: "onboarding-btn onboarding-btn-primary",
                    onclick: move |_| {
                        probe_result.set(Some(svc_probe.test_clipboard_access()));
                    },
                    "Test Clipboard Access"
                }
                button {
                    class: "onboarding-btn onboarding-btn-secondary",
                    onclick: move |_| {
                        diagnostics.set(collect_diagnostics(svc_recheck.backend_name()));
                    },
                    "Re-check Environment"
                }
                if let Some(res) = probe_result.read().as_ref() {
                    match res {
                        Ok(msg) => rsx! {
                            span { class: "onboarding-probe-feedback is-ok", "{msg}" }
                        },
                        Err(err) => rsx! {
                            span { class: "onboarding-probe-feedback is-err", "{err}" }
                        },
                    }
                }
            }
        }
    }
}

#[component]
fn OnboardingPrivacyStep(mut draft: Signal<UserSettings>) -> Element {
    let current = draft.read().clone();
    rsx! {
        div { class: "onboarding-step-head",
            h2 { class: "onboarding-step-title", "Privacy Settings" }
            p { class: "onboarding-lead",
                "Decide how ClipCraft handles tokens, duplicates, and risky terminal commands."
            }
        }
        div { class: "onboarding-step-body onboarding-panel-stack",
            div { class: "onboarding-setting-row",
                div {
                    div { class: "onboarding-setting-title", "Start in Private Mode" }
                    div { class: "onboarding-setting-desc", "Pause all clipboard recording until you toggle it off." }
                }
                button {
                    class: "toggle-row-switch",
                    role: "switch",
                    "aria-checked": if current.private_mode { "true" } else { "false" },
                    onclick: move |_| {
                        let mut next = draft.read().clone();
                        next.private_mode = !next.private_mode;
                        draft.set(next);
                    },
                    span { class: if current.private_mode { "switch-track is-on" } else { "switch-track" },
                        span { class: "switch-thumb" }
                    }
                }
            }

            div { class: "onboarding-setting-row",
                div {
                    div { class: "onboarding-setting-title", "Terminal Paste Guard" }
                    div { class: "onboarding-setting-desc", "Prompt before copying multiline scripts or destructive commands." }
                }
                button {
                    class: "toggle-row-switch",
                    role: "switch",
                    "aria-checked": if current.paste_guard_enabled { "true" } else { "false" },
                    onclick: move |_| {
                        let mut next = draft.read().clone();
                        next.paste_guard_enabled = !next.paste_guard_enabled;
                        draft.set(next);
                    },
                    span { class: if current.paste_guard_enabled { "switch-track is-on" } else { "switch-track" },
                        span { class: "switch-thumb" }
                    }
                }
            }

            div { class: "onboarding-setting-block",
                div { class: "onboarding-setting-title", "Sensitive Content Detection" }
                div { class: "onboarding-setting-desc", "Passwords, private keys, JWTs, and API tokens." }
                div { class: "onboarding-pill-group",
                    for (mode, label) in [
                        (SensitiveHandling::Ignore, "Ignore (Never store)"),
                        (SensitiveHandling::Warn, "Warn & Flag"),
                        (SensitiveHandling::Allow, "Allow"),
                    ] {
                        button {
                            key: "sens-{label}",
                            class: if current.sensitive_handling == mode {
                                "onboarding-choice-pill is-selected"
                            } else {
                                "onboarding-choice-pill"
                            },
                            onclick: move |_| {
                                let mut next = draft.read().clone();
                                next.sensitive_handling = mode;
                                draft.set(next);
                            },
                            "{label}"
                        }
                    }
                }
            }

            div { class: "onboarding-setting-block",
                div { class: "onboarding-setting-title", "Duplicate Handling" }
                div { class: "onboarding-setting-desc", "Behavior when copying identical text or images again." }
                div { class: "onboarding-pill-group",
                    for (dup, label) in [
                        (DuplicateHandling::UpdateTimestamp, "Move to Top"),
                        (DuplicateHandling::Ignore, "Ignore"),
                        (DuplicateHandling::KeepBoth, "Keep Both"),
                    ] {
                        button {
                            key: "dup-{label}",
                            class: if current.duplicate_handling == dup {
                                "onboarding-choice-pill is-selected"
                            } else {
                                "onboarding-choice-pill"
                            },
                            onclick: move |_| {
                                let mut next = draft.read().clone();
                                next.duplicate_handling = dup;
                                draft.set(next);
                            },
                            "{label}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn OnboardingExclusionsStep(
    exclusions: Vec<AppExclusion>,
    mut new_app: Signal<String>,
    on_add_exclusion: EventHandler<String>,
    on_remove_exclusion: EventHandler<i64>,
) -> Element {
    rsx! {
        div { class: "onboarding-step-head",
            h2 { class: "onboarding-step-title", "Excluded Apps" }
            p { class: "onboarding-lead",
                "Skip clipboard recording automatically whenever these apps have focus."
            }
        }
        div { class: "onboarding-step-body onboarding-panel-stack",
            div { class: "onboarding-setting-block",
                div { class: "onboarding-setting-title", "Quick Presets" }
                div { class: "onboarding-setting-desc", "Select password managers or secure tools to ignore automatically." }
                div { class: "onboarding-pill-group",
                    for preset in ["keepassxc", "1password", "bitwarden", "gnome-keyring", "bw", "pass"] {
                        {
                            let existing_id = exclusions
                                .iter()
                                .find(|e| e.app_name.eq_ignore_ascii_case(preset))
                                .map(|e| e.id);
                            let is_active = existing_id.is_some();
                            rsx! {
                                button {
                                    key: "preset-{preset}",
                                    class: if is_active { "onboarding-choice-pill is-selected" } else { "onboarding-choice-pill" },
                                    onclick: move |_| {
                                        if let Some(ex_id) = existing_id {
                                            on_remove_exclusion.call(ex_id);
                                        } else {
                                            on_add_exclusion.call(preset.to_string());
                                        }
                                    },
                                    OnboardingIcon { kind: ObIcon::FolderOff }
                                    span { "{preset}" }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "onboarding-setting-block",
                div { class: "onboarding-setting-title", "Add Custom Application" }
                div { style: "display: flex; gap: 8px; margin-top: 6px;",
                    input {
                        class: "text-input",
                        style: "flex: 1;",
                        r#type: "text",
                        placeholder: "Enter window class or app name (e.g. alacritty, seahorse)",
                        value: "{new_app}",
                        oninput: move |ev| new_app.set(ev.value()),
                        onkeydown: move |ev| {
                            if ev.key() == Key::Enter {
                                let val = new_app.read().trim().to_string();
                                if !val.is_empty() {
                                    on_add_exclusion.call(val);
                                    new_app.set(String::new());
                                }
                            }
                        },
                    }
                    button {
                        class: "onboarding-btn onboarding-btn-primary",
                        onclick: move |_| {
                            let val = new_app.read().trim().to_string();
                            if !val.is_empty() {
                                on_add_exclusion.call(val);
                                new_app.set(String::new());
                            }
                        },
                        "Add App"
                    }
                }
            }

            div { class: "onboarding-setting-block",
                div { class: "onboarding-setting-title", "Currently Excluded ({exclusions.len()})" }
                if exclusions.is_empty() {
                    div { class: "onboarding-setting-desc", "No excluded applications added yet." }
                } else {
                    div { class: "exclusion-list",
                        for ex in exclusions.iter() {
                            {
                                let ex_id = ex.id;
                                rsx! {
                                    span { class: "exclusion-tag", key: "ob-ex-{ex.id}",
                                        "{ex.app_name}"
                                        button {
                                            class: "btn-icon",
                                            style: "padding: 0 4px;",
                                            title: "Remove exclusion",
                                            onclick: move |_| on_remove_exclusion.call(ex_id),
                                            "×"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn OnboardingRetentionStep(mut draft: Signal<UserSettings>) -> Element {
    let current = draft.read().clone();
    rsx! {
        div { class: "onboarding-step-head",
            h2 { class: "onboarding-step-title", "History Retention" }
            p { class: "onboarding-lead",
                "Balance long-term recall with clean local storage. Pinned entries are always kept."
            }
        }
        div { class: "onboarding-step-body onboarding-panel-stack",
            div { class: "onboarding-setting-block",
                div { class: "onboarding-setting-title", "Retention Window" }
                div { class: "onboarding-setting-desc", "Automatically prune unpinned entries older than:" }
                div { class: "onboarding-pill-group",
                    for (days, label) in [(7u32, "7 days"), (30, "30 days"), (90, "90 days"), (0, "Forever")] {
                        button {
                            key: "ret-{days}",
                            class: if current.retention_days == days {
                                "onboarding-choice-pill is-selected"
                            } else {
                                "onboarding-choice-pill"
                            },
                            onclick: move |_| {
                                let mut next = draft.read().clone();
                                next.retention_days = days;
                                draft.set(next);
                            },
                            OnboardingIcon { kind: ObIcon::Clock }
                            span { "{label}" }
                        }
                    }
                }
            }

            div { class: "onboarding-two-col",
                div { class: "onboarding-setting-block",
                    div { class: "onboarding-setting-title", "Max History Entries" }
                    div { class: "onboarding-pill-group",
                        for count in [250usize, 500, 1000, 5000] {
                            button {
                                key: "max-{count}",
                                class: if current.max_history_items == count {
                                    "onboarding-choice-pill is-selected"
                                } else {
                                    "onboarding-choice-pill"
                                },
                                onclick: move |_| {
                                    let mut next = draft.read().clone();
                                    next.max_history_items = count;
                                    draft.set(next);
                                },
                                "{count}"
                            }
                        }
                    }
                }

                div { class: "onboarding-setting-block",
                    div { class: "onboarding-setting-title", "Max Image Storage" }
                    div { class: "onboarding-pill-group",
                        for (mb, label) in [(100u64, "100 MB"), (250, "250 MB"), (500, "500 MB"), (1024, "1 GB")] {
                            button {
                                key: "img-{mb}",
                                class: if current.max_image_storage_mb == mb {
                                    "onboarding-choice-pill is-selected"
                                } else {
                                    "onboarding-choice-pill"
                                },
                                onclick: move |_| {
                                    let mut next = draft.read().clone();
                                    next.max_image_storage_mb = mb;
                                    draft.set(next);
                                },
                                "{label}"
                            }
                        }
                    }
                }
            }

            div { class: "onboarding-setting-row",
                div {
                    div { class: "onboarding-setting-title", "Launch on Login" }
                    div { class: "onboarding-setting-desc", "Start ClipCraft automatically when your desktop session begins." }
                }
                button {
                    class: "toggle-row-switch",
                    role: "switch",
                    "aria-checked": if current.launch_on_startup { "true" } else { "false" },
                    onclick: move |_| {
                        let mut next = draft.read().clone();
                        next.launch_on_startup = !next.launch_on_startup;
                        draft.set(next);
                    },
                    span { class: if current.launch_on_startup { "switch-track is-on" } else { "switch-track" },
                        span { class: "switch-thumb" }
                    }
                }
            }
        }
    }
}

#[component]
fn OnboardingShortcutsStep(
    draft: Signal<UserSettings>,
    mut capture_target: Signal<Option<(&'static str, &'static str, String)>>,
) -> Element {
    let current = draft.read().clone();
    rsx! {
        div { class: "onboarding-step-head",
            h2 { class: "onboarding-step-title", "Keyboard Shortcuts" }
            p { class: "onboarding-lead", "Click any shortcut row below to capture a custom key combination." }
        }
        div { class: "onboarding-step-body onboarding-panel-stack",
            div { class: "shortcut-list",
                for (key_id, title, binding) in [
                    ("global", "Open ClipCraft", current.global_shortcut.clone()),
                    ("popup", "Quick Clipboard Popup", current.popup_shortcut.clone()),
                    ("palette", "Command Palette", current.palette_shortcut.clone()),
                    ("private", "Toggle Private Mode", current.private_shortcut.clone()),
                    ("pause", "Pause Monitoring", current.pause_shortcut.clone()),
                ] {
                    button {
                        key: "ob-sc-{key_id}",
                        class: "shortcut-row onboarding-shortcut-row",
                        onclick: move |_| {
                            capture_target.set(Some((key_id, title, binding.clone())));
                        },
                        span { style: "display: inline-flex; align-items: center; gap: 10px;",
                            OnboardingIcon { kind: ObIcon::Keyboard }
                            span { "{title}" }
                        }
                        KeycapList { binding: binding.clone() }
                    }
                }
            }
            div { class: "onboarding-setting-desc",
                "On GNOME sessions, ClipCraft automatically registers custom media-key bindings when saved. On Sway, Hyprland, or i3, bind `clipcraft --popup` in your compositor config."
            }
        }
    }
}

#[component]
fn OnboardingUpdatesStep(mut draft: Signal<UserSettings>) -> Element {
    let current = draft.read().clone();
    rsx! {
        div { class: "onboarding-step-head",
            h2 { class: "onboarding-step-title", "Keep ClipCraft up to date" }
            p { class: "onboarding-lead",
                "Choose whether ClipCraft should automatically check for new versions. You can change this preference anytime in Settings."
            }
        }
        div { class: "onboarding-step-body onboarding-panel-stack",
            div { class: "onboarding-update-choice-grid",
                button {
                    class: if current.automatic_update_checks_enabled {
                        "onboarding-update-choice is-selected"
                    } else {
                        "onboarding-update-choice"
                    },
                    "aria-pressed": if current.automatic_update_checks_enabled { "true" } else { "false" },
                    onclick: move |_| {
                        let mut next = draft.read().clone();
                        next.automatic_update_checks_enabled = true;
                        draft.set(next);
                    },
                    div { class: "onboarding-update-choice-title",
                        OnboardingIcon { kind: ObIcon::Check }
                        span { "Enable automatic update checks" }
                    }
                    p { class: "onboarding-setting-desc",
                        "ClipCraft will check at app startup, no more than once every 24 hours, and notify you when a stable update is available."
                    }
                }
                button {
                    class: if !current.automatic_update_checks_enabled {
                        "onboarding-update-choice is-selected"
                    } else {
                        "onboarding-update-choice"
                    },
                    "aria-pressed": if !current.automatic_update_checks_enabled { "true" } else { "false" },
                    onclick: move |_| {
                        let mut next = draft.read().clone();
                        next.automatic_update_checks_enabled = false;
                        draft.set(next);
                    },
                    div { class: "onboarding-update-choice-title",
                        OnboardingIcon { kind: ObIcon::Lock }
                        span { "Disable automatic update checks" }
                    }
                    p { class: "onboarding-setting-desc",
                        "ClipCraft will make no automatic update-check requests. You can still check manually anytime from Settings."
                    }
                }
            }
            p { class: "onboarding-update-privacy-note",
                "Automatic checks retrieve public release information from GitHub at most once every 24 hours. They never send clipboard data and never download or install packages."
            }
        }
    }
}

#[component]
fn OnboardingThemeStep(mut draft: Signal<UserSettings>) -> Element {
    let service = use_context::<AppService>();
    let current = draft.read().clone();
    let system_dark_resolved = detect_system_dark();
    let system_desc = match system_dark_resolved {
        Some(true) => "Follows desktop preference (currently Dark)",
        Some(false) => "Follows desktop preference (currently Light)",
        None => "Follows desktop color scheme automatically",
    };

    rsx! {
        div { class: "onboarding-step-head",
            h2 { class: "onboarding-step-title", "Choose Your Theme" }
            p { class: "onboarding-lead",
                "Preview Light, Dark, or System styling live over your backdrop before entering ClipCraft."
            }
        }
        div { class: "onboarding-step-body onboarding-panel-stack",
            div { class: "onboarding-theme-grid",
                for (mode, title, desc, icon_kind, swatch_class) in [
                    (
                        ThemeMode::Light,
                        "Light",
                        "Ivory daylight paper and crisp charcoal ink",
                        ObIcon::Sun,
                        "onboarding-theme-swatch is-light",
                    ),
                    (
                        ThemeMode::Dark,
                        "Dark",
                        "Deep slate contrast with luminous text",
                        ObIcon::Moon,
                        "onboarding-theme-swatch is-dark",
                    ),
                    (
                        ThemeMode::System,
                        "System",
                        system_desc,
                        ObIcon::Monitor,
                        "onboarding-theme-swatch is-system",
                    ),
                ] {
                    {
                        let svc_t = service.clone();
                        rsx! {
                            button {
                                key: "theme-card-{title}",
                                class: if current.theme == mode {
                                    "onboarding-theme-card is-selected"
                                } else {
                                    "onboarding-theme-card"
                                },
                                onclick: move |_| {
                                    let mut next = draft.read().clone();
                                    next.theme = mode;
                                    let _ = svc_t.save_settings(&next);
                                    crate::ui::configure_gtk_theme(next.theme);
                                    draft.set(next);
                                },
                                div { class: "{swatch_class}",
                                    div { class: "onboarding-swatch-bar" }
                                    div { class: "onboarding-swatch-lines",
                                        span {}
                                        span {}
                                    }
                                }
                                div { class: "onboarding-theme-meta",
                                    div { class: "onboarding-theme-name-row",
                                        OnboardingIcon { kind: icon_kind }
                                        span { class: "onboarding-theme-name", "{title}" }
                                    }
                                    p { class: "onboarding-setting-desc", "{desc}" }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "onboarding-setting-block",
                div { class: "onboarding-setting-title", "Accent Tone" }
                div { class: "onboarding-pill-group",
                    for (acc, label) in [
                        (AccentColor::Blue, "Product Sky"),
                        (AccentColor::Yellow, "Warm Slate"),
                        (AccentColor::Green, "Mint Horizon"),
                        (AccentColor::Peach, "Soft Stone"),
                    ] {
                        {
                            let svc_a = service.clone();
                            rsx! {
                                button {
                                    key: "ob-acc-{label}",
                                    class: if current.accent_color == acc {
                                        "onboarding-choice-pill is-selected"
                                    } else {
                                        "onboarding-choice-pill"
                                    },
                                    onclick: move |_| {
                                        let mut next = draft.read().clone();
                                        next.accent_color = acc;
                                        let _ = svc_a.save_settings(&next);
                                        draft.set(next);
                                    },
                                    "{label}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn OnboardingTopBar(
    icon_uri: String,
    current_step: usize,
    standalone: bool,
    on_select_step: EventHandler<usize>,
    on_skip: EventHandler<()>,
) -> Element {
    rsx! {
        header { class: "onboarding-topbar",
            div { class: "onboarding-brand",
                img {
                    class: "onboarding-brand-mark",
                    src: "{icon_uri}",
                    alt: "ClipCraft",
                }
                span { class: "onboarding-brand-title", "ClipCraft" }
                if standalone {
                    span { class: "onboarding-preview-tag", "Preview Mode" }
                }
            }

            nav { class: "onboarding-stepper",
                for (idx, name) in STEP_NAMES.iter().enumerate() {
                    {
                        let pill_class = if idx == current_step {
                            "onboarding-step-pill is-active"
                        } else if idx < current_step {
                            "onboarding-step-pill is-done"
                        } else {
                            "onboarding-step-pill"
                        };
                        rsx! {
                            button {
                                key: "step-pill-{idx}",
                                class: "{pill_class}",
                                onclick: move |_| on_select_step.call(idx),
                                span { class: "onboarding-step-num", "{idx + 1}" }
                                span { class: "onboarding-step-label", "{name}" }
                            }
                        }
                    }
                }
            }

            button {
                class: "onboarding-btn onboarding-btn-ghost",
                onclick: move |_| on_skip.call(()),
                if standalone { "Close" } else { "Skip Setup" }
            }
        }
    }
}

fn navigate_step(
    mut step: Signal<usize>,
    mut is_forward: Signal<bool>,
    mut anim_seq: Signal<u64>,
    target: usize,
) {
    let cur = *step.read();
    let clamped = target.min(STEP_NAMES.len() - 1);
    if clamped == cur {
        return;
    }
    is_forward.set(clamped > cur);
    let next_seq = *anim_seq.read() + 1;
    anim_seq.set(next_seq);
    step.set(clamped);
}

#[component]
pub fn OnboardingFlow(
    initial_settings: UserSettings,
    exclusions: Vec<AppExclusion>,
    standalone: bool,
    on_add_exclusion: EventHandler<String>,
    on_remove_exclusion: EventHandler<i64>,
    on_complete: EventHandler<UserSettings>,
    on_skip: EventHandler<()>,
) -> Element {
    let service = use_context::<AppService>();
    let step = use_signal(|| 0usize);
    let is_forward = use_signal(|| true);
    let anim_seq = use_signal(|| 0u64);
    let mut draft = use_signal(|| initial_settings.clone());
    let new_app = use_signal(String::new);
    let diagnostics = use_signal(|| collect_diagnostics(service.backend_name()));
    let probe_result = use_signal(|| Option::<Result<String, String>>::None);
    let mut capture_target = use_signal(|| Option::<(&'static str, &'static str, String)>::None);

    let bg_style = format!("background-image: url('{}');", background_data_uri());
    let icon_uri = brand_icon_data_uri();

    let current_step = *step.read();
    let total_steps = STEP_NAMES.len();
    let progress_ratio = format!("{:.4}", (current_step + 1) as f32 / total_steps as f32);
    let current_settings = draft.read().clone();
    let theme_attr = resolve_theme_attr(current_settings.theme);
    let accent_attr = current_settings.accent_color.as_str();

    let anim_class = if *is_forward.read() {
        "onboarding-step-panel is-forward"
    } else {
        "onboarding-step-panel is-backward"
    };
    let current_anim_seq = *anim_seq.read();

    rsx! {
        div {
            class: "onboarding-shell",
            "data-theme": "{theme_attr}",
            "data-accent": "{accent_attr}",
            onkeydown: move |ev| {
                if capture_target.read().is_some() {
                    return;
                }
                match ev.key() {
                    Key::ArrowRight => {
                        let cur = *step.read();
                        if cur + 1 < STEP_NAMES.len() {
                            navigate_step(step, is_forward, anim_seq, cur + 1);
                        }
                    }
                    Key::ArrowLeft => {
                        let cur = *step.read();
                        if cur > 0 {
                            navigate_step(step, is_forward, anim_seq, cur - 1);
                        }
                    }
                    _ => {}
                }
            },

            div { class: "onboarding-bg", style: "{bg_style}", "aria-hidden": "true" }
            div { class: "onboarding-scrim", "aria-hidden": "true" }

            div { class: "onboarding-stage",
                OnboardingTopBar {
                    icon_uri: icon_uri.to_string(),
                    current_step: current_step,
                    standalone: standalone,
                    on_select_step: move |idx| navigate_step(step, is_forward, anim_seq, idx),
                    on_skip: on_skip,
                }

                div { class: "onboarding-progress-track", "aria-hidden": "true",
                    div {
                        class: "onboarding-progress-fill",
                        style: "transform: scaleX({progress_ratio});",
                    }
                }

                main { class: "onboarding-card",
                    for seq in [current_anim_seq] {
                        div {
                            key: "stage-{current_step}-{seq}",
                            class: "{anim_class}",

                            if current_step == 0 {
                                {render_welcome_step(icon_uri)}
                            } else if current_step == 1 {
                                {render_features_step()}
                            } else if current_step == 2 {
                                OnboardingPermissionsStep {
                                    diagnostics: diagnostics,
                                    probe_result: probe_result,
                                }
                            } else if current_step == 3 {
                                OnboardingPrivacyStep { draft: draft }
                            } else if current_step == 4 {
                                OnboardingExclusionsStep {
                                    exclusions: exclusions.clone(),
                                    new_app: new_app,
                                    on_add_exclusion: on_add_exclusion,
                                    on_remove_exclusion: on_remove_exclusion,
                                }
                            } else if current_step == 5 {
                                OnboardingRetentionStep { draft: draft }
                            } else if current_step == 6 {
                                OnboardingShortcutsStep {
                                    draft: draft,
                                    capture_target: capture_target,
                                }
                            } else if current_step == 7 {
                                OnboardingUpdatesStep { draft: draft }
                            } else {
                                OnboardingThemeStep { draft: draft }
                            }
                        }
                    }

                    footer { class: "onboarding-footer",
                        div { class: "onboarding-footer-meta",
                            span { class: "onboarding-step-counter",
                                "Step {current_step + 1} of {total_steps}"
                            }
                        }
                        div { class: "onboarding-footer-actions",
                            if current_step > 0 {
                                button {
                                    class: "onboarding-btn onboarding-btn-secondary",
                                    onclick: move |_| navigate_step(step, is_forward, anim_seq, current_step - 1),
                                    "Back"
                                }
                            }
                            if current_step + 1 < total_steps {
                                button {
                                    class: "onboarding-btn onboarding-btn-primary",
                                    onclick: move |_| navigate_step(step, is_forward, anim_seq, current_step + 1),
                                    span { "Continue" }
                                    ChevronCapsule {}
                                }
                            } else {
                                button {
                                    class: "onboarding-btn onboarding-btn-primary",
                                    onclick: move |_| {
                                        let mut final_settings = draft.read().clone();
                                        final_settings.onboarding_completed = true;
                                        on_complete.call(final_settings);
                                    },
                                    span { if standalone { "Save & Close Preview" } else { "Finish Setup" } }
                                    ChevronCapsule {}
                                }
                            }
                        }
                    }
                }
            }

            if let Some((key_id, title, initial_binding)) = capture_target.read().clone() {
                ShortcutCaptureModal {
                    label: title.to_string(),
                    initial_binding: initial_binding,
                    on_apply: move |new_binding: String| {
                        let mut next = draft.read().clone();
                        match key_id {
                            "global" => next.global_shortcut = new_binding,
                            "popup" => next.popup_shortcut = new_binding,
                            "palette" => next.palette_shortcut = new_binding,
                            "private" => next.private_shortcut = new_binding,
                            "pause" => next.pause_shortcut = new_binding,
                            _ => {}
                        }
                        draft.set(next);
                    },
                    on_close: move |_| capture_target.set(None),
                }
            }
        }
    }
}
