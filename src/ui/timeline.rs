use crate::models::{ClipboardEntry, ContentType, Workspace};
use chrono::{Datelike, Local, Utc};
use dioxus::prelude::*;

#[component]
pub fn TimelineView(
    entries: Vec<ClipboardEntry>,
    has_more: bool,
    workspaces: Vec<Workspace>,
    active_workspace_id: i64,
    on_switch_workspace: EventHandler<i64>,
    on_copy: EventHandler<i64>,
    on_pin: EventHandler<i64>,
    on_preview: EventHandler<ClipboardEntry>,
    on_load_more: EventHandler<()>,
) -> Element {
    let mut type_filter = use_signal(|| Option::<ContentType>::None);
    let mut date_jump = use_signal(String::new);

    let today_local = Utc::now().with_timezone(&Local).date_naive();
    let filtered: Vec<ClipboardEntry> = entries
        .into_iter()
        .filter(|e| match *type_filter.read() {
            Some(ct) => e.content_type == ct,
            None => true,
        })
        .collect();

    let mut day_labels: Vec<String> = Vec::new();
    let mut day_groups: Vec<(String, Vec<ClipboardEntry>)> = Vec::new();

    for e in filtered {
        let local_dt = e.updated_at.with_timezone(&Local);
        let date = local_dt.date_naive();
        let day_label = if date == today_local {
            "Today".to_string()
        } else if date.num_days_from_ce() + 1 == today_local.num_days_from_ce() {
            "Yesterday".to_string()
        } else {
            local_dt.format("%b %d, %Y").to_string()
        };
        if !day_labels.contains(&day_label) {
            day_labels.push(day_label.clone());
        }
        let jump = date_jump.read().clone();
        if !jump.is_empty() && jump != day_label {
            continue;
        }
        if let Some(last) = day_groups.last_mut() {
            if last.0 == day_label {
                last.1.push(e);
                continue;
            }
        }
        day_groups.push((day_label, vec![e]));
    }

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Clipboard Timeline" }
                    p { class: "editorial-subtitle", "Chronological history grouped by date and time." }
                }
                div { style: "display: flex; gap: 8px; flex-wrap: wrap; align-items: center;",
                    select {
                        class: "select-pill",
                        onchange: move |ev| {
                            if let Ok(wid) = ev.value().parse::<i64>() {
                                on_switch_workspace.call(wid);
                            }
                        },
                        for ws in &workspaces {
                            option {
                                value: "{ws.id}",
                                selected: ws.id == active_workspace_id,
                                "WS: {ws.name}"
                            }
                        }
                    }
                    select {
                        class: "select-pill",
                        onchange: move |ev| date_jump.set(ev.value()),
                        option { value: "", selected: date_jump.read().is_empty(), "All Dates" }
                        for dl in &day_labels {
                            option { value: "{dl}", selected: *date_jump.read() == *dl, "{dl}" }
                        }
                    }
                }
            }

            div { class: "filter-chips", style: "margin-bottom: 16px;",
                button {
                    class: if type_filter.read().is_none() { "chip active" } else { "chip" },
                    onclick: move |_| type_filter.set(None),
                    "All"
                }
                for (ct, label) in [
                    (ContentType::Text, "Text"),
                    (ContentType::Url, "Links"),
                    (ContentType::Image, "Images"),
                    (ContentType::File, "Files"),
                ] {
                    button {
                        class: if *type_filter.read() == Some(ct) { "chip active" } else { "chip" },
                        onclick: move |_| type_filter.set(Some(ct)),
                        "{label}"
                    }
                }
            }

            if day_groups.is_empty() {
                div { class: "empty-state",
                    h3 { "No timeline entries match this filter" }
                    p { "Copy items or switch workspace above to browse chronological clips." }
                }
            } else {
                for (day_title, day_entries) in day_groups {
                    div { key: "day-{day_title}", style: "margin-bottom: 22px;",
                        div { class: "section-heading", "{day_title} ({day_entries.len()})" }
                        div { class: "cards-list",
                            for e in day_entries {
                                {
                                    let eid = e.id;
                                    let e_prev = e.clone();
                                    let hm = e.updated_at.with_timezone(&Local).format("%H:%M").to_string();
                                    rsx! {
                                        div { class: "clip-card", key: "tl-{eid}",
                                            div { class: "card-top",
                                                div { style: "display: flex; align-items: center; gap: 8px;",
                                                    span { class: "code-lang-pill", "{hm}" }
                                                    span { class: "type-badge", "{e.content_type.label()}" }
                                                    if e.expires_at.is_some() {
                                                        span { class: "sensitive-badge", "Expiring" }
                                                    }
                                                }
                                                div { class: "action-group",
                                                    button {
                                                        class: "btn btn-primary",
                                                        onclick: move |_| on_copy.call(eid),
                                                        "Copy"
                                                    }
                                                    button {
                                                        class: if e.is_pinned { "btn-icon is-active" } else { "btn-icon" },
                                                        onclick: move |_| on_pin.call(eid),
                                                        if e.is_pinned { "Pinned" } else { "Pin" }
                                                    }
                                                    button {
                                                        class: "btn-icon",
                                                        onclick: move |_| on_preview.call(e_prev.clone()),
                                                        "View"
                                                    }
                                                }
                                            }
                                            div { class: "card-body", "{e.preview_text}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if has_more {
                    div { class: "load-more-wrap",
                        button {
                            class: "btn",
                            onclick: move |_| on_load_more.call(()),
                            "Load Older Clips"
                        }
                    }
                }
            }
        }
    }
}
