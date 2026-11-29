use crate::app::MonitorStatus;
use crate::models::{
    ContentType, Folder, HistoryStats, Tag, ThemeMode, UserSettings, Workspace,
    WorkspaceDeleteAction,
};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IconKind {
    All,
    Pinned,
    Favorites,
    Snippets,
    PasteKits,
    Versions,
    Timeline,
    Rules,
    Folder,
    Statistics,
    Settings,
    Private,
    Sun,
    Moon,
    Pause,
    Power,
    Command,
}

#[component]
fn SidebarIcon(kind: IconKind) -> Element {
    rsx! {
        svg {
            "aria-hidden": "true",
            width: "16",
            height: "16",
            view_box: "0 0 16 16",
            fill: "none",
            style: "flex-shrink: 0;",
            match kind {
                IconKind::All => rsx! {
                    path { d: "M2.5 7.5L8 2.5L13.5 7.5V13.5H10V9.5H6V13.5H2.5V7.5Z", stroke: "currentColor", stroke_width: "1.4", stroke_linejoin: "round" }
                },
                IconKind::Pinned => rsx! {
                    path { d: "M5 2.5H11L10 6.5L12 8.5V10H8.5V14L8 14.5L7.5 14V10H4V8.5L6 6.5L5 2.5Z", stroke: "currentColor", stroke_width: "1.35", stroke_linejoin: "round" }
                },
                IconKind::Favorites => rsx! {
                    path { d: "M8 13.5C8 13.5 2.5 10 2.5 6C2.5 4.2 3.9 2.8 5.6 2.8C6.6 2.8 7.5 3.4 8 4.2C8.5 3.4 9.4 2.8 10.4 2.8C12.1 2.8 13.5 4.2 13.5 6C13.5 10 8 13.5 8 13.5Z", stroke: "currentColor", stroke_width: "1.4", stroke_linejoin: "round" }
                },
                IconKind::Snippets => rsx! {
                    path { d: "M5.5 4.5L2 8L5.5 11.5M10.5 4.5L14 8L10.5 11.5M9 3.5L7 12.5", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round", stroke_linejoin: "round" }
                },
                IconKind::PasteKits => rsx! {
                    rect { x: "2.5", y: "3", width: "11", height: "10", rx: "2", stroke: "currentColor", stroke_width: "1.4" }
                    path { d: "M2.5 6.5H13.5M6.5 9.5H9.5", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
                },
                IconKind::Versions => rsx! {
                    circle { cx: "4.5", cy: "4", r: "1.5", stroke: "currentColor", stroke_width: "1.4" }
                    circle { cx: "4.5", cy: "12", r: "1.5", stroke: "currentColor", stroke_width: "1.4" }
                    circle { cx: "11.5", cy: "6", r: "1.5", stroke: "currentColor", stroke_width: "1.4" }
                    path { d: "M4.5 5.5V10.5M4.5 10C7.5 10 11.5 9.5 11.5 7.5", stroke: "currentColor", stroke_width: "1.4" }
                },
                IconKind::Timeline => rsx! {
                    circle { cx: "8", cy: "8", r: "5.5", stroke: "currentColor", stroke_width: "1.4" }
                    path { d: "M8 4.8V8.2L10.5 9.5", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
                },
                IconKind::Rules => rsx! {
                    path { d: "M2.5 5H13.5M2.5 11H13.5", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
                    circle { cx: "5.5", cy: "5", r: "1.5", fill: "currentColor" }
                    circle { cx: "10.5", cy: "11", r: "1.5", fill: "currentColor" }
                },
                IconKind::Folder => rsx! {
                    path { d: "M2 4C2 3.4 2.4 3 3 3H6.5L8 4.5H13C13.6 4.5 14 4.9 14 5.5V12C14 12.6 13.6 13 13 13H3C2.4 13 2 12.6 2 12V4Z", stroke: "currentColor", stroke_width: "1.35", stroke_linejoin: "round" }
                },
                IconKind::Statistics => rsx! {
                    path { d: "M3 13V9M8 13V4M13 13V6.5", stroke: "currentColor", stroke_width: "1.6", stroke_linecap: "round" }
                },
                IconKind::Settings => rsx! {
                    circle { cx: "8", cy: "8", r: "2.2", stroke: "currentColor", stroke_width: "1.4" }
                    path { d: "M8 2V3.5M8 12.5V14M2 8H3.5M12.5 8H14M3.8 3.8L4.9 4.9M11.1 11.1L12.2 12.2M12.2 3.8L11.1 4.9M4.9 11.1L3.8 12.2", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
                },
                IconKind::Private => rsx! {
                    path { d: "M8 2L13 4V7.8C13 10.8 10.9 13.2 8 14C5.1 13.2 3 10.8 3 7.8V4L8 2Z", stroke: "currentColor", stroke_width: "1.4", stroke_linejoin: "round" }
                },
                IconKind::Sun => rsx! {
                    circle { cx: "8", cy: "8", r: "2.8", stroke: "currentColor", stroke_width: "1.4" }
                    path { d: "M8 2V3.2M8 12.8V14M2 8H3.2M12.8 8H14M3.8 3.8L4.7 4.7M11.3 11.3L12.2 12.2M12.2 3.8L11.3 4.7M4.7 11.3L3.8 12.2", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
                },
                IconKind::Moon => rsx! {
                    path { d: "M12.8 10.2A5.2 5.2 0 0 1 5.8 3.2A5.3 5.3 0 1 0 12.8 10.2Z", stroke: "currentColor", stroke_width: "1.4", stroke_linejoin: "round" }
                },
                IconKind::Pause => rsx! {
                    path { d: "M5.5 3.5V12.5M10.5 3.5V12.5", stroke: "currentColor", stroke_width: "1.6", stroke_linecap: "round" }
                },
                IconKind::Power => rsx! {
                    path { d: "M8 2.5V7.5M5 4.2A5 5 0 1 0 11 4.2", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
                },
                IconKind::Command => rsx! {
                    circle { cx: "7", cy: "7", r: "4.2", stroke: "currentColor", stroke_width: "1.4" }
                    path { d: "M10.2 10.2L13.5 13.5", stroke: "currentColor", stroke_width: "1.4", stroke_linecap: "round" }
                },
            }
        }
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
    let _ = (&on_save_settings, backend_name, &monitor_status);
    let mut ws_mgr_open = use_signal(|| false);
    let mut new_ws_name = use_signal(String::new);
    let mut new_ws_temp = use_signal(|| false);
    let mut new_ws_ret = use_signal(|| String::from("0"));
    let mut rename_ws_text = use_signal(String::new);
    let mut delete_ws_target = use_signal(|| Option::<Workspace>::None);
    let mut new_folder_name = use_signal(String::new);

    let icon_uri = format!("data:image/png;base64,{}", STANDARD.encode(ICON_128_PNG));
    let private_mode = settings.private_mode;
    let theme = settings.theme;
    let effective_dark = crate::system::theme::is_effective_dark(theme);
    let _ = ThemeMode::System;
    let active_ws_id = settings.active_workspace_id;
    let current_ws = workspaces
        .iter()
        .find(|w| w.id == active_ws_id)
        .cloned()
        .or_else(|| workspaces.first().cloned());

    if collapsed {
        return rsx! {
            aside { class: "sidebar collapsed",
                button {
                    class: "rail-icon-btn",
                    title: "Expand sidebar",
                    onclick: move |_| on_toggle_collapse.call(()),
                    "»"
                }
                button {
                    class: "rail-icon-btn",
                    title: "Command Palette (Ctrl+K)",
                    onclick: move |_| on_open_palette.call(()),
                    SidebarIcon { kind: IconKind::Command }
                }
                div { class: "rail-stem" }
                for (sec, icon_kind, label) in [
                    (NavSection::All, IconKind::All, "All Clips"),
                    (NavSection::Pinned, IconKind::Pinned, "Pinned"),
                    (NavSection::Favorites, IconKind::Favorites, "Favorites"),
                    (NavSection::Snippets, IconKind::Snippets, "Snippets"),
                    (NavSection::PasteKits, IconKind::PasteKits, "Paste Kits"),
                    (NavSection::Versions, IconKind::Versions, "Version Diffs"),
                    (NavSection::Timeline, IconKind::Timeline, "Timeline"),
                    (NavSection::Rules, IconKind::Rules, "Automation Rules"),
                ] {
                    button {
                        key: "cnav-{label}",
                        class: if active == sec { "rail-icon-btn is-accent" } else { "rail-icon-btn" },
                        title: "{label}",
                        onclick: move |_| on_select.call(sec),
                        SidebarIcon { kind: icon_kind }
                    }
                }
                div { class: "rail-stem" }
                button {
                    class: if active == NavSection::Statistics { "rail-icon-btn is-accent" } else { "rail-icon-btn" },
                    title: "Statistics",
                    onclick: move |_| on_select.call(NavSection::Statistics),
                    SidebarIcon { kind: IconKind::Statistics }
                }
                button {
                    class: if active == NavSection::Settings { "rail-icon-btn is-accent" } else { "rail-icon-btn" },
                    title: "Settings",
                    onclick: move |_| on_select.call(NavSection::Settings),
                    SidebarIcon { kind: IconKind::Settings }
                }
                div { style: "margin-top: auto; display: flex; flex-direction: column; gap: 6px; align-items: center;",
                    button {
                        class: if private_mode { "rail-icon-btn is-accent" } else { "rail-icon-btn" },
                        title: if private_mode { "Private Mode: ON" } else { "Private Mode: OFF" },
                        onclick: move |_| on_toggle_private.call(()),
                        SidebarIcon { kind: IconKind::Private }
                    }
                    button {
                        class: "rail-icon-btn",
                        title: if effective_dark { "Switch to Light Mode" } else { "Switch to Dark Mode" },
                        onclick: move |_| on_toggle_theme.call(()),
                        if effective_dark {
                            SidebarIcon { kind: IconKind::Moon }
                        } else {
                            SidebarIcon { kind: IconKind::Sun }
                        }
                    }
                    button {
                        class: "rail-icon-btn",
                        title: "Quit ClipCraft",
                        onclick: move |_| on_quit.call(()),
                        SidebarIcon { kind: IconKind::Power }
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
                    div { class: "brand-title", "ClipCraft" }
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
                div { style: "display: flex; gap: 4px; padding: 0 2px;",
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
                        style: "padding: 4px 9px; font-size: 12px;",
                        title: "Command Palette (Ctrl+K)",
                        onclick: move |_| on_open_palette.call(()),
                        SidebarIcon { kind: IconKind::Command }
                    }
                }

                div { style: "display: flex; gap: 4px; padding: 4px 2px 0;",
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 0; padding: 5px 8px; font-size: 12px;",
                        r#type: "text",
                        placeholder: "New workspace",
                        value: "{new_ws_name}",
                        oninput: move |ev| new_ws_name.set(ev.value()),
                    }
                    button {
                        class: "btn btn-primary",
                        style: "min-height: 32px; padding: 4px 10px; font-size: 12px;",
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
                        style: "background: var(--color-white); border: 1px solid var(--color-rule); border-radius: var(--radius-nav); padding: 8px; margin: 4px 2px; display: flex; flex-direction: column; gap: 6px;",
                        div { style: "display: flex; align-items: center; justify-content: space-between; font-size: 12px;",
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
                                style: "min-height: 28px; padding: 2px 24px 2px 8px; font-size: 12px;",
                                onchange: move |ev| new_ws_ret.set(ev.value()),
                                option { value: "0", selected: *new_ws_ret.read() == "0", "Global Ret." }
                                option { value: "1", selected: *new_ws_ret.read() == "1", "1 day" }
                                option { value: "7", selected: *new_ws_ret.read() == "7", "7 days" }
                                option { value: "30", selected: *new_ws_ret.read() == "30", "30 days" }
                            }
                        }

                        if let Some(ws) = current_ws.clone() {
                            div { class: "menu-divider" }
                            div { style: "font-size: 12px; color: var(--color-muted);",
                                "Selected: {ws.name}"
                            }
                            div { style: "display: flex; gap: 4px;",
                                input {
                                    class: "text-input",
                                    style: "flex: 1; min-width: 0; min-height: 30px; padding: 4px 6px; font-size: 12px;",
                                    r#type: "text",
                                    placeholder: "Rename",
                                    value: "{rename_ws_text}",
                                    oninput: move |ev| rename_ws_text.set(ev.value()),
                                }
                                button {
                                    class: "btn",
                                    style: "min-height: 30px; padding: 3px 8px; font-size: 12px;",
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
                                                style: "flex: 1; min-height: 30px; font-size: 12px; padding: 3px 6px;",
                                                onclick: move |_| on_archive_workspace.call((wid, true)),
                                                "Archive"
                                            }
                                            button {
                                                class: "btn btn-danger",
                                                style: "flex: 1; min-height: 30px; font-size: 12px; padding: 3px 6px;",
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
                            div { style: "font-size: 12px; color: var(--color-muted);", "Archived" }
                            for aws in &archived_workspaces {
                                {
                                    let aid = aws.id;
                                    rsx! {
                                        div { key: "arch-ws-{aid}", style: "display: flex; justify-content: space-between; align-items: center; font-size: 12px;",
                                            span { "{aws.name}" }
                                            button {
                                                class: "btn",
                                                style: "min-height: 26px; padding: 2px 8px; font-size: 11px;",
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

            div { class: "menu-divider" }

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
                        SidebarIcon { kind: IconKind::All }
                        "All Clips"
                    }
                    span { class: "nav-count", "{stats.total_entries}" }
                }
                button {
                    class: if active == NavSection::Pinned { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Pinned),
                    span { class: "nav-item-left",
                        SidebarIcon { kind: IconKind::Pinned }
                        "Pinned"
                    }
                    span { class: "nav-count", "{stats.pinned_count}" }
                }
                button {
                    class: if active == NavSection::Favorites { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Favorites),
                    span { class: "nav-item-left",
                        SidebarIcon { kind: IconKind::Favorites }
                        "Favorites"
                    }
                    span { class: "nav-count", "{stats.favorite_count}" }
                }
                button {
                    class: if active == NavSection::Snippets { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Snippets),
                    span { class: "nav-item-left",
                        SidebarIcon { kind: IconKind::Snippets }
                        "Snippets"
                    }
                }
                button {
                    class: if active == NavSection::PasteKits { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::PasteKits),
                    span { class: "nav-item-left",
                        SidebarIcon { kind: IconKind::PasteKits }
                        "Paste Kits"
                    }
                }
                button {
                    class: if active == NavSection::Versions { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Versions),
                    span { class: "nav-item-left",
                        SidebarIcon { kind: IconKind::Versions }
                        "Version Diffs"
                    }
                }
                button {
                    class: if active == NavSection::Timeline { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Timeline),
                    span { class: "nav-item-left",
                        SidebarIcon { kind: IconKind::Timeline }
                        "Timeline"
                    }
                }
                button {
                    class: if active == NavSection::Rules { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Rules),
                    span { class: "nav-item-left",
                        SidebarIcon { kind: IconKind::Rules }
                        "Automation Rules"
                    }
                }
            }

            div { class: "nav-section",
                div { class: "nav-label", "Folders ({folders.len()})" }
                div { style: "display: flex; gap: 4px; padding: 0 2px 4px;",
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 0; min-height: 32px; padding: 4px 8px; font-size: 12px;",
                        r#type: "text",
                        placeholder: "New folder",
                        value: "{new_folder_name}",
                        oninput: move |ev| new_folder_name.set(ev.value()),
                    }
                    button {
                        class: "btn",
                        style: "min-height: 32px; padding: 4px 9px;",
                        title: "Add folder",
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
                if !folders.is_empty() {
                    div { class: "folder-tree",
                        for f in folders {
                            {
                                let fid = f.id;
                                let is_sel = selected_folder == Some(fid);
                                rsx! {
                                    div { key: "fld-{fid}", style: "display: flex; align-items: center; gap: 2px;",
                                        button {
                                            class: if is_sel { "nav-sub-item active" } else { "nav-sub-item" },
                                            onclick: move |_| {
                                                on_select.call(NavSection::All);
                                                on_select_folder.call(if is_sel { None } else { Some(fid) });
                                            },
                                            span { class: "nav-item-left",
                                                SidebarIcon { kind: IconKind::Folder }
                                                span { style: "overflow: hidden; text-overflow: ellipsis;", "{f.name}" }
                                            }
                                        }
                                        button {
                                            class: "btn-icon",
                                            style: "min-height: 28px; padding: 2px 6px;",
                                            title: "Delete folder (keeps entries)",
                                            onclick: move |_| on_delete_folder.call(fid),
                                            "×"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if !tags.is_empty() {
                div { class: "nav-section",
                    div { class: "nav-label", "Tags" }
                    div { class: "tag-row", style: "padding: 0 6px;",
                        for t in tags {
                            {
                                let tid = t.id;
                                let is_sel = selected_tag == Some(tid);
                                rsx! {
                                    span { key: "stag-{tid}", class: "exclusion-tag", style: "padding: 2px 6px; font-size: 11.5px;",
                                        button {
                                            class: if is_sel { "chip active" } else { "chip" },
                                            style: "min-height: 24px; padding: 1px 6px; font-size: 11.5px; border: none;",
                                            onclick: move |_| {
                                                on_select.call(NavSection::All);
                                                on_select_tag.call(if is_sel { None } else { Some(tid) });
                                            },
                                            "#{t.name}"
                                        }
                                        button {
                                            class: "btn-icon",
                                            style: "min-height: 22px; padding: 0 3px; font-size: 11px;",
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

            div { class: "sidebar-footer",
                button {
                    class: if active == NavSection::Statistics { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Statistics),
                    span { class: "nav-item-left",
                        SidebarIcon { kind: IconKind::Statistics }
                        "Statistics"
                    }
                }
                button {
                    class: if active == NavSection::Settings { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select.call(NavSection::Settings),
                    span { class: "nav-item-left",
                        SidebarIcon { kind: IconKind::Settings }
                        "Settings"
                    }
                }

                button {
                    class: "toggle-row",
                    role: "switch",
                    "aria-checked": "{private_mode}",
                    onclick: move |_| on_toggle_private.call(()),
                    span { class: "toggle-row-left",
                        SidebarIcon { kind: IconKind::Private }
                        span { "Private Mode" }
                    }
                    span {
                        class: if private_mode { "switch-track is-on" } else { "switch-track" },
                        span { class: "switch-thumb" }
                    }
                }

                button {
                    class: "toggle-row",
                    role: "switch",
                    "aria-checked": if effective_dark { "true" } else { "false" },
                    onclick: move |_| on_toggle_theme.call(()),
                    span { class: "toggle-row-left",
                        if effective_dark {
                            SidebarIcon { kind: IconKind::Moon }
                            span { if theme == ThemeMode::System { "System (Dark)" } else { "Dark Mode" } }
                        } else {
                            SidebarIcon { kind: IconKind::Sun }
                            span { if theme == ThemeMode::System { "System (Light)" } else { "Light Mode" } }
                        }
                    }
                    span {
                        class: if effective_dark { "switch-track is-on" } else { "switch-track" },
                        span { class: "switch-thumb" }
                    }
                }

                div { class: "sidebar-utility-row",
                    button {
                        class: if settings.monitoring_paused { "btn is-active" } else { "btn" },
                        style: "flex: 1; min-height: 32px; font-size: 12px; padding: 4px 8px;",
                        onclick: move |_| on_toggle_pause.call(()),
                        SidebarIcon { kind: IconKind::Pause }
                        span { if settings.monitoring_paused { "Resume" } else { "Pause" } }
                    }
                    button {
                        class: "btn btn-danger",
                        style: "min-height: 32px; font-size: 12px; padding: 4px 10px;",
                        title: "Quit ClipCraft",
                        onclick: move |_| on_quit.call(()),
                        SidebarIcon { kind: IconKind::Power }
                        span { "Quit" }
                    }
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
