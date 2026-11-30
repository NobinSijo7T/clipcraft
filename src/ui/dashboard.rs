use crate::models::{ClipboardEntry, ViewMode};
use crate::ui::cards::ClipboardCard;
use crate::ui::sidebar::NavSection;
use crate::ui::{HorizonStripes, PixelSproutMark};
use dioxus::prelude::*;

#[component]
pub fn Dashboard(
    section: NavSection,
    entries: Vec<ClipboardEntry>,
    smart_search: bool,
    search_text: String,
    selected_index: Option<usize>,
    has_more: bool,
    view_mode: ViewMode,
    private_mode: bool,
    monitoring_paused: bool,
    on_copy: EventHandler<i64>,
    on_pin: EventHandler<i64>,
    on_favorite: EventHandler<i64>,
    on_preview: EventHandler<ClipboardEntry>,
    on_find_versions: EventHandler<ClipboardEntry>,
    on_delete: EventHandler<i64>,
    on_load_more: EventHandler<()>,
    on_clear_history: EventHandler<()>,
) -> Element {
    let (title, subtitle) = match section {
        NavSection::All => (
            "Clipboard Library",
            "Everything you copy, organized and searchable locally.",
        ),
        NavSection::Pinned => (
            "Pinned Clips",
            "Important snippets and images kept separate from normal history.",
        ),
        NavSection::Favorites => ("Favorites", "Your starred clipboard items for quick reuse."),
        _ => ("", ""),
    };

    let show_split_pinned = section == NavSection::All;
    let pinned_items: Vec<ClipboardEntry> = if show_split_pinned {
        entries.iter().filter(|e| e.is_pinned).cloned().collect()
    } else {
        Vec::new()
    };
    let regular_items: Vec<ClipboardEntry> = if show_split_pinned {
        entries.iter().filter(|e| !e.is_pinned).cloned().collect()
    } else {
        entries.clone()
    };

    let container_class = if view_mode == ViewMode::Grid {
        "cards-grid"
    } else {
        "cards-list"
    };

    let has_pinned = !pinned_items.is_empty();
    let has_regular = !regular_items.is_empty();

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "{title}" }
                    p { class: "editorial-subtitle", "{subtitle}" }
                }
                if section == NavSection::All && (has_pinned || has_regular) {
                    button {
                        class: "btn btn-danger",
                        onclick: move |_| on_clear_history.call(()),
                        "Clear Unpinned History"
                    }
                }
            }

            if private_mode {
                div {
                    class: "settings-card",
                    style: "margin-bottom: 18px; background: var(--accent-peach-soft); border-color: var(--accent-peach);",
                    div { class: "setting-row",
                        span { style: "font-weight: 600;", "Private Mode is active" }
                        span { class: "setting-desc", "New clipboard changes are not being recorded." }
                    }
                }
            } else if monitoring_paused {
                div {
                    class: "settings-card",
                    style: "margin-bottom: 18px; background: var(--accent-yellow-soft); border-color: var(--accent-yellow);",
                    div { class: "setting-row",
                        span { style: "font-weight: 600;", "Clipboard monitoring is paused" }
                        span { class: "setting-desc", "Resume monitoring from the Settings Menu to capture new items." }
                    }
                }
            }

            if show_split_pinned && has_pinned {
                div { class: "section-heading", "Pinned ({pinned_items.len()})" }
                div { class: "{container_class}",
                    for item in pinned_items {
                        ClipboardCard {
                            key: "pin-{item.id}",
                            entry: item.clone(),
                            is_selected: false,
                            on_copy: move |id| on_copy.call(id),
                            on_pin: move |id| on_pin.call(id),
                            on_favorite: move |id| on_favorite.call(id),
                            on_preview: move |e| on_preview.call(e),
                            on_find_versions: move |e| on_find_versions.call(e),
                            on_delete: move |id| on_delete.call(id),
                        }
                    }
                }
            }

            if show_split_pinned && has_regular {
                div { class: "section-heading", "Recent History ({regular_items.len()})" }
            }

            if !has_regular && (!show_split_pinned || !has_pinned) {
                div { class: "empty-state",
                    PixelSproutMark {}
                    if smart_search && !search_text.trim().is_empty() {
                        h3 { "No matching results" }
                        p { "Try describing what you're looking for differently." }
                    } else {
                        h3 { "No clipboard items here yet" }
                        p { "Copy text, links, files, or capture a screenshot and it will appear here automatically." }
                    }
                }
            } else if has_regular {
                div { class: "{container_class}",
                    for (idx, item) in regular_items.into_iter().enumerate() {
                        ClipboardCard {
                            key: "reg-{item.id}",
                            entry: item.clone(),
                            is_selected: selected_index == Some(idx),
                            on_copy: move |id| on_copy.call(id),
                            on_pin: move |id| on_pin.call(id),
                            on_favorite: move |id| on_favorite.call(id),
                            on_preview: move |e| on_preview.call(e),
                            on_find_versions: move |e| on_find_versions.call(e),
                            on_delete: move |id| on_delete.call(id),
                        }
                    }
                }
            }

            if has_more {
                div { style: "display: flex; justify-content: center; margin-top: 22px;",
                    button {
                        class: "btn",
                        onclick: move |_| on_load_more.call(()),
                        "Load More Entries"
                    }
                }
            }

            HorizonStripes {}
        }
    }
}
