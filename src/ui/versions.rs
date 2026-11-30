use crate::app::diff::{
    build_side_by_side_rows, compute_line_diff_with_stats, suggest_group_title, DiffKind,
};
use crate::app::AppService;
use crate::models::{ClipboardEntry, DiscoveredVersionCluster, VersionGroupSummary};
use crate::ui::{format_relative_time, ChevronCapsule};
use dioxus::prelude::*;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Clone)]
enum ScanState {
    Idle,
    Scanning {
        target_entry_id: Option<i64>,
        cancel: Arc<AtomicBool>,
    },
    NoMatches {
        last_entry_id: Option<i64>,
    },
    Review {
        clusters: Vec<DiscoveredVersionCluster>,
        last_entry_id: Option<i64>,
    },
}

#[derive(Clone, PartialEq)]
enum CompareTarget {
    Group(i64),
    CandidatePreview {
        anchor: Box<ClipboardEntry>,
        candidate: Box<ClipboardEntry>,
        cluster_idx: usize,
        candidate_id: i64,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DiffLayoutMode {
    Auto,
    SideBySide,
    Unified,
}

#[derive(Clone, PartialEq)]
enum ConfirmAction {
    RemoveVersion {
        entry_id: i64,
        preview: String,
    },
    UngroupAll {
        group_id: i64,
        title: String,
        count: usize,
    },
    DeleteEntries {
        entry_ids: Vec<i64>,
        label: String,
    },
}

fn friendly_timestamp(dt: chrono::DateTime<chrono::Utc>) -> String {
    let local = dt.with_timezone(&chrono::Local);
    let now_local = chrono::Local::now();
    let date_local = local.date_naive();
    let today = now_local.date_naive();
    if date_local == today {
        format!("Today, {}", local.format("%l:%M %p").to_string().trim())
    } else if Some(date_local) == today.pred_opt() {
        format!("Yesterday, {}", local.format("%l:%M %p").to_string().trim())
    } else {
        local.format("%b %d, %l:%M %p").to_string()
    }
}

fn char_count_label(text: &str) -> String {
    let count = text.chars().count();
    if count == 1 {
        "1 char".to_string()
    } else {
        format!("{} chars", count)
    }
}

#[component]
fn VersionHistoryIllustration() -> Element {
    rsx! {
        svg {
            class: "vh-illustration",
            "aria-hidden": "true",
            width: "112",
            height: "76",
            view_box: "0 0 112 76",
            fill: "none",
            rect {
                x: "10",
                y: "14",
                width: "44",
                height: "52",
                rx: "8",
                fill: "var(--color-frame-wash)",
                stroke: "var(--color-rule-strong)",
                stroke_width: "1.4",
            }
            path {
                d: "M18 26H44M18 35H38M18 44H32",
                stroke: "var(--color-muted)",
                stroke_width: "1.5",
                stroke_linecap: "round",
            }
            rect {
                x: "34",
                y: "8",
                width: "46",
                height: "54",
                rx: "8",
                fill: "var(--color-white)",
                stroke: "var(--color-rule-strong)",
                stroke_width: "1.4",
            }
            path {
                d: "M42 21H70M42 30H64",
                stroke: "var(--color-muted)",
                stroke_width: "1.5",
                stroke_linecap: "round",
            }
            path {
                d: "M42 39H68",
                stroke: "var(--color-sky)",
                stroke_width: "2",
                stroke_linecap: "round",
            }
            rect {
                x: "58",
                y: "16",
                width: "44",
                height: "52",
                rx: "8",
                fill: "var(--color-mint-wash)",
                stroke: "var(--color-mint)",
                stroke_width: "1.5",
            }
            path {
                d: "M66 29H92M66 38H88M66 47H84",
                stroke: "var(--color-ink)",
                stroke_width: "1.5",
                stroke_linecap: "round",
            }
            circle {
                cx: "94",
                cy: "20",
                r: "6",
                fill: "var(--color-sky)",
            }
            path {
                d: "M91.5 20L93.3 21.8L96.8 18.2",
                stroke: "var(--color-white)",
                stroke_width: "1.5",
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
        }
    }
}

#[component]
pub fn VersionsView(
    groups: Vec<VersionGroupSummary>,
    selected_group_id: Option<i64>,
    revisions: Vec<ClipboardEntry>,
    active_workspace_id: i64,
    how_it_works_dismissed: bool,
    pending_entry_scan: Option<i64>,
    on_clear_pending_entry_scan: EventHandler<()>,
    on_select_group: EventHandler<Option<i64>>,
    on_dismiss_how_it_works: EventHandler<()>,
    on_restore_version: EventHandler<i64>,
    on_copy_version: EventHandler<i64>,
    on_rename_group: EventHandler<(i64, String)>,
    on_ungroup_revision: EventHandler<i64>,
    on_delete_entries: EventHandler<Vec<i64>>,
    on_delete_group: EventHandler<(i64, bool)>,
    on_group_created: EventHandler<i64>,
) -> Element {
    let service = use_context::<AppService>();

    let mut scan_state = use_signal(|| ScanState::Idle);
    let mut compare_target = use_signal(|| Option::<CompareTarget>::None);
    let mut detail_group_id = use_signal(|| Option::<i64>::None);
    let mut old_rev_id = use_signal(|| Option::<i64>::None);
    let mut new_rev_id = use_signal(|| Option::<i64>::None);
    let mut ignore_ws = use_signal(|| false);
    let mut diff_layout = use_signal(|| DiffLayoutMode::Auto);
    let mut group_search = use_signal(String::new);
    let mut show_how_it_works = use_signal(|| !how_it_works_dismissed);

    // Review UI state
    let mut selected_candidate_ids = use_signal(HashSet::<i64>::new);
    let mut review_group_titles = use_signal(std::collections::HashMap::<usize, String>::new);
    let mut expanded_full_text_ids = use_signal(HashSet::<i64>::new);

    // Group management state
    let mut open_menu_group_id = use_signal(|| Option::<i64>::None);
    let mut renaming_group_id = use_signal(|| Option::<i64>::None);
    let mut rename_draft = use_signal(String::new);
    let mut selected_detail_entry_ids = use_signal(HashSet::<i64>::new);
    let mut confirm_action = use_signal(|| Option::<ConfirmAction>::None);
    let mut feedback_banner = use_signal(|| Option::<(bool, String)>::None);

    let start_scan = move |target_entry_id: Option<i64>| {
        if let ScanState::Scanning { ref cancel, .. } = *scan_state.read() {
            cancel.store(true, Ordering::Relaxed);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_bg = cancel.clone();
        let svc = service.clone();
        let ws_id = active_workspace_id;

        feedback_banner.set(None);
        compare_target.set(None);
        scan_state.set(ScanState::Scanning {
            target_entry_id,
            cancel: cancel.clone(),
        });

        spawn(async move {
            let result = tokio::task::spawn_blocking(move || match target_entry_id {
                Some(eid) => svc
                    .find_previous_versions_for_entry(eid)
                    .map(|(anchor, cands)| {
                        if cands.is_empty() {
                            Vec::new()
                        } else {
                            let title = suggest_group_title(
                                anchor
                                    .text_content
                                    .as_deref()
                                    .unwrap_or(&anchor.preview_text),
                            );
                            vec![DiscoveredVersionCluster {
                                anchor,
                                suggested_title: title,
                                candidates: cands,
                            }]
                        }
                    }),
                None => svc.discover_version_clusters(ws_id, &cancel_bg),
            })
            .await;

            if cancel.load(Ordering::Relaxed) {
                return;
            }

            match result {
                Ok(Ok(clusters)) => {
                    if clusters.is_empty() {
                        scan_state.set(ScanState::NoMatches {
                            last_entry_id: target_entry_id,
                        });
                    } else {
                        let mut sel = HashSet::new();
                        let mut titles = std::collections::HashMap::new();
                        for (idx, cl) in clusters.iter().enumerate() {
                            titles.insert(idx, cl.suggested_title.clone());
                            for c in &cl.candidates {
                                sel.insert(c.entry.id);
                            }
                        }
                        selected_candidate_ids.set(sel);
                        review_group_titles.set(titles);
                        scan_state.set(ScanState::Review {
                            clusters,
                            last_entry_id: target_entry_id,
                        });
                    }
                }
                Ok(Err(err)) => {
                    scan_state.set(ScanState::Idle);
                    feedback_banner.set(Some((false, err)));
                }
                Err(join_err) => {
                    scan_state.set(ScanState::Idle);
                    feedback_banner.set(Some((
                        false,
                        format!("Could not complete version scan: {}", join_err),
                    )));
                }
            }
        });
    };

    // Watch for card / View modal "Find Previous Versions" requests
    let mut start_scan_for_effect = start_scan.clone();
    use_effect(move || {
        if let Some(eid) = pending_entry_scan {
            on_clear_pending_entry_scan.call(());
            start_scan_for_effect(Some(eid));
        }
    });

    let is_scanning = matches!(*scan_state.read(), ScanState::Scanning { .. });

    // Filtered group cards
    let q_lower = group_search.read().trim().to_lowercase();
    let filtered_groups: Vec<VersionGroupSummary> = groups
        .iter()
        .filter(|gs| {
            q_lower.is_empty()
                || gs.group.title.to_lowercase().contains(&q_lower)
                || gs.latest_preview.to_lowercase().contains(&q_lower)
        })
        .cloned()
        .collect();

    // Active detail / compare group revisions (newest first from AppService query)
    let active_group_summary = selected_group_id
        .and_then(|gid| groups.iter().find(|g| g.group.id == gid))
        .cloned();

    // Helper for creating a group or adding to existing group from Review
    let svc_save_group = use_context::<AppService>();
    let confirm_cluster =
        move |cluster_idx: usize, anchor: ClipboardEntry, cand_ids: Vec<i64>, title: String| {
            if cand_ids.is_empty() {
                feedback_banner.set(Some((
                    false,
                    "Select at least one previous version to group.".to_string(),
                )));
                return;
            }
            let res = if let Some(existing_gid) = anchor.version_group_id {
                svc_save_group
                    .add_entries_to_version_group(existing_gid, &cand_ids)
                    .map(|()| existing_gid)
            } else {
                let mut all_ids = vec![anchor.id];
                all_ids.extend(cand_ids);
                svc_save_group.group_entries_into_version(&all_ids, &title, active_workspace_id)
            };

            match res {
                Ok(gid) => {
                    on_group_created.call(gid);
                    on_select_group.call(Some(gid));
                    detail_group_id.set(Some(gid));
                    compare_target.set(Some(CompareTarget::Group(gid)));
                    old_rev_id.set(None);
                    new_rev_id.set(None);
                    feedback_banner.set(Some((
                        true,
                        format!("Version history saved for \"{}\".", title),
                    )));
                    // Remove confirmed cluster from review state
                    let next_state = match scan_state.read().clone() {
                        ScanState::Review {
                            mut clusters,
                            last_entry_id,
                        } => {
                            if cluster_idx < clusters.len() {
                                clusters.remove(cluster_idx);
                            }
                            if clusters.is_empty() {
                                ScanState::Idle
                            } else {
                                ScanState::Review {
                                    clusters,
                                    last_entry_id,
                                }
                            }
                        }
                        other => other,
                    };
                    scan_state.set(next_state);
                }
                Err(err) => {
                    feedback_banner.set(Some((
                        false,
                        format!("Could not save version history: {}", err),
                    )));
                }
            }
        };

    let mut start_scan_header = start_scan.clone();
    let mut start_scan_empty = start_scan.clone();
    let mut start_scan_retry = start_scan.clone();

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Version History" }
                    p { class: "editorial-subtitle",
                        "Find earlier copies of text, compare changes, and restore an older version whenever you need it."
                    }
                }
                div { class: "action-group",
                    button {
                        class: "btn btn-primary",
                        disabled: is_scanning,
                        onclick: move |_| start_scan_header(None),
                        span { if is_scanning { "Scanning..." } else { "Find Previous Versions" } }
                        ChevronCapsule {}
                    }
                    button {
                        class: if *show_how_it_works.read() { "btn is-active" } else { "btn" },
                        onclick: move |_| {
                            let next = !*show_how_it_works.read();
                            show_how_it_works.set(next);
                        },
                        "How It Works"
                    }
                }
            }

            // Dismissible How It Works guidance panel
            if *show_how_it_works.read() {
                div { class: "settings-card vh-guide-card", style: "margin-bottom: 18px;",
                    div { class: "setting-row", style: "margin-bottom: 10px;",
                        h3 { "How Version History works" }
                        button {
                            class: "btn-icon",
                            onclick: move |_| {
                                show_how_it_works.set(false);
                                on_dismiss_how_it_works.call(());
                            },
                            "Got It"
                        }
                    }
                    ol { class: "vh-steps-list",
                        li { "Copy some text." }
                        li { "Edit that text and copy it again." }
                        li { "Open Version History." }
                        li { "Select Find Previous Versions." }
                        li { "Review related clips and confirm which versions belong together." }
                        li { "Compare changes or restore an older version." }
                    }
                }
            }

            // Inline feedback / error banner
            if let Some((ok, msg)) = feedback_banner.read().clone() {
                div {
                    class: if ok { "settings-card vh-banner vh-banner-ok" } else { "settings-card vh-banner vh-banner-err" },
                    style: "margin-bottom: 18px;",
                    div { class: "setting-row",
                        span { style: "font-weight: 500;", "{msg}" }
                        button {
                            class: "btn-icon",
                            onclick: move |_| feedback_banner.set(None),
                            "Dismiss"
                        }
                    }
                }
            }

            // Active scan indicator with Cancel button
            if let ScanState::Scanning {
                target_entry_id,
                cancel,
            } = scan_state.read().clone()
            {
                div { class: "settings-card vh-scanning-card", style: "margin-bottom: 18px;",
                    div { class: "setting-row",
                        div { style: "display: flex; align-items: center; gap: 12px;",
                            span { class: "vh-spinner", "aria-hidden": "true" }
                            div {
                                strong {
                                    if target_entry_id.is_some() {
                                        "Finding previous versions for this clip..."
                                    } else {
                                        "Finding previous versions..."
                                    }
                                }
                                div { class: "setting-desc", "Checking eligible text clips locally in this workspace." }
                            }
                        }
                        button {
                            class: "btn",
                            onclick: move |_| {
                                cancel.store(true, Ordering::Relaxed);
                                scan_state.set(ScanState::Idle);
                            },
                            "Cancel Scan"
                        }
                    }
                }
            }

            // No matches state
            if let ScanState::NoMatches { last_entry_id } = *scan_state.read() {
                div { class: "empty-state", style: "margin-bottom: 18px;",
                    VersionHistoryIllustration {}
                    h3 { "No previous versions found" }
                    p { "Copy and edit some text again. ClipCraft can help you find related versions later." }
                    div { class: "action-group", style: "margin-top: 14px; justify-content: center;",
                        button {
                            class: "btn btn-primary",
                            onclick: move |_| start_scan_retry(last_entry_id),
                            span { "Try Again" }
                            ChevronCapsule {}
                        }
                        button {
                            class: "btn",
                            onclick: move |_| scan_state.set(ScanState::Idle),
                            "Dismiss"
                        }
                    }
                }
            }

            // Comparison experience (either confirmed group OR candidate preview before grouping)
            if let Some(target) = compare_target.read().clone() {
                {
                    let is_candidate_preview = matches!(target, CompareTarget::CandidatePreview { .. });
                    let (title_text, cmp_versions): (String, Vec<ClipboardEntry>) = match &target {
                        CompareTarget::Group(gid) => {
                            let t = groups
                                .iter()
                                .find(|g| g.group.id == *gid)
                                .map(|g| g.group.title.clone())
                                .unwrap_or_else(|| "Version Comparison".to_string());
                            (t, revisions.clone())
                        }
                        CompareTarget::CandidatePreview {
                            anchor,
                            candidate,
                            ..
                        } => (
                            "Preview Changes Before Grouping".to_string(),
                            vec![anchor.as_ref().clone(), candidate.as_ref().clone()],
                        ),
                    };

                    // Order chronologically so we can assign Version 1 .. Version N cleanly
                    let mut chrono_versions = cmp_versions.clone();
                    chrono_versions.sort_by(|a, b| a.updated_at.cmp(&b.updated_at).then(a.id.cmp(&b.id)));

                    let version_num_for = |id: i64| -> usize {
                        chrono_versions
                            .iter()
                            .position(|r| r.id == id)
                            .map(|idx| idx + 1)
                            .unwrap_or(1)
                    };

                    let default_prev = chrono_versions.first().map(|r| r.id);
                    let default_curr = chrono_versions.last().map(|r| r.id);

                    let eff_prev = match &target {
                        CompareTarget::CandidatePreview { candidate, .. } => Some(candidate.id),
                        CompareTarget::Group(_) => old_rev_id
                            .read()
                            .filter(|id| cmp_versions.iter().any(|r| r.id == *id))
                            .or(default_prev),
                    };
                    let eff_curr = match &target {
                        CompareTarget::CandidatePreview { anchor, .. } => Some(anchor.id),
                        CompareTarget::Group(_) => new_rev_id
                            .read()
                            .filter(|id| cmp_versions.iter().any(|r| r.id == *id))
                            .or(default_curr),
                    };

                    let prev_entry = eff_prev.and_then(|id| cmp_versions.iter().find(|r| r.id == id)).cloned();
                    let curr_entry = eff_curr.and_then(|id| cmp_versions.iter().find(|r| r.id == id)).cloned();

                    let prev_text = prev_entry.as_ref().and_then(|r| r.text_content.as_deref()).unwrap_or("");
                    let curr_text = curr_entry.as_ref().and_then(|r| r.text_content.as_deref()).unwrap_or("");

                    let (diff_lines, diff_stats) = if cmp_versions.len() >= 2 {
                        compute_line_diff_with_stats(prev_text, curr_text, *ignore_ws.read())
                    } else {
                        (Vec::new(), Default::default())
                    };
                    let sbs_rows = build_side_by_side_rows(&diff_lines);
                    let layout_mode = *diff_layout.read();

                    let preview_cluster_action = if let CompareTarget::CandidatePreview {
                        anchor,
                        candidate_id,
                        cluster_idx,
                        ..
                    } = &target
                    {
                        Some((anchor.as_ref().clone(), *candidate_id, *cluster_idx))
                    } else {
                        None
                    };

                    let mut confirm_from_compare = confirm_cluster.clone();

                    rsx! {
                        div { class: "settings-card vh-compare-card", style: "margin-bottom: 20px;",
                            div { class: "setting-row", style: "margin-bottom: 12px;",
                                div {
                                    h3 { "{title_text}" }
                                    span { class: "setting-desc",
                                        if is_candidate_preview {
                                            "Previewing candidate match against your starting clip before creating a group."
                                        } else {
                                            "Compare any two versions side-by-side or line-by-line."
                                        }
                                    }
                                }
                                div { class: "action-group",
                                    if let Some((anch, cid, cidx)) = preview_cluster_action {
                                        {
                                            let title_val = review_group_titles
                                                .read()
                                                .get(&cidx)
                                                .cloned()
                                                .unwrap_or_else(|| suggest_group_title(&anch.preview_text));
                                            rsx! {
                                                button {
                                                    class: "btn btn-primary",
                                                    onclick: move |_| {
                                                        confirm_from_compare(cidx, anch.clone(), vec![cid], title_val.clone());
                                                    },
                                                    "Add to Version History"
                                                }
                                            }
                                        }
                                    }
                                    button {
                                        class: "btn",
                                        onclick: move |_| compare_target.set(None),
                                        "Close Comparison"
                                    }
                                }
                            }

                            if cmp_versions.len() < 2 {
                                div { class: "empty-state", style: "padding: 20px;",
                                    p { "Need at least 2 versions in this group to compare changes. Use Find Previous Versions on another clip to add more versions." }
                                }
                            } else {
                                // Selectors & controls bar
                                div { class: "vh-compare-controls",
                                    if !is_candidate_preview {
                                        div { class: "vh-selector-pair",
                                            div { class: "vh-selector-box",
                                                label { class: "setting-desc", "Previous Version" }
                                                select {
                                                    class: "select-pill",
                                                    onchange: move |e| old_rev_id.set(e.value().parse::<i64>().ok()),
                                                    for rev in &chrono_versions {
                                                        {
                                                            let vnum = version_num_for(rev.id);
                                                            let t = friendly_timestamp(rev.updated_at);
                                                            rsx! {
                                                                option {
                                                                    value: "{rev.id}",
                                                                    selected: eff_prev == Some(rev.id),
                                                                    "Version {vnum} · {t}"
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            button {
                                                class: "btn",
                                                title: "Swap Previous and Current versions",
                                                onclick: move |_| {
                                                    let a = eff_prev;
                                                    let b = eff_curr;
                                                    old_rev_id.set(b);
                                                    new_rev_id.set(a);
                                                },
                                                "Swap Versions"
                                            }
                                            div { class: "vh-selector-box",
                                                label { class: "setting-desc", "Current Version" }
                                                select {
                                                    class: "select-pill",
                                                    onchange: move |e| new_rev_id.set(e.value().parse::<i64>().ok()),
                                                    for rev in &chrono_versions {
                                                        {
                                                            let vnum = version_num_for(rev.id);
                                                            let t = friendly_timestamp(rev.updated_at);
                                                            rsx! {
                                                                option {
                                                                    value: "{rev.id}",
                                                                    selected: eff_curr == Some(rev.id),
                                                                    "Version {vnum} · {t}"
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    div { class: "action-group",
                                        span { class: "pill diff-stat-added", "+{diff_stats.added_lines} added" }
                                        span { class: "pill diff-stat-removed", "-{diff_stats.removed_lines} removed" }
                                        span { class: "pill", "{diff_stats.unchanged_lines} unchanged" }
                                        button {
                                            class: if *ignore_ws.read() { "chip active" } else { "chip" },
                                            onclick: move |_| {
                                                let v = !*ignore_ws.read();
                                                ignore_ws.set(v);
                                            },
                                            "Ignore Whitespace"
                                        }
                                        div { class: "view-switcher",
                                            button {
                                                class: if layout_mode == DiffLayoutMode::Auto { "view-btn active" } else { "view-btn" },
                                                onclick: move |_| diff_layout.set(DiffLayoutMode::Auto),
                                                "Auto"
                                            }
                                            button {
                                                class: if layout_mode == DiffLayoutMode::SideBySide { "view-btn active" } else { "view-btn" },
                                                onclick: move |_| diff_layout.set(DiffLayoutMode::SideBySide),
                                                "Side-by-Side"
                                            }
                                            button {
                                                class: if layout_mode == DiffLayoutMode::Unified { "view-btn active" } else { "view-btn" },
                                                onclick: move |_| diff_layout.set(DiffLayoutMode::Unified),
                                                "Unified"
                                            }
                                        }
                                    }
                                }

                                // Version summary metadata cards for both sides
                                div { class: "vh-compare-sides-meta",
                                    if let Some(pe) = &prev_entry {
                                        {
                                            let pe_id = pe.id;
                                            let vnum = version_num_for(pe_id);
                                            let ts = friendly_timestamp(pe.updated_at);
                                            let chars = char_count_label(prev_text);
                                            rsx! {
                                                div { class: "vh-side-meta-card",
                                                    div { class: "card-top",
                                                        strong { "Previous Version (v{vnum})" }
                                                        span { class: "card-meta", "{ts} · {chars}" }
                                                    }
                                                    div { class: "action-group", style: "margin-top: 8px;",
                                                        button {
                                                            class: "btn btn-primary",
                                                            onclick: move |_| {
                                                                on_restore_version.call(pe_id);
                                                                feedback_banner.set(Some((
                                                                    true,
                                                                    format!("Restored Version {} to clipboard and recorded in history. All previous versions remain intact.", vnum),
                                                                )));
                                                            },
                                                            "Restore This Version"
                                                        }
                                                        button {
                                                            class: "btn",
                                                            onclick: move |_| {
                                                                on_copy_version.call(pe_id);
                                                                feedback_banner.set(Some((
                                                                    true,
                                                                    format!("Copied Version {} to clipboard.", vnum),
                                                                )));
                                                            },
                                                            "Copy This Version"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    if let Some(ce) = &curr_entry {
                                        {
                                            let ce_id = ce.id;
                                            let vnum = version_num_for(ce_id);
                                            let ts = friendly_timestamp(ce.updated_at);
                                            let chars = char_count_label(curr_text);
                                            rsx! {
                                                div { class: "vh-side-meta-card",
                                                    div { class: "card-top",
                                                        strong { "Current Version (v{vnum})" }
                                                        span { class: "card-meta", "{ts} · {chars}" }
                                                    }
                                                    div { class: "action-group", style: "margin-top: 8px;",
                                                        button {
                                                            class: "btn",
                                                            onclick: move |_| {
                                                                on_restore_version.call(ce_id);
                                                                feedback_banner.set(Some((
                                                                    true,
                                                                    format!("Restored Version {} to clipboard and recorded in history. All previous versions remain intact.", vnum),
                                                                )));
                                                            },
                                                            "Restore This Version"
                                                        }
                                                        button {
                                                            class: "btn",
                                                            onclick: move |_| {
                                                                on_copy_version.call(ce_id);
                                                                feedback_banner.set(Some((
                                                                    true,
                                                                    format!("Copied Version {} to clipboard.", vnum),
                                                                )));
                                                            },
                                                            "Copy This Version"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                if diff_stats.truncated {
                                    div { class: "setting-desc", style: "margin-top: 8px;",
                                        "Showing the first 400 lines per side to keep ClipCraft fast and responsive."
                                    }
                                }

                                if diff_stats.added_lines == 0 && diff_stats.removed_lines == 0 {
                                    div { class: "settings-card", style: "margin-top: 12px; padding: 14px;",
                                        strong { "No differences found" }
                                        p { class: "setting-desc", "Both selected versions contain identical text." }
                                    }
                                } else {
                                    // Side-by-side comparison (shown on wide screens in Auto, or forced in SideBySide)
                                    div {
                                        class: match layout_mode {
                                            DiffLayoutMode::Auto => "diff-container diff-sbs-wrap diff-responsive-desktop",
                                            DiffLayoutMode::SideBySide => "diff-container diff-sbs-wrap",
                                            DiffLayoutMode::Unified => "vh-hidden",
                                        },
                                        div { class: "diff-sbs-header",
                                            span { "Previous Version" }
                                            span { "Current Version" }
                                        }
                                        for (idx, row) in sbs_rows.iter().enumerate() {
                                            {
                                                let left_cls = match row.left_kind {
                                                    DiffKind::Removed => "diff-sbs-cell diff-removed",
                                                    _ => "diff-sbs-cell",
                                                };
                                                let right_cls = match row.right_kind {
                                                    DiffKind::Added => "diff-sbs-cell diff-added",
                                                    _ => "diff-sbs-cell",
                                                };
                                                let left_txt = row.left_text.as_deref().unwrap_or("");
                                                let right_txt = row.right_text.as_deref().unwrap_or("");
                                                rsx! {
                                                    div { class: "diff-sbs-row", key: "sbs-{idx}",
                                                        div { class: "{left_cls}",
                                                            span { class: "diff-ln",
                                                                "{row.left_line_no.map(|n| n.to_string()).unwrap_or_default()}"
                                                            }
                                                            span { class: "diff-sign",
                                                                if row.left_kind == DiffKind::Removed { "-" } else { " " }
                                                            }
                                                            span { class: "diff-txt", "{left_txt}" }
                                                        }
                                                        div { class: "{right_cls}",
                                                            span { class: "diff-ln",
                                                                "{row.right_line_no.map(|n| n.to_string()).unwrap_or_default()}"
                                                            }
                                                            span { class: "diff-sign",
                                                                if row.right_kind == DiffKind::Added { "+" } else { " " }
                                                            }
                                                            span { class: "diff-txt", "{right_txt}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Unified line-by-line comparison (shown on narrow screens in Auto, or forced in Unified)
                                    div {
                                        class: match layout_mode {
                                            DiffLayoutMode::Auto => "diff-container diff-responsive-mobile",
                                            DiffLayoutMode::Unified => "diff-container",
                                            DiffLayoutMode::SideBySide => "vh-hidden",
                                        },
                                        for (idx, line) in diff_lines.iter().enumerate() {
                                            {
                                                let (row_cls, prefix) = match line.kind {
                                                    DiffKind::Added => ("diff-line diff-added", "+"),
                                                    DiffKind::Removed => ("diff-line diff-removed", "-"),
                                                    DiffKind::Unchanged => ("diff-line diff-unchanged", " "),
                                                };
                                                rsx! {
                                                    div { class: "{row_cls}", key: "uni-{idx}",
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
                            }
                        }
                    }
                }
            }

            // Suggested matches review screen ("Possible previous versions")
            if let ScanState::Review { clusters, .. } = scan_state.read().clone() {
                div { class: "settings-card vh-review-section", style: "margin-bottom: 22px;",
                    div { class: "setting-row", style: "margin-bottom: 12px;",
                        div {
                            h2 { class: "vh-section-title", "Possible previous versions" }
                            p { class: "setting-desc",
                                "We found some clipboard entries that may belong to the same document. Review them before creating a version history."
                            }
                        }
                        button {
                            class: "btn",
                            onclick: move |_| scan_state.set(ScanState::Idle),
                            "Dismiss Review"
                        }
                    }

                    for (cluster_idx, cluster) in clusters.iter().enumerate() {
                        {
                            let anchor = cluster.anchor.clone();
                            let anchor_id = anchor.id;
                            let anchor_text = anchor
                                .text_content
                                .as_deref()
                                .unwrap_or(&anchor.preview_text);
                            let anchor_chars = char_count_label(anchor_text);
                            let anchor_time = friendly_timestamp(anchor.updated_at);
                            let anchor_expanded = expanded_full_text_ids.read().contains(&anchor_id);
                            let group_title_val = review_group_titles
                                .read()
                                .get(&cluster_idx)
                                .cloned()
                                .unwrap_or_else(|| cluster.suggested_title.clone());

                            let selected_for_cluster: Vec<i64> = cluster
                                .candidates
                                .iter()
                                .filter(|c| selected_candidate_ids.read().contains(&c.entry.id))
                                .map(|c| c.entry.id)
                                .collect();
                            let selected_count = selected_for_cluster.len();
                            let mut confirm_batch = confirm_cluster.clone();

                            rsx! {
                                div { class: "vh-cluster-box", key: "cl-{anchor_id}",
                                    div { class: "vh-cluster-header",
                                        if anchor.version_group_id.is_some() {
                                            span { class: "pill", "Adding to existing Version History group" }
                                        } else {
                                            div { style: "display: flex; align-items: center; gap: 8px; flex: 1; min-width: 220px;",
                                                label { class: "setting-desc", "Group name:" }
                                                input {
                                                    class: "text-input",
                                                    style: "max-width: 320px;",
                                                    value: "{group_title_val}",
                                                    oninput: move |ev| {
                                                        let mut map = review_group_titles.read().clone();
                                                        map.insert(cluster_idx, ev.value());
                                                        review_group_titles.set(map);
                                                    },
                                                }
                                            }
                                        }
                                        div { class: "action-group",
                                            button {
                                                class: "btn btn-primary",
                                                disabled: selected_count == 0,
                                                onclick: move |_| {
                                                    confirm_batch(
                                                        cluster_idx,
                                                        anchor.clone(),
                                                        selected_for_cluster.clone(),
                                                        group_title_val.clone(),
                                                    );
                                                },
                                                span { "Add Selected ({selected_count}) to Version History" }
                                                ChevronCapsule {}
                                            }
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| {
                                                    let next = match scan_state.read().clone() {
                                                        ScanState::Review { mut clusters, last_entry_id } => {
                                                            if cluster_idx < clusters.len() {
                                                                clusters.remove(cluster_idx);
                                                            }
                                                            if clusters.is_empty() {
                                                                ScanState::Idle
                                                            } else {
                                                                ScanState::Review { clusters, last_entry_id }
                                                            }
                                                        }
                                                        other => other,
                                                    };
                                                    scan_state.set(next);
                                                },
                                                "Ignore Group"
                                            }
                                        }
                                    }

                                    // Anchor card
                                    div { class: "vh-candidate-card vh-anchor-card",
                                        div { class: "card-top",
                                            div { class: "action-group",
                                                span { class: "type-badge badge-text", "Starting Version" }
                                                if let Some(app) = &anchor.source_app {
                                                    span { class: "pill", "{app}" }
                                                }
                                            }
                                            span { class: "card-meta", "{anchor_time} · {anchor_chars}" }
                                        }
                                        if anchor_expanded {
                                            pre { class: "modal-pre", style: "max-height: 220px;", "{anchor_text}" }
                                        } else {
                                            div { class: "card-body", "{anchor.preview_text}" }
                                        }
                                        div { class: "action-group",
                                            button {
                                                class: "btn-icon",
                                                onclick: move |_| {
                                                    let mut set = expanded_full_text_ids.read().clone();
                                                    if !set.insert(anchor_id) {
                                                        set.remove(&anchor_id);
                                                    }
                                                    expanded_full_text_ids.set(set);
                                                },
                                                if anchor_expanded { "Hide Full Text" } else { "View Full Text" }
                                            }
                                        }
                                    }

                                    // Candidate versions list
                                    div { class: "vh-candidates-list",
                                        for cand in &cluster.candidates {
                                            {
                                                let cid = cand.entry.id;
                                                let cand_entry = cand.entry.clone();
                                                let anch_for_cmp = cluster.anchor.clone();
                                                let anch_for_add = cluster.anchor.clone();
                                                let cand_txt = cand.entry.text_content.as_deref().unwrap_or(&cand.entry.preview_text);
                                                let cand_chars = char_count_label(cand_txt);
                                                let cand_time = friendly_timestamp(cand.entry.updated_at);
                                                let pct = (cand.similarity_score * 100.0).round() as i32;
                                                let is_checked = selected_candidate_ids.read().contains(&cid);
                                                let is_expanded = expanded_full_text_ids.read().contains(&cid);
                                                let title_for_single = group_title_val.clone();
                                                let mut confirm_one = confirm_cluster.clone();

                                                rsx! {
                                                    div { class: "vh-candidate-card", key: "cand-{cid}",
                                                        div { class: "card-top",
                                                            div { class: "action-group",
                                                                label { style: "display: inline-flex; align-items: center; gap: 6px; cursor: pointer;",
                                                                    input {
                                                                        r#type: "checkbox",
                                                                        checked: is_checked,
                                                                        onchange: move |ev| {
                                                                            let mut set = selected_candidate_ids.read().clone();
                                                                            if ev.checked() {
                                                                                set.insert(cid);
                                                                            } else {
                                                                                set.remove(&cid);
                                                                            }
                                                                            selected_candidate_ids.set(set);
                                                                        },
                                                                    }
                                                                    span { class: "pill", "{pct}% similar · {cand.reason}" }
                                                                }
                                                                if let Some(app) = &cand.entry.source_app {
                                                                    span { class: "pill", "{app}" }
                                                                }
                                                            }
                                                            span { class: "card-meta", "{cand_time} · {cand_chars}" }
                                                        }

                                                        if is_expanded {
                                                            pre { class: "modal-pre", style: "max-height: 220px;", "{cand_txt}" }
                                                        } else {
                                                            div { class: "card-body", "{cand.entry.preview_text}" }
                                                        }

                                                        div { class: "card-actions",
                                                            div { class: "action-group",
                                                                button {
                                                                    class: "btn btn-primary",
                                                                    onclick: move |_| {
                                                                        confirm_one(
                                                                            cluster_idx,
                                                                            anch_for_add.clone(),
                                                                            vec![cid],
                                                                            title_for_single.clone(),
                                                                        );
                                                                    },
                                                                    "Add to Version History"
                                                                }
                                                                button {
                                                                    class: "btn",
                                                                    onclick: move |_| {
                                                                        compare_target.set(Some(CompareTarget::CandidatePreview {
                                                                            anchor: Box::new(anch_for_cmp.clone()),
                                                                            candidate: Box::new(cand_entry.clone()),
                                                                            cluster_idx,
                                                                            candidate_id: cid,
                                                                        }));
                                                                    },
                                                                    "Compare"
                                                                }
                                                            }
                                                            div { class: "action-group",
                                                                button {
                                                                    class: "btn-icon",
                                                                    onclick: move |_| {
                                                                        let mut set = expanded_full_text_ids.read().clone();
                                                                        if !set.insert(cid) {
                                                                            set.remove(&cid);
                                                                        }
                                                                        expanded_full_text_ids.set(set);
                                                                    },
                                                                    if is_expanded { "Hide Full Text" } else { "View Full Text" }
                                                                }
                                                                button {
                                                                    class: "btn-icon",
                                                                    onclick: move |_| {
                                                                        let mut set = selected_candidate_ids.read().clone();
                                                                        set.remove(&cid);
                                                                        selected_candidate_ids.set(set);
                                                                        let next = match scan_state.read().clone() {
                                                                            ScanState::Review { mut clusters, last_entry_id } => {
                                                                                if let Some(cl) = clusters.get_mut(cluster_idx) {
                                                                                    cl.candidates.retain(|c| c.entry.id != cid);
                                                                                }
                                                                                clusters.retain(|cl| !cl.candidates.is_empty());
                                                                                if clusters.is_empty() {
                                                                                    ScanState::Idle
                                                                                } else {
                                                                                    ScanState::Review { clusters, last_entry_id }
                                                                                }
                                                                            }
                                                                            other => other,
                                                                        };
                                                                        scan_state.set(next);
                                                                    },
                                                                    "Ignore"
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
                }
            }

            // Improved Empty State when no groups exist and user is idle
            if groups.is_empty() && matches!(*scan_state.read(), ScanState::Idle) {
                div { class: "empty-state vh-empty-state",
                    VersionHistoryIllustration {}
                    h3 { "Keep track of your text versions" }
                    p {
                        "Find earlier copies of text, see what changed, and restore an older version whenever you need it."
                    }
                    div { class: "action-group", style: "margin-top: 16px; justify-content: center;",
                        button {
                            class: "btn btn-primary",
                            onclick: move |_| start_scan_empty(None),
                            span { "Find Previous Versions" }
                            ChevronCapsule {}
                        }
                        button {
                            class: "btn",
                            onclick: move |_| {
                                let next = !*show_how_it_works.read();
                                show_how_it_works.set(next);
                            },
                            "How It Works"
                        }
                    }
                }
            } else if !groups.is_empty() {
                // Related Versions List Header & Search
                div { class: "vh-list-header",
                    div { class: "section-heading", style: "margin: 0;",
                        "Related Versions ({groups.len()})"
                    }
                    if groups.len() > 1 {
                        input {
                            class: "text-input",
                            style: "max-width: 280px;",
                            r#type: "search",
                            placeholder: "Search version groups...",
                            value: "{group_search}",
                            oninput: move |ev| group_search.set(ev.value()),
                        }
                    }
                }

                if filtered_groups.is_empty() {
                    div { class: "empty-state", style: "margin-top: 12px;",
                        h3 { "No matching version groups" }
                        p { "Try a different search term or clear the filter." }
                    }
                } else {
                    div { class: "cards-grid", style: "margin-top: 12px; margin-bottom: 20px;",
                        for gs in &filtered_groups {
                            {
                                let gid = gs.group.id;
                                let is_sel = selected_group_id == Some(gid);
                                let is_renaming = *renaming_group_id.read() == Some(gid);
                                let menu_open = *open_menu_group_id.read() == Some(gid);
                                let ver_label = if gs.version_count == 1 {
                                    "1 version".to_string()
                                } else {
                                    format!("{} versions", gs.version_count)
                                };
                                let latest_dt = gs.latest_updated_at.unwrap_or(gs.group.created_at);
                                let latest_str = friendly_timestamp(latest_dt);
                                let latest_id = gs.latest_entry_id;
                                let g_title = gs.group.title.clone();
                                let g_title_for_rename = g_title.clone();
                                let g_title_for_ungroup = g_title.clone();
                                let g_count = gs.version_count;
                                let preview = if gs.latest_preview.trim().is_empty() {
                                    "No text preview available".to_string()
                                } else {
                                    gs.latest_preview.clone()
                                };

                                rsx! {
                                    div {
                                        key: "vg-{gid}",
                                        class: if is_sel { "clip-card is-selected" } else { "clip-card" },
                                        div { class: "card-top",
                                            if is_renaming {
                                                div { style: "display: flex; gap: 6px; width: 100%; align-items: center;",
                                                    input {
                                                        class: "text-input",
                                                        style: "flex: 1;",
                                                        value: "{rename_draft}",
                                                        oninput: move |ev| rename_draft.set(ev.value()),
                                                    }
                                                    button {
                                                        class: "btn btn-primary",
                                                        onclick: move |_| {
                                                            let next_title = rename_draft.read().trim().to_string();
                                                            if !next_title.is_empty() {
                                                                on_rename_group.call((gid, next_title));
                                                                renaming_group_id.set(None);
                                                                feedback_banner.set(Some((true, "Group renamed.".to_string())));
                                                            }
                                                        },
                                                        "Save"
                                                    }
                                                    button {
                                                        class: "btn-icon",
                                                        onclick: move |_| renaming_group_id.set(None),
                                                        "Cancel"
                                                    }
                                                }
                                            } else {
                                                div { style: "min-width: 0;",
                                                    strong { style: "display: block; font-size: 15px;", "{g_title}" }
                                                    div { class: "card-meta", style: "margin-top: 2px;",
                                                        span { "{ver_label}" }
                                                        span { "· Last copied: {latest_str}" }
                                                    }
                                                }
                                            }
                                        }

                                        div {
                                            class: "card-body",
                                            onclick: move |_| {
                                                on_select_group.call(Some(gid));
                                                detail_group_id.set(Some(gid));
                                            },
                                            "{preview}"
                                        }

                                        div { class: "card-actions", style: "flex-wrap: wrap;",
                                            div { class: "action-group",
                                                button {
                                                    class: "btn btn-primary",
                                                    onclick: move |_| {
                                                        old_rev_id.set(None);
                                                        new_rev_id.set(None);
                                                        on_select_group.call(Some(gid));
                                                        detail_group_id.set(Some(gid));
                                                        compare_target.set(Some(CompareTarget::Group(gid)));
                                                    },
                                                    "Compare Versions"
                                                }
                                                button {
                                                    class: "btn",
                                                    onclick: move |_| {
                                                        on_select_group.call(Some(gid));
                                                        detail_group_id.set(Some(gid));
                                                        selected_detail_entry_ids.set(HashSet::new());
                                                    },
                                                    "View History"
                                                }
                                            }
                                            div { class: "action-group",
                                                if let Some(lid) = latest_id {
                                                    button {
                                                        class: "btn-icon",
                                                        onclick: move |_| {
                                                            on_restore_version.call(lid);
                                                            feedback_banner.set(Some((
                                                                true,
                                                                format!("Restored latest version from \"{}\" to clipboard.", g_title),
                                                            )));
                                                        },
                                                        "Restore Latest"
                                                    }
                                                }
                                                button {
                                                    class: "btn-icon",
                                                    onclick: move |_| {
                                                        if menu_open {
                                                            open_menu_group_id.set(None);
                                                        } else {
                                                            open_menu_group_id.set(Some(gid));
                                                        }
                                                    },
                                                    "More Options"
                                                }
                                            }
                                        }

                                        if menu_open {
                                            div { class: "vh-more-menu",
                                                button {
                                                    class: "btn-icon",
                                                    onclick: move |_| {
                                                        rename_draft.set(g_title_for_rename.clone());
                                                        renaming_group_id.set(Some(gid));
                                                        open_menu_group_id.set(None);
                                                    },
                                                    "Rename Group"
                                                }
                                                button {
                                                    class: "btn-icon",
                                                    onclick: move |_| {
                                                        on_select_group.call(Some(gid));
                                                        detail_group_id.set(Some(gid));
                                                        open_menu_group_id.set(None);
                                                    },
                                                    "Remove Individual Version"
                                                }
                                                button {
                                                    class: "btn-icon",
                                                    onclick: move |_| {
                                                        open_menu_group_id.set(None);
                                                        confirm_action.set(Some(ConfirmAction::UngroupAll {
                                                            group_id: gid,
                                                            title: g_title_for_ungroup.clone(),
                                                            count: g_count,
                                                        }));
                                                    },
                                                    "Ungroup Versions"
                                                }
                                                button {
                                                    class: "btn-icon vh-danger-text",
                                                    onclick: move |_| {
                                                        on_select_group.call(Some(gid));
                                                        detail_group_id.set(Some(gid));
                                                        open_menu_group_id.set(None);
                                                    },
                                                    "Delete Selected History Entries"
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

            // Version Group Details Panel
            if let (Some(dgid), Some(summary)) = (*detail_group_id.read(), active_group_summary) {
                if dgid == summary.group.id {
                    {
                        let mut ordered_revs = revisions.clone();
                        ordered_revs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(b.id.cmp(&a.id)));
                        let total = ordered_revs.len();
                        let latest_rev_id = ordered_revs.first().map(|r| r.id);
                        let sel_delete_ids: Vec<i64> = selected_detail_entry_ids
                            .read()
                            .iter()
                            .copied()
                            .filter(|id| ordered_revs.iter().any(|r| r.id == *id))
                            .collect();

                        rsx! {
                            div { class: "settings-card", style: "margin-bottom: 20px;",
                                div { class: "setting-row", style: "margin-bottom: 12px;",
                                    div {
                                        h3 { "{summary.group.title} · {total} versions" }
                                        span { class: "setting-desc",
                                            "Removing a version from this group keeps the original clip safely in your Clipboard Library."
                                        }
                                    }
                                    div { class: "action-group",
                                        if !sel_delete_ids.is_empty() {
                                            button {
                                                class: "btn btn-danger",
                                                onclick: move |_| {
                                                    let count = sel_delete_ids.len();
                                                    confirm_action.set(Some(ConfirmAction::DeleteEntries {
                                                        entry_ids: sel_delete_ids.clone(),
                                                        label: format!("{} selected history entries", count),
                                                    }));
                                                },
                                                "Delete Selected ({sel_delete_ids.len()})"
                                            }
                                        }
                                        button {
                                            class: "btn",
                                            onclick: move |_| detail_group_id.set(None),
                                            "Close Details"
                                        }
                                    }
                                }

                                div { class: "cards-list",
                                    for (idx, rev) in ordered_revs.iter().enumerate() {
                                        {
                                            let rid = rev.id;
                                            let version_num = total - idx;
                                            let badge_label = if idx == 0 {
                                                format!("Version {} · Latest", version_num)
                                            } else if idx + 1 == total {
                                                format!("Version {} · Earliest", version_num)
                                            } else {
                                                format!("Version {}", version_num)
                                            };
                                            let ts = friendly_timestamp(rev.updated_at);
                                            let rel = format_relative_time(rev.updated_at);
                                            let full_txt = rev.text_content.as_deref().unwrap_or(&rev.preview_text);
                                            let chars = char_count_label(full_txt);
                                            let is_expanded = expanded_full_text_ids.read().contains(&rid);
                                            let is_checked = selected_detail_entry_ids.read().contains(&rid);
                                            let preview_snip = rev.preview_text.clone();

                                            rsx! {
                                                div { class: "clip-card", key: "rev-{rid}",
                                                    div { class: "card-top",
                                                        div { class: "action-group",
                                                            input {
                                                                r#type: "checkbox",
                                                                checked: is_checked,
                                                                title: "Select version for permanent deletion",
                                                                onchange: move |ev| {
                                                                    let mut set = selected_detail_entry_ids.read().clone();
                                                                    if ev.checked() {
                                                                        set.insert(rid);
                                                                    } else {
                                                                        set.remove(&rid);
                                                                    }
                                                                    selected_detail_entry_ids.set(set);
                                                                },
                                                            }
                                                            span { class: "type-badge badge-text", "{badge_label}" }
                                                            if let Some(app) = &rev.source_app {
                                                                span { class: "pill", "{app}" }
                                                            }
                                                        }
                                                        span { class: "card-meta", "{ts} ({rel}) · {chars}" }
                                                    }

                                                    if is_expanded {
                                                        pre { class: "modal-pre", style: "max-height: 220px;", "{full_txt}" }
                                                    } else {
                                                        div { class: "card-body", "{rev.preview_text}" }
                                                    }

                                                    div { class: "card-actions", style: "flex-wrap: wrap;",
                                                        div { class: "action-group",
                                                            button {
                                                                class: "btn btn-primary",
                                                                onclick: move |_| {
                                                                    on_restore_version.call(rid);
                                                                    feedback_banner.set(Some((
                                                                        true,
                                                                        format!("Restored Version {} to clipboard and recorded in history. All previous versions remain intact.", version_num),
                                                                    )));
                                                                },
                                                                "Restore This Version"
                                                            }
                                                            button {
                                                                class: "btn",
                                                                onclick: move |_| {
                                                                    on_copy_version.call(rid);
                                                                    feedback_banner.set(Some((
                                                                        true,
                                                                        format!("Copied Version {} to clipboard.", version_num),
                                                                    )));
                                                                },
                                                                "Copy"
                                                            }
                                                            if total >= 2 {
                                                                button {
                                                                    class: "btn",
                                                                    onclick: move |_| {
                                                                        old_rev_id.set(Some(rid));
                                                                        let target_new = latest_rev_id.filter(|&l| l != rid).or(Some(rid));
                                                                        new_rev_id.set(target_new);
                                                                        compare_target.set(Some(CompareTarget::Group(dgid)));
                                                                    },
                                                                    "Compare"
                                                                }
                                                            }
                                                        }
                                                        div { class: "action-group",
                                                            button {
                                                                class: "btn-icon",
                                                                onclick: move |_| {
                                                                    let mut set = expanded_full_text_ids.read().clone();
                                                                    if !set.insert(rid) {
                                                                        set.remove(&rid);
                                                                    }
                                                                    expanded_full_text_ids.set(set);
                                                                },
                                                                if is_expanded { "Hide Full Text" } else { "View Full Text" }
                                                            }
                                                            button {
                                                                class: "btn-icon",
                                                                onclick: move |_| {
                                                                    confirm_action.set(Some(ConfirmAction::RemoveVersion {
                                                                        entry_id: rid,
                                                                        preview: preview_snip.clone(),
                                                                    }));
                                                                },
                                                                "Remove from Group"
                                                            }
                                                            button {
                                                                class: "btn-icon vh-danger-text",
                                                                onclick: move |_| {
                                                                    confirm_action.set(Some(ConfirmAction::DeleteEntries {
                                                                        entry_ids: vec![rid],
                                                                        label: format!("Version {}", version_num),
                                                                    }));
                                                                },
                                                                "Delete Entry"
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
            }

            // Confirmation Modal for destructive or ungrouping actions
            if let Some(action) = confirm_action.read().clone() {
                div {
                    class: "modal-backdrop",
                    onclick: move |_| confirm_action.set(None),
                    div {
                        class: "modal-panel",
                        role: "dialog",
                        "aria-modal": "true",
                        style: "max-width: 480px;",
                        onclick: move |ev| ev.stop_propagation(),
                        div { class: "modal-header",
                            h3 {
                                match &action {
                                    ConfirmAction::RemoveVersion { .. } => "Remove from Version History?",
                                    ConfirmAction::UngroupAll { .. } => "Ungroup Versions?",
                                    ConfirmAction::DeleteEntries { .. } => "Permanently Delete Clipboard Entries?",
                                }
                            }
                            button {
                                class: "btn-icon",
                                onclick: move |_| confirm_action.set(None),
                                "Close"
                            }
                        }
                        div { class: "modal-body",
                            match &action {
                                ConfirmAction::RemoveVersion { preview, .. } => rsx! {
                                    p { "Remove this clip from this version group?" }
                                    p { class: "setting-desc", style: "margin-top: 6px;",
                                        "The original clipboard entry will remain safely in your Clipboard Library."
                                    }
                                    pre { class: "modal-pre", style: "margin-top: 10px; max-height: 110px;", "{preview}" }
                                },
                                ConfirmAction::UngroupAll { title, count, .. } => rsx! {
                                    p { "Ungroup all {count} versions in \"{title}\"?" }
                                    p { class: "setting-desc", style: "margin-top: 6px;",
                                        "This only removes the version group. All underlying clipboard entries stay untouched in your Clipboard Library."
                                    }
                                },
                                ConfirmAction::DeleteEntries { label, .. } => rsx! {
                                    p { "Permanently delete {label}?" }
                                    p { class: "setting-desc vh-danger-text", style: "margin-top: 6px;",
                                        "This permanently deletes the clipboard history entries themselves from your library and cannot be undone."
                                    }
                                },
                            }
                        }
                        div { class: "modal-footer",
                            button {
                                class: "btn",
                                onclick: move |_| confirm_action.set(None),
                                "Cancel"
                            }
                            match action {
                                ConfirmAction::RemoveVersion { entry_id, .. } => rsx! {
                                    button {
                                        class: "btn btn-primary",
                                        onclick: move |_| {
                                            on_ungroup_revision.call(entry_id);
                                            confirm_action.set(None);
                                            feedback_banner.set(Some((
                                                true,
                                                "Removed version from group. Original clipboard entry kept in library.".to_string(),
                                            )));
                                        },
                                        "Remove from Group"
                                    }
                                },
                                ConfirmAction::UngroupAll { group_id, .. } => rsx! {
                                    button {
                                        class: "btn btn-primary",
                                        onclick: move |_| {
                                            on_delete_group.call((group_id, false));
                                            if *detail_group_id.read() == Some(group_id) {
                                                detail_group_id.set(None);
                                            }
                                            if *compare_target.read() == Some(CompareTarget::Group(group_id)) {
                                                compare_target.set(None);
                                            }
                                            confirm_action.set(None);
                                            feedback_banner.set(Some((
                                                true,
                                                "Versions ungrouped. Original clipboard entries kept in library.".to_string(),
                                            )));
                                        },
                                        "Ungroup Versions"
                                    }
                                },
                                ConfirmAction::DeleteEntries { entry_ids, .. } => rsx! {
                                    button {
                                        class: "btn btn-danger",
                                        onclick: move |_| {
                                            let count = entry_ids.len();
                                            on_delete_entries.call(entry_ids.clone());
                                            selected_detail_entry_ids.set(HashSet::new());
                                            confirm_action.set(None);
                                            feedback_banner.set(Some((
                                                true,
                                                format!("Permanently deleted {} clipboard history entry(ies).", count),
                                            )));
                                        },
                                        "Delete Permanently"
                                    }
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}
