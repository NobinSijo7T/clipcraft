use crate::app::MonitorStatus;
use crate::models::{ContentType, Folder, HistoryStats, Tag, ThemeMode, UserSettings};
use crate::ui::shortcuts_ui::{KeycapList, ShortcutCaptureModal};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use dioxus::prelude::*;

const ICON_128_PNG: &[u8] = include_bytes!("../../packaging/icons/clipcraft-128.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    All,
    Pinned,
    Favorites,
    Snippets,
    Statistics,
    Settings,
}

impl NavSection {
    pub fn content_filter(&self) -> Option<ContentType> {
        let _ = self;
        None
    }
}

#[component]
pub fn Sidebar(
    active: NavSection,
    stats: HistoryStats,
    settings: UserSettings,
    folders: Vec<Folder>,
    tags: Vec<Tag>,
    selected_folder: Option<i64>,
    selected_tag: Option<i64>,
    backend_name: &'static str,
    monitor_status: MonitorStatus,
    on_select: EventHandler<NavSection>,
    on_select_folder: EventHandler<Option<i64>>,
    on_create_folder: EventHandler<String>,
    on_delete_folder: EventHandler<i64>,
    on_select_tag: EventHandler<Option<i64>>,
    on_delete_tag: EventHandler<i64>,
    on_toggle_private: EventHandler<()>,
    on_toggle_pause: EventHandler<()>,
    on_toggle_theme: EventHandler<()>,
    on_save_settings: EventHandler<UserSettings>,
    on_quit: EventHandler<()>,
) -> Element {
    let mut menu_open = use_signal(|| false);
    let mut new_folder_name = use_signal(String::new);
    let mut capture_open = use_signal(|| false);
    let icon_uri = format!("data:image/png;base64,{}", STANDARD.encode(ICON_128_PNG));

    let private_mode = settings.private_mode;
    let theme = settings.theme;
    let s_shortcut = settings.clone();
    let s_autostart = settings.clone();
    let s_notif = settings.clone();

    let status_label = match monitor_status {
        MonitorStatus::Active => "Monitoring",
        MonitorStatus::Paused => "Paused",
        MonitorStatus::PrivateMode => "Private Mode",
        MonitorStatus::Error(_) => "Clipboard Error",
    };

    rsx! {
        aside { class: "sidebar",
            div { class: "brand",
                img {
                    class: "brand-mark",
                    src: "{icon_uri}",
                    alt: "ClipCraft",
                }
                div {
                    div { class: "brand-title", "ClipCraft" }
                    div { class: "brand-sub", "{status_label} · {backend_name}" }
                }
            }

            div { class: "nav-section",
                div { class: "nav-label", "Library" }
                button {
                    class: if active == NavSection::All && selected_folder.is_none() && selected_tag.is_none() { "nav-item active" } else { "nav-item" },
                    onclick: move |_| {
                        on_select_folder.call(None);
                        on_select_tag.call(None);
                        on_select.call(NavSection::All);
                    },
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--accent-blue);" }
                        "All Clips"
                    }
                    span { class: "nav-count", "{stats.total_entries}" }
                }
                button {
                    class: if active == NavSection::Pinned { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Pinned),
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--accent-yellow);" }
                        "Pinned"
                    }
                    span { class: "nav-count", "{stats.pinned_count}" }
                }
                button {
                    class: if active == NavSection::Favorites { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Favorites),
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--accent-peach);" }
                        "Favorites"
                    }
                    span { class: "nav-count", "{stats.favorite_count}" }
                }
                button {
                    class: if active == NavSection::Snippets { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Snippets),
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--accent-green);" }
                        "Snippets"
                    }
                }
            }

            div { class: "nav-section",
                div { class: "nav-label", "Folders" }
                div { style: "display: flex; gap: 4px; padding: 0 4px 4px;",
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 0; padding: 5px 8px; font-size: 12px;",
                        r#type: "text",
                        placeholder: "New folder...",
                        value: "{new_folder_name}",
                        oninput: move |ev| new_folder_name.set(ev.value()),
                    }
                    button {
                        class: "btn",
                        style: "padding: 4px 8px;",
                        onclick: move |_| {
                            let val = new_folder_name.read().trim().to_string();
                            if !val.is_empty() {
                                on_create_folder.call(val);
                                new_folder_name.set(String::new());
                            }
                        },
                        "+"
                    }
                }
                for f in folders {
                    {
                        let fid = f.id;
                        let is_sel = selected_folder == Some(fid);
                        rsx! {
                            div { key: "fld-{fid}", style: "display: flex; align-items: center; gap: 2px;",
                                button {
                                    class: if is_sel { "nav-item active" } else { "nav-item" },
                                    style: "flex: 1;",
                                    onclick: move |_| {
                                        on_select.call(NavSection::All);
                                        on_select_folder.call(if is_sel { None } else { Some(fid) });
                                    },
                                    span { class: "nav-item-left",
                                        span { class: "nav-dot", style: "background: {f.color};" }
                                        "{f.name}"
                                    }
                                }
                                button {
                                    class: "btn-icon",
                                    title: "Delete folder (keeps entries)",
                                    onclick: move |_| on_delete_folder.call(fid),
                                    "×"
                                }
                            }
                        }
                    }
                }
            }

            if !tags.is_empty() {
                div { class: "nav-section",
                    div { class: "nav-label", "Tags" }
                    div { class: "tag-row", style: "padding: 0 8px;",
                        for t in tags {
                            {
                                let tid = t.id;
                                let is_sel = selected_tag == Some(tid);
                                rsx! {
                                    span { key: "stag-{tid}", class: "exclusion-tag", style: "padding: 2px 6px; font-size: 11px;",
                                        button {
                                            class: if is_sel { "chip active" } else { "chip" },
                                            style: "padding: 1px 6px; font-size: 11px; border: none;",
                                            onclick: move |_| {
                                                on_select.call(NavSection::All);
                                                on_select_tag.call(if is_sel { None } else { Some(tid) });
                                            },
                                            "#{t.name}"
                                        }
                                        button {
                                            class: "btn-icon",
                                            style: "padding: 0 3px; font-size: 11px;",
                                            title: "Delete tag",
                                            onclick: move |_| on_delete_tag.call(tid),
                                            "×"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "nav-section",
                div { class: "nav-label", "Insights & Setup" }
                button {
                    class: if active == NavSection::Statistics { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Statistics),
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--accent-blue);" }
                        "Statistics"
                    }
                }
                button {
                    class: if active == NavSection::Settings { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Settings),
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--text-secondary);" }
                        "Settings & Privacy"
                    }
                }
            }

            div { class: "sidebar-footer",
                if *menu_open.read() {
                    div { class: "settings-menu-popover",
                        div { class: "menu-header",
                            span { "Quick Settings" }
                            button {
                                class: "btn-icon",
                                onclick: move |_| menu_open.set(false),
                                "×"
                            }
                        }

                        div { class: "menu-field",
                            span { class: "menu-field-label", "Key Binding (Click to set)" }
                            button {
                                class: "menu-action-btn",
                                onclick: move |_| capture_open.set(true),
                                span { "Open ClipCraft" }
                                KeycapList { binding: settings.global_shortcut.clone() }
                            }
                        }

                        button {
                            class: "menu-action-btn",
                            onclick: move |_| on_toggle_pause.call(()),
                            span { "Pause Monitoring" }
                            span { if settings.monitoring_paused { "Paused" } else { "Active" } }
                        }

                        button {
                            class: "menu-action-btn",
                            onclick: move |_| {
                                let mut next = s_autostart.clone();
                                next.launch_on_startup = !next.launch_on_startup;
                                on_save_settings.call(next);
                            },
                            span { "Launch on Startup" }
                            span { if settings.launch_on_startup { "On" } else { "Off" } }
                        }

                        button {
                            class: "menu-action-btn",
                            onclick: move |_| {
                                let mut next = s_notif.clone();
                                next.show_notifications = !next.show_notifications;
                                on_save_settings.call(next);
                            },
                            span { "Notifications" }
                            span { if settings.show_notifications { "On" } else { "Off" } }
                        }

                        button {
                            class: "menu-action-btn",
                            onclick: move |_| {
                                on_select.call(NavSection::Settings);
                                menu_open.set(false);
                            },
                            span { "All Settings & Privacy" }
                            span { "→" }
                        }

                        div { class: "menu-divider" }

                        button {
                            class: "menu-quit-btn",
                            onclick: move |_| on_quit.call(()),
                            "Quit ClipCraft"
                        }
                    }
                }

                button {
                    class: "pill-toggle",
                    onclick: move |_| {
                        let next_open = !*menu_open.read();
                        menu_open.set(next_open);
                    },
                    span { "Settings Menu" }
                    span { if *menu_open.read() { "▾" } else { "▴" } }
                }
                button {
                    class: if private_mode { "pill-toggle private-on" } else { "pill-toggle" },
                    onclick: move |_| on_toggle_private.call(()),
                    span { if private_mode { "Private Mode: ON" } else { "Private Mode: OFF" } }
                    span { if private_mode { "Paused" } else { "Active" } }
                }
                button {
                    class: "pill-toggle",
                    onclick: move |_| on_toggle_theme.call(()),
                    span { "Appearance" }
                    span { if theme == ThemeMode::Light { "Light" } else { "Dark" } }
                }
            }

            if *capture_open.read() {
                ShortcutCaptureModal {
                    label: "Open ClipCraft".to_string(),
                    initial_binding: settings.global_shortcut.clone(),
                    on_apply: move |new_binding: String| {
                        let mut next = s_shortcut.clone();
                        next.global_shortcut = new_binding;
                        on_save_settings.call(next);
                    },
                    on_close: move |_| capture_open.set(false),
                }
            }
        }
    }
}
