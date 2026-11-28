use crate::models::{PasteKit, PasteKitItem};
use dioxus::prelude::*;

#[component]
pub fn PasteKitsView(
    kits: Vec<PasteKit>,
    selected_kit_id: Option<i64>,
    selected_items: Vec<PasteKitItem>,
    active_step: usize,
    is_running: bool,
    is_paused: bool,
    on_select_kit: EventHandler<Option<i64>>,
    on_create_kit: EventHandler<(String, String, Vec<String>)>,
    on_duplicate_kit: EventHandler<i64>,
    on_delete_kit: EventHandler<i64>,
    on_add_item: EventHandler<(i64, String, String)>,
    on_update_item: EventHandler<(i64, String, String)>,
    on_move_item: EventHandler<(i64, i64, bool)>,
    on_delete_item: EventHandler<i64>,
    on_copy_content: EventHandler<String>,
    on_runner_control: EventHandler<(&'static str, usize)>,
) -> Element {
    let mut kit_name = use_signal(String::new);
    let mut kit_desc = use_signal(String::new);
    let mut kit_tags = use_signal(String::new);

    let mut item_title = use_signal(String::new);
    let mut item_content = use_signal(String::new);
    let mut edit_item_id = use_signal(|| Option::<i64>::None);

    let active_kit = selected_kit_id.and_then(|id| kits.iter().find(|k| k.id == id).cloned());
    let total_items = selected_items.len();
    let clamped_step = if total_items == 0 {
        0
    } else {
        active_step.min(total_items - 1)
    };
    let current_item = selected_items.get(clamped_step).cloned();

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Paste Kits" }
                    p { class: "editorial-subtitle", "Reusable multi-step clipboard sequences for repeatable workflows." }
                }
            }

            div { class: "settings-card", style: "margin-bottom: 18px;",
                h3 { "Create Paste Kit" }
                div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 170px;",
                        placeholder: "Kit name (e.g. Job Application)...",
                        value: "{kit_name}",
                        oninput: move |e| kit_name.set(e.value()),
                    }
                    input {
                        class: "text-input",
                        style: "flex: 1; min-width: 190px;",
                        placeholder: "Description...",
                        value: "{kit_desc}",
                        oninput: move |e| kit_desc.set(e.value()),
                    }
                    input {
                        class: "text-input",
                        style: "width: 150px;",
                        placeholder: "Tags (comma)...",
                        value: "{kit_tags}",
                        oninput: move |e| kit_tags.set(e.value()),
                    }
                    button {
                        class: "btn btn-primary",
                        onclick: move |_| {
                            let n = kit_name.read().trim().to_string();
                            if n.is_empty() {
                                return;
                            }
                            let d = kit_desc.read().clone();
                            let t: Vec<String> = kit_tags
                                .read()
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
                            on_create_kit.call((n, d, t));
                            kit_name.set(String::new());
                            kit_desc.set(String::new());
                            kit_tags.set(String::new());
                        },
                        "Create Kit"
                    }
                }
            }

            div { class: "cards-grid", style: "margin-bottom: 20px;",
                for k in &kits {
                    {
                        let kid = k.id;
                        let is_sel = selected_kit_id == Some(kid);
                        rsx! {
                            div {
                                key: "kit-{kid}",
                                class: if is_sel { "clip-card is-selected" } else { "clip-card" },
                                div { class: "card-top",
                                    strong { "{k.name}" }
                                    span { class: "type-badge badge-url", "{k.item_count} steps" }
                                }
                                if !k.description.is_empty() {
                                    div { class: "setting-desc", "{k.description}" }
                                }
                                div { class: "card-actions",
                                    button {
                                        class: "btn btn-primary",
                                        onclick: move |_| on_select_kit.call(Some(kid)),
                                        if is_sel { "Opened" } else { "Open" }
                                    }
                                    div { class: "action-group",
                                        button {
                                            class: "btn-icon",
                                            onclick: move |_| on_duplicate_kit.call(kid),
                                            "Duplicate"
                                        }
                                        button {
                                            class: "btn-icon",
                                            onclick: move |_| on_delete_kit.call(kid),
                                            "Delete"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(kit) = active_kit {
                div { class: "settings-card", style: "margin-bottom: 18px;",
                    div { class: "setting-row",
                        div {
                            h3 { "{kit.name} — Sequence Runner" }
                            div { class: "setting-desc",
                                if total_items == 0 {
                                    "Add items below to start this sequence."
                                } else if is_running {
                                    if is_paused {
                                        "Paused at step {clamped_step + 1} of {total_items}"
                                    } else {
                                        "Step {clamped_step + 1} of {total_items} ready to copy"
                                    }
                                } else {
                                    "Previewing {total_items} steps — click Start to begin."
                                }
                            }
                        }
                        div { class: "action-group",
                            if !is_running {
                                button {
                                    class: "btn btn-primary",
                                    disabled: total_items == 0,
                                    onclick: move |_| on_runner_control.call(("start", 0)),
                                    "Start Sequence"
                                }
                            } else {
                                button {
                                    class: "btn",
                                    onclick: move |_| on_runner_control.call((if is_paused { "resume" } else { "pause" }, clamped_step)),
                                    if is_paused { "Resume" } else { "Pause" }
                                }
                                button {
                                    class: "btn",
                                    disabled: clamped_step == 0,
                                    onclick: move |_| on_runner_control.call(("prev", clamped_step.saturating_sub(1))),
                                    "Prev"
                                }
                                if let Some(cur) = &current_item {
                                    {
                                        let cur_content = cur.content.clone();
                                        rsx! {
                                            button {
                                                class: "btn btn-primary",
                                                onclick: move |_| on_copy_content.call(cur_content.clone()),
                                                "Copy Step {clamped_step + 1}"
                                            }
                                        }
                                    }
                                }
                                button {
                                    class: "btn",
                                    disabled: clamped_step + 1 >= total_items,
                                    onclick: move |_| on_runner_control.call(("next", (clamped_step + 1).min(total_items.saturating_sub(1)))),
                                    "Next"
                                }
                                button {
                                    class: "btn btn-danger",
                                    onclick: move |_| on_runner_control.call(("reset", 0)),
                                    "Reset"
                                }
                            }
                        }
                    }

                    if let Some(cur) = &current_item {
                        div { class: "modal-pre", style: "margin-top: 8px;",
                            strong { "{cur.title}: " }
                            "{cur.content}"
                        }
                    }
                }

                div { class: "settings-card", style: "margin-bottom: 18px;",
                    h3 { if edit_item_id.read().is_some() { "Edit Step" } else { "Add Step to {kit.name}" } }
                    input {
                        class: "text-input",
                        placeholder: "Step label (e.g. Portfolio URL)...",
                        value: "{item_title}",
                        oninput: move |e| item_title.set(e.value()),
                    }
                    textarea {
                        class: "text-input",
                        style: "min-height: 76px; resize: vertical;",
                        placeholder: "Step content...",
                        value: "{item_content}",
                        oninput: move |e| item_content.set(e.value()),
                    }
                    div { style: "display: flex; gap: 8px;",
                        button {
                            class: "btn btn-primary",
                            onclick: move |_| {
                                let t = item_title.read().trim().to_string();
                                let c = item_content.read().clone();
                                if t.is_empty() || c.is_empty() {
                                    return;
                                }
                                let cur_edit = *edit_item_id.read();
                                if let Some(iid) = cur_edit {
                                    on_update_item.call((iid, t, c));
                                    edit_item_id.set(None);
                                } else {
                                    on_add_item.call((kit.id, t, c));
                                }
                                item_title.set(String::new());
                                item_content.set(String::new());
                            },
                            if edit_item_id.read().is_some() { "Update Step" } else { "Add Step" }
                        }
                        if edit_item_id.read().is_some() {
                            button {
                                class: "btn",
                                onclick: move |_| {
                                    edit_item_id.set(None);
                                    item_title.set(String::new());
                                    item_content.set(String::new());
                                },
                                "Cancel"
                            }
                        }
                    }
                }

                div { class: "cards-list",
                    for (idx, item) in selected_items.iter().enumerate() {
                        {
                            let iid = item.id;
                            let kit_id = item.kit_id;
                            let item_copy = item.content.clone();
                            let item_edit = item.clone();
                            let is_active = is_running && clamped_step == idx;
                            rsx! {
                                div {
                                    key: "kitem-{iid}",
                                    class: if is_active { "clip-card is-selected" } else { "clip-card" },
                                    div { class: "card-top",
                                        strong { "#{idx + 1} · {item.title}" }
                                        div { class: "action-group",
                                            button {
                                                class: "btn btn-primary",
                                                onclick: move |_| on_copy_content.call(item_copy.clone()),
                                                "Copy"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| on_move_item.call((kit_id, iid, true)),
                                                "↑"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| on_move_item.call((kit_id, iid, false)),
                                                "↓"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| {
                                                    edit_item_id.set(Some(item_edit.id));
                                                    item_title.set(item_edit.title.clone());
                                                    item_content.set(item_edit.content.clone());
                                                },
                                                "Edit"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| on_delete_item.call(iid),
                                                "Delete"
                                            }
                                        }
                                    }
                                    div { class: "card-body", "{item.content}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
