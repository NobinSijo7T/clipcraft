use crate::app::MonitorStatus;
use crate::models::{
    ContentType, Folder, HistoryStats, Tag, ThemeMode, UserSettings, Workspace,
    WorkspaceDeleteAction,
};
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
    PasteKits,
    Versions,
    Timeline,
    Rules,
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
    collapsed: bool,
    stats: HistoryStats,
    settings: UserSettings,
    workspaces: Vec<Workspace>,
    archived_workspaces: Vec<Workspace>,
    folders: Vec<Folder>,
    tags: Vec<Tag>,
    selected_folder: Option<i64>,
    selected_tag: Option<i64>,
    backend_name: &'static str,
    monitor_status: MonitorStatus,
    on_toggle_collapse: EventHandler<()>,
    on_select: EventHandler<NavSection>,
    on_switch_workspace: EventHandler<i64>,
    on_create_workspace: EventHandler<(String, bool, Option<u32>)>,
    on_rename_workspace: EventHandler<(i64, String)>,
    on_archive_workspace: EventHandler<(i64, bool)>,
    on_delete_workspace: EventHandler<(i64, WorkspaceDeleteAction)>,
    on_select_folder: EventHandler<Option<i64>>,
    on_create_folder: EventHandler<String>,
    on_delete_folder: EventHandler<i64>,
    on_select_tag: EventHandler<Option<i64>>,
    on_delete_tag: EventHandler<i64>,
    on_open_palette: EventHandler<()>,
    on_toggle_private: EventHandler<()>,
    on_toggle_pause: EventHandler<()>,
    on_toggle_theme: EventHandler<()>,
    on_save_settings: EventHandler<UserSettings>,
    on_quit: EventHandler<()>,
) -> Element {
    let mut menu_open = use_signal(|| false);
    let mut ws_mgr_open = use_signal(|| false);
    let mut new_ws_name = use_signal(String::new);
    let mut new_ws_temp = use_signal(|| false);
    let mut new_ws_ret = use_signal(|| String::from("0"));
    let mut rename_ws_text = use_signal(String::new);
    let mut delete_ws_target = use_signal(|| Option::<Workspace>::None);

    let mut new_folder_name = use_signal(String::new);
    let mut capture_open = use_signal(|| false);
    let icon_uri = format!("data:image/png;base64,{}", STANDARD.encode(ICON_128_PNG));

    let private_mode = settings.private_mode;
    let theme = settings.theme;
    let active_ws_id = settings.active_workspace_id;
    let current_ws = workspaces
        .iter()
        .find(|w| w.id == active_ws_id)
        .cloned()
        .or_else(|| workspaces.first().cloned());

    let s_shortcut = settings.clone();
    let s_autostart = settings.clone();
    let s_notif = settings.clone();

    let status_label = match monitor_status {
        MonitorStatus::Active => "Monitoring",
        MonitorStatus::Paused => "Paused",
        MonitorStatus::PrivateMode => "Private Mode",
        MonitorStatus::Error(_) => "Clipboard Error",
    };

    if collapsed {
        return rsx! {
            aside { class: "sidebar collapsed",
                button {
                    class: "btn-icon",
                    style: "font-size: 16px; width: 38px; height: 34px;",
                    title: "Expand sidebar",
                    onclick: move |_| on_toggle_collapse.call(()),
                    "»"
                }
                button {
                    class: "btn",
                    style: "padding: 5px 7px; font-size: 11px;",
                    title: "Command Palette (Ctrl+K)",
                    onclick: move |_| on_open_palette.call(()),
                    "⌘K"
                }
                div { class: "menu-divider", style: "width: 100%;" }
                for (sec, label, dot) in [
                    (NavSection::All, "All Clips", "var(--accent-blue)"),
                    (NavSection::Pinned, "Pinned", "var(--accent-yellow)"),
                    (NavSection::Favorites, "Favorites", "var(--accent-peach)"),
                    (NavSection::Snippets, "Snippets", "var(--accent-green)"),
                    (NavSection::PasteKits, "Paste Kits", "var(--accent-blue)"),
                    (NavSection::Versions, "Version Diffs", "var(--accent-yellow)"),
                    (NavSection::Timeline, "Timeline", "var(--accent-blue)"),
                    (NavSection::Rules, "Automation Rules", "var(--accent-peach)"),
                    (NavSection::Statistics, "Statistics", "var(--accent-blue)"),
                    (NavSection::Settings, "Settings & Privacy", "var(--text-secondary)"),
                ] {
                    button {
                        key: "cnav-{label}",
                        class: if active == sec { "nav-item active" } else { "nav-item" },
                        style: "justify-content: center; padding: 9px 0;",
                        title: "{label}",
                        onclick: move |_| on_select.call(sec),
                        span { class: "nav-dot", style: "background: {dot}; width: 10px; height: 10px;" }
                    }
                }
                div { style: "margin-top: auto; display: flex; flex-direction: column; gap: 6px; width: 100%; align-items: center;",
                    button {
                        class: if private_mode { "pill-toggle private-on" } else { "pill-toggle" },
                        style: "justify-content: center; width: 38px; padding: 7px 0;",
                        title: if private_mode { "Private Mode: ON" } else { "Private Mode: OFF" },
                        onclick: move |_| on_toggle_private.call(()),
                        if private_mode { "P*" } else { "P" }
                    }
                    button {
                        class: "pill-toggle",
                        style: "justify-content: center; width: 38px; padding: 7px 0;",
                        title: "Toggle Theme",
                        onclick: move |_| on_toggle_theme.call(()),
                        if theme == ThemeMode::Light { "L" } else { "D" }
                    }
                }
            }
        };
    }

    rsx! {
        aside { class: "sidebar",
            div { class: "brand",
                div { class: "brand-left",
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
                button {
                    class: "btn-icon",
                    style: "font-size: 16px; padding: 4px 8px;",
                    title: "Collapse sidebar",
                    onclick: move |_| on_toggle_collapse.call(()),
                    "«"
                }
            }

            div { class: "nav-section",
                div { style: "display: flex; justify-content: space-between; align-items: center; padding-right: 4px;",
                    div { class: "nav-label", "Workspace" }
                    button {
                        class: "btn-icon",
                        title: "Manage Workspaces",
                        onclick: move |_| {
                            let next = !*ws_mgr_open.read();
                            ws_mgr_open.set(next);
                        },
                        if *ws_mgr_open.read() { "Done" } else { "Manage" }
                    }
                }
                div { style: "display: flex; gap: 4px; padding: 0 4px;",
                    select {
                        class: "select-pill",
                        style: "flex: 1; min-width: 0;",
                        onchange: move |ev| {
                            if let Ok(wid) = ev.value().parse::<i64>() {
                                on_switch_workspace.call(wid);
                            }
                        },
                        for ws in &workspaces {
                            option {
                                value: "{ws.id}",
                                selected: ws.id == active_ws_id,
                                if ws.is_temporary { "{ws.name} (Temp)" } else { "{ws.name}" }
                            }
                        }
                    }
                    button {
                        class: "btn",
                        style: "padding: 4px 8px; font-size: 11px;",
                        title: "Command Palette (Ctrl+K)",
                        onclick: move |_| on_open_palette.call(()),
                        "⌘K"
                    }
                }

                div { style: "display: flex; gap: 4px; padding: 4px 4px 0;",
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 0; padding: 5px 8px; font-size: 12px;",
                        r#type: "text",
                        placeholder: "New workspace...",
                        value: "{new_ws_name}",
                        oninput: move |ev| new_ws_name.set(ev.value()),
                    }
                    button {
                        class: "btn btn-primary",
                        style: "padding: 4px 9px; font-size: 11.5px;",
                        title: "Add Workspace",
                        onclick: move |_| {
                            let name = new_ws_name.read().trim().to_string();
                            if !name.is_empty() {
                                let temp = *new_ws_temp.read();
                                let ret = new_ws_ret.read().parse::<u32>().ok().filter(|&d| d > 0);
                                on_create_workspace.call((name, temp, ret));
                                new_ws_name.set(String::new());
                                new_ws_temp.set(false);
                            }
                        },
                        "Add"
                    }
                }

                if *ws_mgr_open.read() {
                    div {
                        style: "background: var(--bg-app); border: 1px solid var(--border); border-radius: 10px; padding: 8px; margin: 4px; display: flex; flex-direction: column; gap: 6px;",
                        div { style: "display: flex; align-items: center; justify-content: space-between; font-size: 11px;",
                            label { style: "display: flex; align-items: center; gap: 4px; cursor: pointer;",
                                input {
                                    r#type: "checkbox",
                                    checked: *new_ws_temp.read(),
                                    onchange: move |ev| new_ws_temp.set(ev.checked()),
                                }
                                "Temporary (new)"
                            }
                            select {
                                class: "select-pill",
                                style: "padding: 2px 6px; font-size: 11px;",
                                onchange: move |ev| new_ws_ret.set(ev.value()),
                                option { value: "0", selected: *new_ws_ret.read() == "0", "Global Ret." }
                                option { value: "1", selected: *new_ws_ret.read() == "1", "1 day" }
                                option { value: "7", selected: *new_ws_ret.read() == "7", "7 days" }
                                option { value: "30", selected: *new_ws_ret.read() == "30", "30 days" }
                            }
                        }

                        if let Some(ws) = current_ws.clone() {
                            div { class: "menu-divider" }
                            div { style: "font-size: 11px; color: var(--text-secondary);",
                                "Selected: {ws.name}"
                            }
                            div { style: "display: flex; gap: 4px;",
                                input {
                                    class: "text-input",
                                    style: "flex: 1; min-width: 0; padding: 4px 6px; font-size: 11px;",
                                    r#type: "text",
                                    placeholder: "Rename...",
                                    value: "{rename_ws_text}",
                                    oninput: move |ev| rename_ws_text.set(ev.value()),
                                }
                                button {
                                    class: "btn",
                                    style: "padding: 3px 6px; font-size: 11px;",
                                    onclick: move |_| {
                                        let r = rename_ws_text.read().trim().to_string();
                                        if !r.is_empty() {
                                            on_rename_workspace.call((ws.id, r));
                                            rename_ws_text.set(String::new());
                                        }
                                    },
                                    "Rename"
                                }
                            }
                            if !ws.is_default {
                                {
                                    let ws_del = ws.clone();
                                    let wid = ws.id;
                                    rsx! {
                                        div { style: "display: flex; gap: 4px;",
                                            button {
                                                class: "btn",
                                                style: "flex: 1; font-size: 11px; padding: 3px 6px;",
                                                onclick: move |_| on_archive_workspace.call((wid, true)),
                                                "Archive"
                                            }
                                            button {
                                                class: "btn btn-danger",
                                                style: "flex: 1; font-size: 11px; padding: 3px 6px;",
                                                onclick: move |_| delete_ws_target.set(Some(ws_del.clone())),
                                                "Delete"
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if !archived_workspaces.is_empty() {
                            div { class: "menu-divider" }
                            div { style: "font-size: 11px; color: var(--text-secondary);", "Archived" }
                            for aws in &archived_workspaces {
                                {
                                    let aid = aws.id;
                                    rsx! {
                                        div { key: "arch-ws-{aid}", style: "display: flex; justify-content: space-between; align-items: center; font-size: 11px;",
                                            span { "{aws.name}" }
                                            button {
                                                class: "btn",
                                                style: "padding: 2px 6px; font-size: 10px;",
                                                onclick: move |_| on_archive_workspace.call((aid, false)),
                                                "Restore"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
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
                button {
                    class: if active == NavSection::PasteKits { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::PasteKits),
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--accent-blue);" }
                        "Paste Kits"
                    }
                }
                button {
                    class: if active == NavSection::Versions { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Versions),
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--accent-yellow);" }
                        "Version Diffs"
                    }
                }
                button {
                    class: if active == NavSection::Timeline { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Timeline),
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--accent-blue);" }
                        "Timeline"
                    }
                }
                button {
                    class: if active == NavSection::Rules { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Rules),
                    span { class: "nav-item-left",
                        span { class: "nav-dot", style: "background: var(--accent-peach);" }
                        "Automation Rules"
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

            if let Some(ws_del) = delete_ws_target.read().clone() {
                div {
                    class: "modal-backdrop",
                    onclick: move |_| delete_ws_target.set(None),
                    div {
                        class: "modal-panel",
                        style: "max-width: 460px;",
                        onclick: move |ev| ev.stop_propagation(),
                        div { class: "modal-header",
                            h3 { "Delete Workspace \"{ws_del.name}\"" }
                        }
                        div { class: "modal-body",
                            p {
                                "Choose how to handle existing clipboard entries in this workspace:"
                            }
                        }
                        div { class: "modal-footer", style: "flex-wrap: wrap; gap: 8px;",
                            button {
                                class: "btn",
                                onclick: move |_| delete_ws_target.set(None),
                                "Cancel"
                            }
                            button {
                                class: "btn",
                                onclick: move |_| {
                                    on_delete_workspace.call((ws_del.id, WorkspaceDeleteAction::ArchiveWorkspace));
                                    delete_ws_target.set(None);
                                },
                                "Archive Instead"
                            }
                            button {
                                class: "btn btn-primary",
                                onclick: move |_| {
                                    on_delete_workspace.call((ws_del.id, WorkspaceDeleteAction::MoveToDefault));
                                    delete_ws_target.set(None);
                                },
                                "Move Entries to Default"
                            }
                            button {
                                class: "btn btn-danger",
                                onclick: move |_| {
                                    on_delete_workspace.call((ws_del.id, WorkspaceDeleteAction::DeleteEntries));
                                    delete_ws_target.set(None);
                                },
                                "Delete Workspace & Entries"
                            }
                        }
                    }
                }
            }
        }
    }
}
