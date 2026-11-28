use crate::models::{Folder, Snippet};
use dioxus::prelude::*;

pub type SnippetCreatePayload = (String, String, Option<i64>, Vec<String>, String);
pub type SnippetUpdatePayload = (i64, String, String, Option<i64>, Vec<String>, String);

#[component]
pub fn SnippetsView(
    snippets: Vec<Snippet>,
    folders: Vec<Folder>,
    on_copy: EventHandler<String>,
    on_create: EventHandler<SnippetCreatePayload>,
    on_update: EventHandler<SnippetUpdatePayload>,
    on_delete: EventHandler<i64>,
) -> Element {
    let mut name = use_signal(String::new);
    let mut abbreviation = use_signal(String::new);
    let mut content = use_signal(String::new);
    let mut tags_input = use_signal(String::new);
    let mut selected_folder = use_signal(|| Option::<i64>::None);
    let mut editing_id = use_signal(|| Option::<i64>::None);

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Snippets & Templates" }
                    p { class: "editorial-subtitle", "Reusable local text templates & abbreviations (searchable via Ctrl+K) for one-click copying." }
                }
            }

            div { class: "settings-card", style: "margin-bottom: 20px;",
                h3 { if editing_id.read().is_some() { "Edit Snippet" } else { "New Snippet" } }
                div { style: "display: flex; gap: 10px; flex-wrap: wrap;",
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 160px;",
                        r#type: "text",
                        placeholder: "Snippet title...",
                        value: "{name}",
                        oninput: move |ev| name.set(ev.value()),
                    }
                    input {
                        class: "text-input",
                        style: "width: 140px;",
                        r#type: "text",
                        placeholder: "Abbr (e.g. ;sig)",
                        value: "{abbreviation}",
                        oninput: move |ev| abbreviation.set(ev.value()),
                    }
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 140px;",
                        r#type: "text",
                        placeholder: "Tags (comma separated)...",
                        value: "{tags_input}",
                        oninput: move |ev| tags_input.set(ev.value()),
                    }
                    select {
                        class: "select-pill",
                        onchange: move |ev| {
                            let fid = ev.value().parse::<i64>().ok();
                            selected_folder.set(fid);
                        },
                        option { value: "", "No Folder" }
                        for f in &folders {
                            option {
                                value: "{f.id}",
                                selected: *selected_folder.read() == Some(f.id),
                                "{f.name}"
                            }
                        }
                    }
                }
                textarea {
                    class: "text-input",
                    style: "min-height: 90px; resize: vertical; font-family: inherit;",
                    placeholder: "Snippet content...",
                    value: "{content}",
                    oninput: move |ev| content.set(ev.value()),
                }
                div { style: "display: flex; gap: 8px;",
                    button {
                        class: "btn btn-primary",
                        onclick: move |_| {
                            let n = name.read().trim().to_string();
                            let c = content.read().clone();
                            let abbr = abbreviation.read().trim().to_string();
                            if n.is_empty() || c.trim().is_empty() {
                                return;
                            }
                            let tags: Vec<String> = tags_input
                                .read()
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
                            let fid = *selected_folder.read();
                            let current_edit = *editing_id.read();
                            if let Some(eid) = current_edit {
                                on_update.call((eid, n, c, fid, tags, abbr));
                                editing_id.set(None);
                            } else {
                                on_create.call((n, c, fid, tags, abbr));
                            }
                            name.set(String::new());
                            abbreviation.set(String::new());
                            content.set(String::new());
                            tags_input.set(String::new());
                            selected_folder.set(None);
                        },
                        if editing_id.read().is_some() { "Update Snippet" } else { "Save Snippet" }
                    }
                    if editing_id.read().is_some() {
                        button {
                            class: "btn",
                            onclick: move |_| {
                                editing_id.set(None);
                                name.set(String::new());
                                abbreviation.set(String::new());
                                content.set(String::new());
                                tags_input.set(String::new());
                            },
                            "Cancel"
                        }
                    }
                }
            }

            if snippets.is_empty() {
                div { class: "empty-state",
                    h3 { "No snippets yet" }
                    p { "Create reusable templates above for commands, greetings, or boilerplate." }
                }
            } else {
                div { class: "cards-grid",
                    for s in snippets {
                        {
                            let s_copy = s.content.clone();
                            let s_edit = s.clone();
                            let sid = s.id;
                            rsx! {
                                div { class: "clip-card", key: "snip-{sid}",
                                    div { class: "card-top",
                                        div { style: "display: flex; align-items: center; gap: 6px; flex-wrap: wrap;",
                                            strong { "{s.name}" }
                                            if !s.abbreviation.is_empty() {
                                                span { class: "code-lang-pill", "{s.abbreviation}" }
                                            }
                                        }
                                        span { class: "type-badge badge-text", "Snippet" }
                                    }
                                    div { class: "card-body", "{s.content}" }
                                    if !s.tags.is_empty() {
                                        div { class: "tag-row",
                                            for t in &s.tags {
                                                span { class: "tag-pill", "#{t}" }
                                            }
                                        }
                                    }
                                    div { class: "card-actions",
                                        button {
                                            class: "btn btn-primary",
                                            onclick: move |_| on_copy.call(s_copy.clone()),
                                            "Copy"
                                        }
                                        div { class: "action-group",
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| {
                                                    editing_id.set(Some(s_edit.id));
                                                    name.set(s_edit.name.clone());
                                                    abbreviation.set(s_edit.abbreviation.clone());
                                                    content.set(s_edit.content.clone());
                                                    tags_input.set(s_edit.tags.join(", "));
                                                    selected_folder.set(s_edit.folder_id);
                                                },
                                                "Edit"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| on_delete.call(sid),
                                                "Delete"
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
}
