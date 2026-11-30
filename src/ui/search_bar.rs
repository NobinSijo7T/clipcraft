use crate::models::{ContentType, DateFilter, SortOrder, ViewMode};
use dioxus::prelude::*;

#[component]
pub fn SearchBar(
    search_text: String,
    type_filter: Option<ContentType>,
    date_filter: DateFilter,
    sort_order: SortOrder,
    view_mode: ViewMode,
    smart_search: bool,
    smart_search_available: bool,
    smart_search_loading: bool,
    smart_search_error: Option<String>,
    on_search: EventHandler<String>,
    on_type_change: EventHandler<Option<ContentType>>,
    on_date_change: EventHandler<DateFilter>,
    on_sort_change: EventHandler<SortOrder>,
    on_view_change: EventHandler<ViewMode>,
    on_smart_search: EventHandler<bool>,
) -> Element {
    rsx! {
        div { class: "topbar",
            div { class: "search-row",
                div { class: "search-box",
                    svg {
                        "aria-hidden": "true",
                        width: "15",
                        height: "15",
                        view_box: "0 0 16 16",
                        fill: "none",
                        style: "color: var(--color-muted); flex-shrink: 0;",
                        circle {
                            cx: "7",
                            cy: "7",
                            r: "4.75",
                            stroke: "currentColor",
                            stroke_width: "1.5",
                        }
                        path {
                            d: "M10.5 10.5L14 14",
                            stroke: "currentColor",
                            stroke_width: "1.5",
                            stroke_linecap: "round",
                        }
                    }
                    input {
                        class: "search-input",
                        r#type: "text",
                        "aria-label": "Search clipboard history",
                        placeholder: "Search",
                        value: "{search_text}",
                        oninput: move |ev| on_search.call(ev.value()),
                    }
                    if !search_text.is_empty() {
                        button {
                            class: "btn-icon",
                            "aria-label": "Clear search",
                            onclick: move |_| on_search.call(String::new()),
                            "Clear"
                        }
                    }
                    button {
                        class: if smart_search { "smart-search-chip active" } else { "smart-search-chip" },
                        r#type: "button",
                        title: if smart_search_available { "Find results by meaning, not just exact words" } else { "Smart Search model is unavailable" },
                        "aria-label": "Smart Search",
                        "aria-pressed": if smart_search { "true" } else { "false" },
                        disabled: !smart_search_available,
                        onclick: move |_| on_smart_search.call(!smart_search),
                        if smart_search_loading { span { class: "smart-search-spinner", "⟳" } }
                        else { span { "✦" } }
                        " Smart Search"
                    }
                }
                if let Some(error) = smart_search_error {
                    div { class: "smart-search-error", role: "status",
                        span { "{error}" }
                        button { class: "btn-link", r#type: "button", onclick: move |_| on_smart_search.call(true), "Retry" }
                    }
                } else if !smart_search_available {
                    div { class: "smart-search-error", role: "status", "Smart Search is unavailable because its local model files are missing." }
                }
                div { class: "view-switcher",
                    button {
                        class: if view_mode == ViewMode::Grid { "view-btn active" } else { "view-btn" },
                        "aria-pressed": if view_mode == ViewMode::Grid { "true" } else { "false" },
                        onclick: move |_| on_view_change.call(ViewMode::Grid),
                        "Grid"
                    }
                    button {
                        class: if view_mode == ViewMode::List { "view-btn active" } else { "view-btn" },
                        "aria-pressed": if view_mode == ViewMode::List { "true" } else { "false" },
                        onclick: move |_| on_view_change.call(ViewMode::List),
                        "List"
                    }
                }
            }

            div { class: "filter-row",
                div { class: "chip-group",
                    button {
                        class: if type_filter.is_none() { "chip active" } else { "chip" },
                        onclick: move |_| on_type_change.call(None),
                        "All Types"
                    }
                    button {
                        class: if type_filter == Some(ContentType::Text) { "chip active" } else { "chip" },
                        onclick: move |_| on_type_change.call(Some(ContentType::Text)),
                        "Text"
                    }
                    button {
                        class: if type_filter == Some(ContentType::Url) { "chip active" } else { "chip" },
                        onclick: move |_| on_type_change.call(Some(ContentType::Url)),
                        "Links"
                    }
                    button {
                        class: if type_filter == Some(ContentType::Image) { "chip active" } else { "chip" },
                        onclick: move |_| on_type_change.call(Some(ContentType::Image)),
                        "Images"
                    }
                    button {
                        class: if type_filter == Some(ContentType::File) { "chip active" } else { "chip" },
                        onclick: move |_| on_type_change.call(Some(ContentType::File)),
                        "Files"
                    }
                }

                div { style: "display: flex; gap: 8px; align-items: center;",
                    select {
                        class: "select-pill",
                        onchange: move |ev| {
                            let next = match ev.value().as_str() {
                                "oldest" => SortOrder::Oldest,
                                "most_used" => SortOrder::MostUsed,
                                _ => SortOrder::Newest,
                            };
                            on_sort_change.call(next);
                        },
                        option { value: "newest", selected: sort_order == SortOrder::Newest, "Newest first" }
                        option { value: "oldest", selected: sort_order == SortOrder::Oldest, "Oldest first" }
                        option { value: "most_used", selected: sort_order == SortOrder::MostUsed, "Most used" }
                    }

                    select {
                        class: "select-pill",
                        onchange: move |ev| {
                            let next = match ev.value().as_str() {
                                "today" => DateFilter::Today,
                                "7d" => DateFilter::Last7Days,
                                "30d" => DateFilter::Last30Days,
                                _ => DateFilter::All,
                            };
                            on_date_change.call(next);
                        },
                        option { value: "all", selected: date_filter == DateFilter::All, "Any time" }
                        option { value: "today", selected: date_filter == DateFilter::Today, "Last 24 hours" }
                        option { value: "7d", selected: date_filter == DateFilter::Last7Days, "Last 7 days" }
                        option { value: "30d", selected: date_filter == DateFilter::Last30Days, "Last 30 days" }
                    }
                }
            }
        }
    }
}
