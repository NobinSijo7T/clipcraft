use crate::models::{ClipboardEntry, PasteKit, Snippet, Workspace};
use dioxus::prelude::*;

#[derive(Clone)]
enum PaletteItem {
    SwitchWorkspace(i64),
    OpenPasteKit(i64),
    RunCommand(&'static str),
    ExpandSnippet(String),
    CopyEntry(i64),
}

#[component]
pub fn CommandPaletteModal(
    entries: Vec<ClipboardEntry>,
    workspaces: Vec<Workspace>,
    kits: Vec<PasteKit>,
    snippets: Vec<Snippet>,
    private_mode: bool,
    monitoring_paused: bool,
    on_close: EventHandler<()>,
    on_copy_entry: EventHandler<i64>,
    on_copy_text: EventHandler<String>,
    on_switch_workspace: EventHandler<i64>,
    on_open_kit: EventHandler<i64>,
    on_command: EventHandler<&'static str>,
) -> Element {
    let mut query = use_signal(String::new);
    let mut selected_idx = use_signal(|| 0usize);

    let q_lower = query.read().trim().to_lowercase();
    let mut items: Vec<(String, String, PaletteItem)> = Vec::new();

    let cmds: [(&str, &str, &str); 7] = [
        (
            "private",
            if private_mode {
                "Disable Private Mode"
            } else {
                "Enable Private Mode"
            },
            "Ctrl+Shift+P",
        ),
        (
            "pause",
            if monitoring_paused {
                "Resume Monitoring"
            } else {
                "Pause Monitoring"
            },
            "Ctrl+Shift+M",
        ),
        ("timeline", "Open Clipboard Timeline", "View"),
        ("snippets", "Open Snippets & Sequences", "Library"),
        ("versions", "Open Version History", "Versions"),
        ("rules", "Open Automation Rules", "Rules"),
        ("settings", "Open Settings & Privacy", "Prefs"),
    ];

    for (cmd_id, title, badge) in cmds {
        if q_lower.is_empty() || title.to_lowercase().contains(&q_lower) {
            items.push((
                title.to_string(),
                badge.to_string(),
                PaletteItem::RunCommand(cmd_id),
            ));
        }
    }

    for ws in &workspaces {
        let label = format!("Workspace: {}", ws.name);
        if q_lower.is_empty() || label.to_lowercase().contains(&q_lower) {
            items.push((
                label,
                "Switch".to_string(),
                PaletteItem::SwitchWorkspace(ws.id),
            ));
        }
    }

    for kit in &kits {
        let label = format!("Sequence: {}", kit.name);
        if q_lower.is_empty() || label.to_lowercase().contains(&q_lower) {
            items.push((
                label,
                format!("{} steps", kit.item_count),
                PaletteItem::OpenPasteKit(kit.id),
            ));
        }
    }

    for snip in &snippets {
        let label = if snip.abbreviation.is_empty() {
            format!("Snippet: {}", snip.name)
        } else {
            format!("{} — Snippet: {}", snip.abbreviation, snip.name)
        };
        if q_lower.is_empty()
            || label.to_lowercase().contains(&q_lower)
            || (!snip.abbreviation.is_empty()
                && snip.abbreviation.to_lowercase().contains(&q_lower))
        {
            items.push((
                label,
                "Expand".to_string(),
                PaletteItem::ExpandSnippet(snip.content.clone()),
            ));
        }
    }

    for e in entries.iter().take(12) {
        if q_lower.is_empty() || e.preview_text.to_lowercase().contains(&q_lower) {
            items.push((
                e.preview_text.clone(),
                e.content_type.label().to_string(),
                PaletteItem::CopyEntry(e.id),
            ));
        }
    }

    let count = items.len();
    let clamped = if count == 0 {
        0
    } else {
        (*selected_idx.read()).min(count - 1)
    };
    let exec_items = items.clone();

    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| on_close.call(()),
            div {
                class: "modal-panel",
                role: "dialog",
                "aria-modal": "true",
                style: "max-width: 580px;",
                onclick: move |ev| ev.stop_propagation(),
                onkeydown: move |ev| {
                    match ev.key() {
                        Key::ArrowDown if count > 0 => {
                            selected_idx.set((clamped + 1).min(count - 1));
                        }
                        Key::ArrowUp => {
                            selected_idx.set(clamped.saturating_sub(1));
                        }
                        Key::Enter => {
                            if let Some((_, _, item)) = exec_items.get(clamped) {
                                match item {
                                    PaletteItem::CopyEntry(id) => on_copy_entry.call(*id),
                                    PaletteItem::ExpandSnippet(txt) => on_copy_text.call(txt.clone()),
                                    PaletteItem::SwitchWorkspace(id) => on_switch_workspace.call(*id),
                                    PaletteItem::OpenPasteKit(id) => on_open_kit.call(*id),
                                    PaletteItem::RunCommand(cmd) => on_command.call(cmd),
                                }
                                on_close.call(());
                            }
                        }
                        Key::Escape => on_close.call(()),
                        _ => {}
                    }
                },

                div { class: "modal-header",
                    input {
                        class: "search-input",
                        style: "font-size: 15px;",
                        r#type: "text",
                        autofocus: true,
                        placeholder: "Type a command, workspace, snippet, or clip...",
                        value: "{query}",
                        onmounted: move |ev| async move {
                            let _ = ev.set_focus(true).await;
                        },
                        oninput: move |e| {
                            query.set(e.value());
                            selected_idx.set(0);
                        },
                    }
                    button {
                        class: "btn-icon",
                        onclick: move |_| on_close.call(()),
                        "Esc"
                    }
                }

                div { class: "modal-body", style: "padding: 12px; max-height: 360px;",
                    if items.is_empty() {
                        div { class: "empty-state", style: "padding: 24px;", "No matching commands or clips." }
                    } else {
                        div { class: "popup-list",
                            for (idx, (title, badge, item)) in items.into_iter().enumerate() {
                                {
                                    let is_sel = idx == clamped;
                                    rsx! {
                                        div {
                                            key: "pal-{idx}",
                                            class: if is_sel { "popup-item selected" } else { "popup-item" },
                                            onclick: move |_| {
                                                match &item {
                                                    PaletteItem::CopyEntry(id) => on_copy_entry.call(*id),
                                                    PaletteItem::ExpandSnippet(txt) => on_copy_text.call(txt.clone()),
                                                    PaletteItem::SwitchWorkspace(id) => on_switch_workspace.call(*id),
                                                    PaletteItem::OpenPasteKit(id) => on_open_kit.call(*id),
                                                    PaletteItem::RunCommand(cmd) => on_command.call(cmd),
                                                }
                                                on_close.call(());
                                            },
                                            span { class: "popup-item-text", "{title}" }
                                            span { class: "code-lang-pill", "{badge}" }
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
