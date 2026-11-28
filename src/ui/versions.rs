use crate::app::diff::{compute_line_diff, DiffKind};
use crate::models::{ClipboardEntry, VersionGroup};
use dioxus::prelude::*;

#[component]
pub fn VersionsView(
    groups: Vec<VersionGroup>,
    selected_group_id: Option<i64>,
    revisions: Vec<ClipboardEntry>,
    on_select_group: EventHandler<Option<i64>>,
    on_copy_revision: EventHandler<i64>,
    on_ungroup_revision: EventHandler<i64>,
    on_delete_revision: EventHandler<i64>,
    on_delete_group: EventHandler<(i64, bool)>,
) -> Element {
    let mut old_rev_id = use_signal(|| Option::<i64>::None);
    let mut new_rev_id = use_signal(|| Option::<i64>::None);
    let mut ignore_ws = use_signal(|| false);

    let default_old = revisions.last().map(|r| r.id);
    let default_new = revisions.first().map(|r| r.id);

    let eff_old = old_rev_id
        .read()
        .filter(|id| revisions.iter().any(|r| r.id == *id))
        .or(default_old);
    let eff_new = new_rev_id
        .read()
        .filter(|id| revisions.iter().any(|r| r.id == *id))
        .or(default_new);

    let old_text = eff_old
        .and_then(|id| revisions.iter().find(|r| r.id == id))
        .and_then(|r| r.text_content.as_deref())
        .unwrap_or("");
    let new_text = eff_new
        .and_then(|id| revisions.iter().find(|r| r.id == id))
        .and_then(|r| r.text_content.as_deref())
        .unwrap_or("");

    let diff_lines = if revisions.len() >= 2 {
        compute_line_diff(old_text, new_text, *ignore_ws.read())
    } else {
        Vec::new()
    };

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Version History & Diff" }
                    p { class: "editorial-subtitle", "Compare related clipboard revisions line-by-line and restore any version." }
                }
            }

            if groups.is_empty() {
                div { class: "empty-state",
                    h3 { "No version groups yet" }
                    p { "Open any text clip's View modal and click \"Find Similar & Group\" to create a revision group." }
                }
            } else {
                div { class: "cards-grid", style: "margin-bottom: 18px;",
                    for g in &groups {
                        {
                            let gid = g.id;
                            let is_sel = selected_group_id == Some(gid);
                            let g_time = g.created_at.format("%b %d %H:%M").to_string();
                            rsx! {
                                div {
                                    key: "vg-{gid}",
                                    class: if is_sel { "clip-card is-selected" } else { "clip-card" },
                                    div { class: "card-top",
                                        strong { "{g.title}" }
                                        span { class: "card-meta", "{g_time}" }
                                    }
                                    div { class: "card-actions",
                                        button {
                                            class: "btn btn-primary",
                                            onclick: move |_| {
                                                old_rev_id.set(None);
                                                new_rev_id.set(None);
                                                on_select_group.call(Some(gid));
                                            },
                                            if is_sel { "Selected" } else { "Compare" }
                                        }
                                        button {
                                            class: "btn-icon",
                                            onclick: move |_| on_delete_group.call((gid, false)),
                                            "Ungroup All"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(gid) = selected_group_id {
                div { class: "settings-card", style: "margin-bottom: 18px;",
                    div { class: "setting-row",
                        h3 { "Revisions ({revisions.len()})" }
                        div { class: "action-group",
                            button {
                                class: if *ignore_ws.read() { "chip active" } else { "chip" },
                                onclick: move |_| {
                                    let v = !*ignore_ws.read();
                                    ignore_ws.set(v);
                                },
                                "Ignore Whitespace"
                            }
                            button {
                                class: "btn btn-danger",
                                onclick: move |_| on_delete_group.call((gid, true)),
                                "Delete Group & Entries"
                            }
                        }
                    }

                    if revisions.len() >= 2 {
                        div { style: "display: flex; gap: 10px; flex-wrap: wrap; align-items: center;",
                            label { class: "setting-desc", "Base:" }
                            select {
                                class: "select-pill",
                                onchange: move |e| old_rev_id.set(e.value().parse::<i64>().ok()),
                                for rev in &revisions {
                                    {
                                        let t = rev.created_at.format("%H:%M:%S").to_string();
                                        rsx! {
                                            option {
                                                value: "{rev.id}",
                                                selected: eff_old == Some(rev.id),
                                                "#{rev.id} ({t})"
                                            }
                                        }
                                    }
                                }
                            }
                            label { class: "setting-desc", "Compare:" }
                            select {
                                class: "select-pill",
                                onchange: move |e| new_rev_id.set(e.value().parse::<i64>().ok()),
                                for rev in &revisions {
                                    {
                                        let t = rev.created_at.format("%H:%M:%S").to_string();
                                        rsx! {
                                            option {
                                                value: "{rev.id}",
                                                selected: eff_new == Some(rev.id),
                                                "#{rev.id} ({t})"
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "diff-container",
                            for line in diff_lines {
                                {
                                    let (row_cls, prefix) = match line.kind {
                                        DiffKind::Added => ("diff-line diff-added", "+"),
                                        DiffKind::Removed => ("diff-line diff-removed", "-"),
                                        DiffKind::Unchanged => ("diff-line diff-unchanged", " "),
                                    };
                                    rsx! {
                                        div { class: "{row_cls}",
                                            span { class: "diff-ln",
                                                "{line.old_line_no.map(|n| n.to_string()).unwrap_or_default()}"
                                            }
                                            span { class: "diff-ln",
                                                "{line.new_line_no.map(|n| n.to_string()).unwrap_or_default()}"
                                            }
                                            span { class: "diff-sign", "{prefix}" }
                                            span { class: "diff-txt", "{line.text}" }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "cards-list",
                        for rev in revisions {
                            {
                                let rid = rev.id;
                                let r_time = rev.created_at.format("%Y-%m-%d %H:%M:%S").to_string();
                                rsx! {
                                    div { class: "clip-card", key: "rev-{rid}",
                                        div { class: "card-top",
                                            span { class: "card-meta",
                                                span { "Revision #{rid}" }
                                                span { "{r_time}" }
                                            }
                                            div { class: "action-group",
                                                button {
                                                    class: "btn btn-primary",
                                                    onclick: move |_| on_copy_revision.call(rid),
                                                    "Restore / Copy"
                                                }
                                                button {
                                                    class: "btn-icon",
                                                    onclick: move |_| on_ungroup_revision.call(rid),
                                                    "Ungroup"
                                                }
                                                button {
                                                    class: "btn-icon",
                                                    onclick: move |_| on_delete_revision.call(rid),
                                                    "Delete"
                                                }
                                            }
                                        }
                                        div { class: "card-body", "{rev.preview_text}" }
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
