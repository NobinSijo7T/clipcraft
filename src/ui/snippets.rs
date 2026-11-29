use crate::app::AppService;
use crate::models::{Folder, PasteKit, PasteKitItem, Snippet};
use dioxus::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum LibraryFilter {
    All,
    Templates,
    Sequences,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ComposerKind {
    Single,
    Sequence,
}

#[derive(Clone, PartialEq)]
enum ComposerMode {
    Closed,
    Create(ComposerKind),
    EditSnippet(i64),
    EditSequenceMeta(i64),
}

fn parse_tags_csv(input: &str) -> Vec<String> {
    input
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[component]
pub fn SnippetsView(
    revision: u64,
    active_workspace_id: i64,
    selected_folder_id: Option<i64>,
    folders: Vec<Folder>,
    opened_sequence_id: Option<i64>,
    on_select_sequence: EventHandler<Option<i64>>,
    on_changed: EventHandler<u64>,
    on_toast: EventHandler<String>,
) -> Element {
    let service = use_context::<AppService>();
    let _rev = revision;

    // Library filter/search state
    let mut search_query = use_signal(String::new);
    let mut type_filter = use_signal(|| LibraryFilter::All);

    // Unified create/edit modal state
    let mut composer_mode = use_signal(|| ComposerMode::Closed);
    let mut form_name = use_signal(String::new);
    let mut form_abbr = use_signal(String::new);
    let mut form_content = use_signal(String::new);
    let mut form_desc = use_signal(String::new);
    let mut form_tags = use_signal(String::new);
    let mut form_folder = use_signal(|| Option::<i64>::None);
    let mut form_steps = use_signal(|| {
        vec![
            (String::new(), String::new()),
            (String::new(), String::new()),
        ]
    });
    let mut form_error = use_signal(|| Option::<String>::None);

    // Focused sequence step runner & inline step editor state
    let mut active_step_idx = use_signal(|| 0usize);
    let mut sequence_completed = use_signal(|| false);
    let mut step_form_open = use_signal(|| false);
    let mut editing_step_id = use_signal(|| Option::<i64>::None);
    let mut step_title = use_signal(String::new);
    let mut step_content = use_signal(String::new);

    let all_snippets = service.list_snippets(selected_folder_id, None);
    let all_kits = service.list_paste_kits(Some(active_workspace_id));

    // Preload step items for sequences so cards preview step names cleanly
    let mut kit_items_map: HashMap<i64, Vec<PasteKitItem>> = HashMap::new();
    for kit in &all_kits {
        kit_items_map.insert(kit.id, service.get_paste_kit_items(kit.id));
    }

    let opened_kit: Option<PasteKit> =
        opened_sequence_id.and_then(|id| all_kits.iter().find(|k| k.id == id).cloned());

    let mut open_create_modal = move |kind: ComposerKind| {
        form_name.set(String::new());
        form_abbr.set(String::new());
        form_content.set(String::new());
        form_desc.set(String::new());
        form_tags.set(String::new());
        form_folder.set(selected_folder_id);
        form_steps.set(vec![
            (String::new(), String::new()),
            (String::new(), String::new()),
        ]);
        form_error.set(None);
        composer_mode.set(ComposerMode::Create(kind));
    };

    let mut open_edit_snippet = move |snip: &Snippet| {
        form_name.set(snip.name.clone());
        form_abbr.set(snip.abbreviation.clone());
        form_content.set(snip.content.clone());
        form_desc.set(String::new());
        form_tags.set(snip.tags.join(", "));
        form_folder.set(snip.folder_id);
        form_error.set(None);
        composer_mode.set(ComposerMode::EditSnippet(snip.id));
    };

    let mut open_edit_sequence = move |kit: &PasteKit| {
        form_name.set(kit.name.clone());
        form_desc.set(kit.description.clone());
        form_tags.set(kit.tags.join(", "));
        form_error.set(None);
        composer_mode.set(ComposerMode::EditSequenceMeta(kit.id));
    };

    // Focused Sequence Detail View
    if let Some(kit) = opened_kit {
        let items = kit_items_map.get(&kit.id).cloned().unwrap_or_default();
        let total = items.len();
        let clamped_step = if total == 0 {
            0
        } else {
            (*active_step_idx.read()).min(total - 1)
        };
        let is_done = *sequence_completed.read() && total > 0;
        let current_step = items.get(clamped_step).cloned();
        let progress_pct = if total == 0 {
            0.0
        } else if is_done {
            100.0
        } else {
            ((clamped_step as f64 + 1.0) / total as f64) * 100.0
        };

        let kit_for_edit = kit.clone();
        let svc_dup = service.clone();
        let svc_del = service.clone();
        let svc_copy_next = service.clone();
        let svc_step_save = service.clone();
        let svc_step_copy = service.clone();
        let svc_step_move = service.clone();
        let svc_step_del = service.clone();

        return rsx! {
            div { class: "workspace snippets-page",
                div { class: "seq-detail-topbar",
                    button {
                        class: "btn btn-ghost btn-sm",
                        onclick: move |_| {
                            on_select_sequence.call(None);
                            active_step_idx.set(0);
                            sequence_completed.set(false);
                            step_form_open.set(false);
                            editing_step_id.set(None);
                        },
                        "← Back to Snippets"
                    }
                    div { class: "seq-detail-actions",
                        button {
                            class: "btn btn-sm",
                            onclick: move |_| open_edit_sequence(&kit_for_edit),
                            "Edit Info"
                        }
                        button {
                            class: "btn btn-sm",
                            onclick: move |_| {
                                match svc_dup.duplicate_paste_kit(kit.id) {
                                    Ok(new_id) => {
                                        on_select_sequence.call(Some(new_id));
                                        active_step_idx.set(0);
                                        sequence_completed.set(false);
                                        on_changed.call(svc_dup.revision());
                                        on_toast.call("Sequence duplicated".to_string());
                                    }
                                    Err(e) => on_toast.call(e),
                                }
                            },
                            "Duplicate"
                        }
                        button {
                            class: "btn btn-danger btn-sm",
                            onclick: move |_| {
                                if svc_del.delete_paste_kit(kit.id).is_ok() {
                                    on_select_sequence.call(None);
                                    on_changed.call(svc_del.revision());
                                    on_toast.call("Sequence deleted".to_string());
                                }
                            },
                            "Delete"
                        }
                    }
                }

                div { class: "editorial-header",
                    div {
                        div { class: "seq-title-row",
                            h1 { class: "editorial-title", "{kit.name}" }
                            span { class: "type-badge badge-url", "{total} steps" }
                        }
                        if !kit.description.is_empty() {
                            p { class: "editorial-subtitle", "{kit.description}" }
                        }
                        if !kit.tags.is_empty() {
                            div { class: "tag-row", style: "margin-top: 8px;",
                                for t in &kit.tags {
                                    span { class: "tag-pill", "#{t}" }
                                }
                            }
                        }
                    }
                }

                // Guided Copy & Next bar
                div { class: "panel-card seq-runner-card",
                    if total == 0 {
                        div { class: "seq-runner-empty",
                            strong { "This sequence has no steps yet" }
                            p { class: "setting-desc",
                                "Add steps below (like email, portfolio link, and bio). Once added, click “Copy Step 1 & Next” to move through them smoothly."
                            }
                        }
                    } else {
                        div { class: "seq-progress-head",
                            span { class: "seq-progress-label",
                                if is_done {
                                    "All {total} steps copied"
                                } else {
                                    "Step {clamped_step + 1} of {total}"
                                }
                            }
                            div { class: "seq-progress-track",
                                div {
                                    class: "seq-progress-fill",
                                    style: "width: {progress_pct:.1}%;",
                                }
                            }
                        }

                        if is_done {
                            div { class: "seq-done-banner",
                                div {
                                    strong { "Sequence complete" }
                                    p { class: "setting-desc",
                                        "Every step has been copied in order. You can start over or copy any single step below."
                                    }
                                }
                                button {
                                    class: "btn btn-primary",
                                    onclick: move |_| {
                                        active_step_idx.set(0);
                                        sequence_completed.set(false);
                                    },
                                    "Start Over"
                                }
                            }
                        } else if let Some(cur) = current_step {
                            {
                                let cur_content = cur.content.clone();
                                let is_last = clamped_step + 1 >= total;
                                let next_idx = clamped_step + 1;
                                rsx! {
                                    div { class: "seq-active-step",
                                        div { class: "seq-active-info",
                                            div { class: "seq-active-title",
                                                span { class: "seq-step-num", "#{clamped_step + 1}" }
                                                strong { "{cur.title}" }
                                            }
                                            div { class: "seq-active-preview", "{cur.content}" }
                                        }
                                        div { class: "seq-active-controls",
                                            button {
                                                class: "btn btn-primary",
                                                onclick: move |_| {
                                                    match svc_copy_next.copy_raw_text(&cur_content) {
                                                        Ok(_) => {
                                                            if is_last {
                                                                sequence_completed.set(true);
                                                                on_toast.call(format!("Copied final step: {}", cur.title));
                                                            } else {
                                                                active_step_idx.set(next_idx);
                                                                sequence_completed.set(false);
                                                                on_toast.call(format!("Copied step {} — step {} ready", clamped_step + 1, next_idx + 1));
                                                            }
                                                        }
                                                        Err(e) => on_toast.call(format!("Copy failed: {}", e)),
                                                    }
                                                },
                                                if is_last {
                                                    "Copy Final Step"
                                                } else {
                                                    "Copy Step {clamped_step + 1} & Next →"
                                                }
                                            }
                                            if clamped_step > 0 {
                                                button {
                                                    class: "btn",
                                                    onclick: move |_| {
                                                        active_step_idx.set(clamped_step - 1);
                                                        sequence_completed.set(false);
                                                    },
                                                    "Prev"
                                                }
                                                button {
                                                    class: "btn btn-ghost",
                                                    onclick: move |_| {
                                                        active_step_idx.set(0);
                                                        sequence_completed.set(false);
                                                    },
                                                    "Reset"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Steps List + Quick Add
                div { class: "seq-steps-header",
                    h2 { class: "seq-steps-heading", "Steps ({total})" }
                    if !*step_form_open.read() && total > 0 {
                        button {
                            class: "btn btn-sm",
                            onclick: move |_| {
                                editing_step_id.set(None);
                                step_title.set(String::new());
                                step_content.set(String::new());
                                step_form_open.set(true);
                            },
                            "+ Add Step"
                        }
                    }
                }

                if *step_form_open.read() || total == 0 {
                    div { class: "panel-card seq-step-editor",
                        h3 {
                            if editing_step_id.read().is_some() {
                                "Edit Step"
                            } else {
                                "Add a Step"
                            }
                        }
                        input {
                            class: "text-input",
                            placeholder: "Step label (e.g. Portfolio URL)...",
                            value: "{step_title}",
                            oninput: move |e| step_title.set(e.value()),
                        }
                        textarea {
                            class: "text-input",
                            style: "min-height: 76px; resize: vertical;",
                            placeholder: "Text to copy for this step...",
                            value: "{step_content}",
                            oninput: move |e| step_content.set(e.value()),
                        }
                        div { style: "display: flex; gap: 8px;",
                            button {
                                class: "btn btn-primary",
                                onclick: move |_| {
                                    let t = step_title.read().trim().to_string();
                                    let c = step_content.read().clone();
                                    if t.is_empty() || c.trim().is_empty() {
                                        on_toast.call("Enter both a step label and text".to_string());
                                        return;
                                    }
                                    let cur_edit = *editing_step_id.read();
                                    let res = if let Some(iid) = cur_edit {
                                        svc_step_save.update_paste_kit_item(iid, &t, &c)
                                    } else {
                                        svc_step_save.add_paste_kit_item(kit.id, &t, &c, None).map(|_| ())
                                    };
                                    match res {
                                        Ok(_) => {
                                            editing_step_id.set(None);
                                            step_title.set(String::new());
                                            step_content.set(String::new());
                                            step_form_open.set(false);
                                            on_changed.call(svc_step_save.revision());
                                            on_toast.call(if cur_edit.is_some() {
                                                "Step updated".to_string()
                                            } else {
                                                "Step added".to_string()
                                            });
                                        }
                                        Err(e) => on_toast.call(e),
                                    }
                                },
                                if editing_step_id.read().is_some() { "Save Step" } else { "Add Step" }
                            }
                            if total > 0 || editing_step_id.read().is_some() {
                                button {
                                    class: "btn",
                                    onclick: move |_| {
                                        editing_step_id.set(None);
                                        step_title.set(String::new());
                                        step_content.set(String::new());
                                        step_form_open.set(false);
                                    },
                                    "Cancel"
                                }
                            }
                        }
                    }
                }

                div { class: "cards-list",
                    for (idx, item) in items.iter().enumerate() {
                        {
                            let iid = item.id;
                            let item_copy = item.content.clone();
                            let item_edit = item.clone();
                            let is_up_next = !is_done && clamped_step == idx;
                            let svc_copy_i = svc_step_copy.clone();
                            let svc_mv_up = svc_step_move.clone();
                            let svc_mv_dn = svc_step_move.clone();
                            let svc_del_i = svc_step_del.clone();
                            rsx! {
                                div {
                                    key: "step-{iid}",
                                    class: if is_up_next { "clip-card is-selected" } else { "clip-card" },
                                    div { class: "card-top",
                                        div { class: "seq-step-heading",
                                            span { class: "seq-step-num", "#{idx + 1}" }
                                            strong { "{item.title}" }
                                            if is_up_next {
                                                span { class: "type-badge badge-url", "Up next" }
                                            }
                                        }
                                        div { class: "action-group",
                                            button {
                                                class: "btn btn-primary btn-sm",
                                                onclick: move |_| {
                                                    if svc_copy_i.copy_raw_text(&item_copy).is_ok() {
                                                        active_step_idx.set(idx);
                                                        sequence_completed.set(false);
                                                        on_toast.call(format!("Copied step {}", idx + 1));
                                                    }
                                                },
                                                "Copy"
                                            }
                                            button {
                                                class: "btn-icon",
                                                disabled: idx == 0,
                                                title: "Move up",
                                                onclick: move |_| {
                                                    if svc_mv_up.move_paste_kit_item(kit.id, iid, true).is_ok() {
                                                        on_changed.call(svc_mv_up.revision());
                                                    }
                                                },
                                                "↑"
                                            }
                                            button {
                                                class: "btn-icon",
                                                disabled: idx + 1 >= total,
                                                title: "Move down",
                                                onclick: move |_| {
                                                    if svc_mv_dn.move_paste_kit_item(kit.id, iid, false).is_ok() {
                                                        on_changed.call(svc_mv_dn.revision());
                                                    }
                                                },
                                                "↓"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| {
                                                    editing_step_id.set(Some(item_edit.id));
                                                    step_title.set(item_edit.title.clone());
                                                    step_content.set(item_edit.content.clone());
                                                    step_form_open.set(true);
                                                },
                                                "Edit"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| {
                                                    if svc_del_i.delete_paste_kit_item(iid).is_ok() {
                                                        if *active_step_idx.read() >= total.saturating_sub(1) {
                                                            active_step_idx.set(total.saturating_sub(2));
                                                        }
                                                        on_changed.call(svc_del_i.revision());
                                                        on_toast.call("Step deleted".to_string());
                                                    }
                                                },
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

                // Composer modal (when editing sequence details)
                ComposerModal {
                    mode: composer_mode,
                    folders: folders.clone(),
                    active_workspace_id,
                    form_name,
                    form_abbr,
                    form_content,
                    form_desc,
                    form_tags,
                    form_folder,
                    form_steps,
                    form_error,
                    on_select_sequence,
                    on_changed,
                    on_toast,
                }
            }
        };
    }

    // Unified Library Filtering
    let q = search_query.read().trim().to_lowercase();
    let cur_filter = *type_filter.read();

    let filtered_snippets: Vec<&Snippet> = if cur_filter == LibraryFilter::Sequences {
        Vec::new()
    } else {
        all_snippets
            .iter()
            .filter(|s| {
                q.is_empty()
                    || s.name.to_lowercase().contains(&q)
                    || s.abbreviation.to_lowercase().contains(&q)
                    || s.content.to_lowercase().contains(&q)
                    || s.tags.iter().any(|t| t.to_lowercase().contains(&q))
            })
            .collect()
    };

    let filtered_kits: Vec<&PasteKit> = if cur_filter == LibraryFilter::Templates {
        Vec::new()
    } else {
        all_kits
            .iter()
            .filter(|k| {
                let step_match = kit_items_map
                    .get(&k.id)
                    .map(|items| {
                        items.iter().any(|it| {
                            it.title.to_lowercase().contains(&q)
                                || it.content.to_lowercase().contains(&q)
                        })
                    })
                    .unwrap_or(false);
                q.is_empty()
                    || k.name.to_lowercase().contains(&q)
                    || k.description.to_lowercase().contains(&q)
                    || k.tags.iter().any(|t| t.to_lowercase().contains(&q))
                    || step_match
            })
            .collect()
    };

    let total_saved = all_snippets.len() + all_kits.len();
    let svc_lib = service.clone();

    rsx! {
        div { class: "workspace snippets-page",
            div { class: "editorial-header snippets-topbar",
                div {
                    h1 { class: "editorial-title", "Snippets" }
                    p { class: "editorial-subtitle",
                        "Reusable text you can copy anytime — either single templates or step-by-step lists."
                    }
                }
                button {
                    class: "btn btn-primary",
                    onclick: move |_| open_create_modal(ComposerKind::Single),
                    "+ New"
                }
            }

            if total_saved > 0 {
                div { class: "snippets-toolbar",
                    input {
                        class: "search-input snippets-search",
                        r#type: "text",
                        placeholder: "Search snippets, shortcuts (e.g. ;sig), tags, or sequences...",
                        value: "{search_query}",
                        oninput: move |e| search_query.set(e.value()),
                    }
                    div { class: "stats-range-pills",
                        button {
                            class: if cur_filter == LibraryFilter::All { "range-pill active" } else { "range-pill" },
                            onclick: move |_| type_filter.set(LibraryFilter::All),
                            "All ({total_saved})"
                        }
                        button {
                            class: if cur_filter == LibraryFilter::Templates { "range-pill active" } else { "range-pill" },
                            onclick: move |_| type_filter.set(LibraryFilter::Templates),
                            "Single Text ({all_snippets.len()})"
                        }
                        button {
                            class: if cur_filter == LibraryFilter::Sequences { "range-pill active" } else { "range-pill" },
                            onclick: move |_| type_filter.set(LibraryFilter::Sequences),
                            "Step-by-Step ({all_kits.len()})"
                        }
                    }
                }
            }

            if total_saved == 0 {
                div { class: "empty-state",
                    h3 { "Save text you reuse often" }
                    p {
                        "Save a single snippet for commands, signatures, or replies — or create a step-by-step list when you paste multiple fields in order."
                    }
                    div { class: "snippets-empty-actions",
                        button {
                            class: "btn btn-primary",
                            onclick: move |_| open_create_modal(ComposerKind::Single),
                            "+ New Single Text"
                        }
                        button {
                            class: "btn",
                            onclick: move |_| open_create_modal(ComposerKind::Sequence),
                            "+ New Step-by-Step List"
                        }
                    }
                }
            } else if filtered_snippets.is_empty() && filtered_kits.is_empty() {
                div { class: "empty-state",
                    h3 { "No matching snippets" }
                    p { "Try a different search term or clear the filter." }
                    button {
                        class: "btn",
                        onclick: move |_| {
                            search_query.set(String::new());
                            type_filter.set(LibraryFilter::All);
                        },
                        "Clear Search"
                    }
                }
            } else {
                div { class: "cards-grid",
                    // Step-by-step sequences
                    for kit in filtered_kits {
                        {
                            let kid = kit.id;
                            let kit_edit = kit.clone();
                            let steps_preview = kit_items_map.get(&kid).cloned().unwrap_or_default();
                            let svc_k_dup = svc_lib.clone();
                            let svc_k_del = svc_lib.clone();
                            rsx! {
                                div { class: "clip-card snippet-sequence-card", key: "seq-{kid}",
                                    div { class: "card-top",
                                        strong { "{kit.name}" }
                                        span { class: "type-badge badge-url", "{kit.item_count} steps" }
                                    }
                                    if !kit.description.is_empty() {
                                        div { class: "setting-desc", "{kit.description}" }
                                    }
                                    if steps_preview.is_empty() {
                                        div { class: "seq-card-preview-empty",
                                            "No steps yet — open to add steps"
                                        }
                                    } else {
                                        div { class: "seq-card-steps-preview",
                                            for (idx, st) in steps_preview.iter().take(3).enumerate() {
                                                span { class: "seq-preview-chip",
                                                    "{idx + 1}. {st.title}"
                                                }
                                            }
                                            if steps_preview.len() > 3 {
                                                span { class: "seq-preview-more",
                                                    "+{steps_preview.len() - 3} more"
                                                }
                                            }
                                        }
                                    }
                                    if !kit.tags.is_empty() {
                                        div { class: "tag-row",
                                            for t in &kit.tags {
                                                span { class: "tag-pill", "#{t}" }
                                            }
                                        }
                                    }
                                    div { class: "card-actions",
                                        button {
                                            class: "btn btn-primary",
                                            onclick: move |_| {
                                                active_step_idx.set(0);
                                                sequence_completed.set(false);
                                                step_form_open.set(false);
                                                on_select_sequence.call(Some(kid));
                                            },
                                            "Open & Paste"
                                        }
                                        div { class: "action-group",
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| open_edit_sequence(&kit_edit),
                                                "Edit"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| {
                                                    if let Ok(new_id) = svc_k_dup.duplicate_paste_kit(kid) {
                                                        on_select_sequence.call(Some(new_id));
                                                        on_changed.call(svc_k_dup.revision());
                                                        on_toast.call("Sequence duplicated".to_string());
                                                    }
                                                },
                                                "Duplicate"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| {
                                                    if svc_k_del.delete_paste_kit(kid).is_ok() {
                                                        on_changed.call(svc_k_del.revision());
                                                        on_toast.call("Sequence deleted".to_string());
                                                    }
                                                },
                                                "Delete"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Single text snippets
                    for snip in filtered_snippets {
                        {
                            let sid = snip.id;
                            let s_copy = snip.content.clone();
                            let s_edit = snip.clone();
                            let svc_s_copy = svc_lib.clone();
                            let svc_s_del = svc_lib.clone();
                            rsx! {
                                div { class: "clip-card", key: "snip-{sid}",
                                    div { class: "card-top",
                                        div { style: "display: flex; align-items: center; gap: 6px; flex-wrap: wrap;",
                                            strong { "{snip.name}" }
                                            if !snip.abbreviation.is_empty() {
                                                span { class: "code-lang-pill", "{snip.abbreviation}" }
                                            }
                                        }
                                        span { class: "type-badge badge-text", "Single" }
                                    }
                                    div { class: "card-body", "{snip.content}" }
                                    if !snip.tags.is_empty() {
                                        div { class: "tag-row",
                                            for t in &snip.tags {
                                                span { class: "tag-pill", "#{t}" }
                                            }
                                        }
                                    }
                                    div { class: "card-actions",
                                        button {
                                            class: "btn btn-primary",
                                            onclick: move |_| {
                                                match svc_s_copy.copy_raw_text(&s_copy) {
                                                    Ok(_) => on_toast.call("Copied to clipboard".to_string()),
                                                    Err(e) => on_toast.call(format!("Copy failed: {}", e)),
                                                }
                                            },
                                            "Copy"
                                        }
                                        div { class: "action-group",
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| open_edit_snippet(&s_edit),
                                                "Edit"
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| {
                                                    if svc_s_del.delete_snippet(sid).is_ok() {
                                                        on_changed.call(svc_s_del.revision());
                                                        on_toast.call("Snippet deleted".to_string());
                                                    }
                                                },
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

            ComposerModal {
                mode: composer_mode,
                folders,
                active_workspace_id,
                form_name,
                form_abbr,
                form_content,
                form_desc,
                form_tags,
                form_folder,
                form_steps,
                form_error,
                on_select_sequence,
                on_changed,
                on_toast,
            }
        }
    }
}

#[component]
fn ComposerModal(
    mut mode: Signal<ComposerMode>,
    folders: Vec<Folder>,
    active_workspace_id: i64,
    mut form_name: Signal<String>,
    mut form_abbr: Signal<String>,
    mut form_content: Signal<String>,
    mut form_desc: Signal<String>,
    mut form_tags: Signal<String>,
    mut form_folder: Signal<Option<i64>>,
    mut form_steps: Signal<Vec<(String, String)>>,
    mut form_error: Signal<Option<String>>,
    on_select_sequence: EventHandler<Option<i64>>,
    on_changed: EventHandler<u64>,
    on_toast: EventHandler<String>,
) -> Element {
    let service = use_context::<AppService>();
    let current_mode = mode.read().clone();
    if current_mode == ComposerMode::Closed {
        return rsx! {};
    }

    let is_create = matches!(current_mode, ComposerMode::Create(_));
    let active_kind = match current_mode {
        ComposerMode::Create(k) => k,
        ComposerMode::EditSnippet(_) => ComposerKind::Single,
        ComposerMode::EditSequenceMeta(_) => ComposerKind::Sequence,
        ComposerMode::Closed => ComposerKind::Single,
    };

    let heading = match current_mode {
        ComposerMode::Create(_) => "New Snippet",
        ComposerMode::EditSnippet(_) => "Edit Single Text Snippet",
        ComposerMode::EditSequenceMeta(_) => "Edit Step-by-Step Sequence",
        ComposerMode::Closed => "",
    };

    let steps_vec = form_steps.read().clone();
    let mode_for_submit = current_mode.clone();

    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| mode.set(ComposerMode::Closed),
            div {
                class: "modal-panel",
                role: "dialog",
                "aria-modal": "true",
                style: "max-width: 600px;",
                onclick: move |ev| ev.stop_propagation(),
                onkeydown: move |ev| {
                    if ev.key() == Key::Escape {
                        mode.set(ComposerMode::Closed);
                    }
                },

                div { class: "modal-header",
                    strong { style: "font-size: 16px;", "{heading}" }
                    button {
                        class: "btn-icon",
                        onclick: move |_| mode.set(ComposerMode::Closed),
                        "Close"
                    }
                }

                div { class: "modal-body", style: "display: flex; flex-direction: column; gap: 14px;",
                    if is_create {
                        div { class: "composer-kind-tabs",
                            button {
                                class: if active_kind == ComposerKind::Single { "kind-tab active" } else { "kind-tab" },
                                onclick: move |_| {
                                    form_error.set(None);
                                    mode.set(ComposerMode::Create(ComposerKind::Single));
                                },
                                strong { "Single Text" }
                                span { "One item copied in a single click" }
                            }
                            button {
                                class: if active_kind == ComposerKind::Sequence { "kind-tab active" } else { "kind-tab" },
                                onclick: move |_| {
                                    form_error.set(None);
                                    mode.set(ComposerMode::Create(ComposerKind::Sequence));
                                },
                                strong { "Step-by-Step List" }
                                span { "Multiple items pasted one after another" }
                            }
                        }
                    }

                    if active_kind == ComposerKind::Single {
                        div { class: "composer-row",
                            input {
                                class: "text-input",
                                style: "flex: 1;",
                                r#type: "text",
                                placeholder: "Title (e.g. Email Signature)...",
                                value: "{form_name}",
                                oninput: move |e| form_name.set(e.value()),
                            }
                            input {
                                class: "text-input",
                                style: "width: 160px;",
                                r#type: "text",
                                placeholder: "Shortcut (e.g. ;sig)",
                                value: "{form_abbr}",
                                oninput: move |e| form_abbr.set(e.value()),
                            }
                        }
                        textarea {
                            class: "text-input",
                            style: "min-height: 110px; resize: vertical; font-family: inherit;",
                            placeholder: "Text to copy...",
                            value: "{form_content}",
                            oninput: move |e| form_content.set(e.value()),
                        }
                        div { class: "composer-row",
                            input {
                                class: "text-input",
                                style: "flex: 1;",
                                r#type: "text",
                                placeholder: "Tags (comma separated, optional)...",
                                value: "{form_tags}",
                                oninput: move |e| form_tags.set(e.value()),
                            }
                            if !folders.is_empty() {
                                select {
                                    class: "select-pill",
                                    onchange: move |ev| form_folder.set(ev.value().parse::<i64>().ok()),
                                    option { value: "", "No Folder" }
                                    for f in &folders {
                                        option {
                                            value: "{f.id}",
                                            selected: *form_folder.read() == Some(f.id),
                                            "{f.name}"
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        input {
                            class: "text-input",
                            r#type: "text",
                            placeholder: "List name (e.g. Job Application)...",
                            value: "{form_name}",
                            oninput: move |e| form_name.set(e.value()),
                        }
                        div { class: "composer-row",
                            input {
                                class: "text-input",
                                style: "flex: 1.3;",
                                r#type: "text",
                                placeholder: "Short description (optional)...",
                                value: "{form_desc}",
                                oninput: move |e| form_desc.set(e.value()),
                            }
                            input {
                                class: "text-input",
                                style: "flex: 1;",
                                r#type: "text",
                                placeholder: "Tags (comma separated)...",
                                value: "{form_tags}",
                                oninput: move |e| form_tags.set(e.value()),
                            }
                        }

                        if is_create {
                            div { class: "composer-steps-box",
                                div { class: "composer-steps-head",
                                    strong { "Initial Steps (optional — you can add more later)" }
                                    button {
                                        class: "btn btn-sm",
                                        onclick: move |_| {
                                            let mut list = form_steps.read().clone();
                                            list.push((String::new(), String::new()));
                                            form_steps.set(list);
                                        },
                                        "+ Add Step"
                                    }
                                }
                                for (idx, (st_title, st_text)) in steps_vec.iter().enumerate() {
                                    div { key: "new-st-{idx}", class: "composer-step-row",
                                        span { class: "seq-step-num", "#{idx + 1}" }
                                        input {
                                            class: "text-input",
                                            style: "width: 160px;",
                                            placeholder: "Label (e.g. Email)",
                                            value: "{st_title}",
                                            oninput: move |e| {
                                                let mut list = form_steps.read().clone();
                                                if let Some(item) = list.get_mut(idx) {
                                                    item.0 = e.value();
                                                }
                                                form_steps.set(list);
                                            },
                                        }
                                        input {
                                            class: "text-input",
                                            style: "flex: 1;",
                                            placeholder: "Text to copy...",
                                            value: "{st_text}",
                                            oninput: move |e| {
                                                let mut list = form_steps.read().clone();
                                                if let Some(item) = list.get_mut(idx) {
                                                    item.1 = e.value();
                                                }
                                                form_steps.set(list);
                                            },
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if let Some(err) = form_error.read().as_ref() {
                        div { class: "composer-error", "{err}" }
                    }
                }

                div { class: "modal-footer", style: "display: flex; justify-content: flex-end; gap: 8px; padding: 14px 20px; border-top: 1px solid var(--color-rule);",
                    button {
                        class: "btn",
                        onclick: move |_| mode.set(ComposerMode::Closed),
                        "Cancel"
                    }
                    button {
                        class: "btn btn-primary",
                        onclick: move |_| {
                            let name = form_name.read().trim().to_string();
                            let tags = parse_tags_csv(&form_tags.read());
                            match mode_for_submit {
                                ComposerMode::Create(ComposerKind::Single) => {
                                    let content = form_content.read().clone();
                                    let abbr = form_abbr.read().trim().to_string();
                                    if name.is_empty() || content.trim().is_empty() {
                                        form_error.set(Some("Please enter a title and the text to copy.".to_string()));
                                        return;
                                    }
                                    match service.create_snippet(
                                        &name,
                                        &content,
                                        *form_folder.read(),
                                        &tags,
                                        active_workspace_id,
                                        &abbr,
                                    ) {
                                        Ok(_) => {
                                            mode.set(ComposerMode::Closed);
                                            on_changed.call(service.revision());
                                            on_toast.call("Snippet saved".to_string());
                                        }
                                        Err(e) => form_error.set(Some(e)),
                                    }
                                }
                                ComposerMode::EditSnippet(sid) => {
                                    let content = form_content.read().clone();
                                    let abbr = form_abbr.read().trim().to_string();
                                    if name.is_empty() || content.trim().is_empty() {
                                        form_error.set(Some("Please enter a title and the text to copy.".to_string()));
                                        return;
                                    }
                                    match service.update_snippet(
                                        sid,
                                        &name,
                                        &content,
                                        *form_folder.read(),
                                        &tags,
                                        active_workspace_id,
                                        &abbr,
                                    ) {
                                        Ok(_) => {
                                            mode.set(ComposerMode::Closed);
                                            on_changed.call(service.revision());
                                            on_toast.call("Snippet updated".to_string());
                                        }
                                        Err(e) => form_error.set(Some(e)),
                                    }
                                }
                                ComposerMode::Create(ComposerKind::Sequence) => {
                                    if name.is_empty() {
                                        form_error.set(Some("Please enter a name for this sequence.".to_string()));
                                        return;
                                    }
                                    let desc = form_desc.read().clone();
                                    let steps = form_steps.read().clone();
                                    for (idx, (st_label, st_text)) in steps.iter().enumerate() {
                                        let has_label = !st_label.trim().is_empty();
                                        let has_text = !st_text.trim().is_empty();
                                        if has_label ^ has_text {
                                            form_error.set(Some(format!(
                                                "Step #{} needs both a label and text (or leave both empty).",
                                                idx + 1
                                            )));
                                            return;
                                        }
                                    }
                                    match service.create_paste_kit(&name, &desc, active_workspace_id, &tags) {
                                        Ok(kid) => {
                                            for (st_label, st_text) in steps {
                                                if !st_label.trim().is_empty() && !st_text.trim().is_empty() {
                                                    let _ = service.add_paste_kit_item(kid, st_label.trim(), &st_text, None);
                                                }
                                            }
                                            mode.set(ComposerMode::Closed);
                                            on_select_sequence.call(Some(kid));
                                            on_changed.call(service.revision());
                                            on_toast.call("Step-by-step sequence created".to_string());
                                        }
                                        Err(e) => form_error.set(Some(e)),
                                    }
                                }
                                ComposerMode::EditSequenceMeta(kid) => {
                                    if name.is_empty() {
                                        form_error.set(Some("Please enter a name for this sequence.".to_string()));
                                        return;
                                    }
                                    let desc = form_desc.read().clone();
                                    match service.update_paste_kit(kid, &name, &desc, &tags) {
                                        Ok(_) => {
                                            mode.set(ComposerMode::Closed);
                                            on_changed.call(service.revision());
                                            on_toast.call("Sequence updated".to_string());
                                        }
                                        Err(e) => form_error.set(Some(e)),
                                    }
                                }
                                ComposerMode::Closed => {}
                            }
                        },
                        if is_create { "Save" } else { "Update" }
                    }
                }
            }
        }
    }
}
