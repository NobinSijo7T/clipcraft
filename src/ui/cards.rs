use crate::app::file_inspect::parse_file_uris;
use crate::app::transforms::{detect_code_language, extract_url_domain};
use crate::app::AppService;
use crate::models::{ClipboardEntry, ContentType};
use crate::ui::{format_bytes, format_relative_time, ChevronCapsule};
use dioxus::prelude::*;

#[component]
pub fn ClipboardCard(
    entry: ClipboardEntry,
    is_selected: bool,
    on_copy: EventHandler<i64>,
    on_pin: EventHandler<i64>,
    on_favorite: EventHandler<i64>,
    on_preview: EventHandler<ClipboardEntry>,
    on_delete: EventHandler<i64>,
) -> Element {
    let service = use_context::<AppService>();

    let badge_class = match entry.content_type {
        ContentType::Text => "type-badge badge-text",
        ContentType::Url => "type-badge badge-url",
        ContentType::Image => "type-badge badge-image",
        ContentType::File => "type-badge badge-file",
    };

    let rel_time = format_relative_time(entry.updated_at);
    let source_label = entry
        .source_app
        .clone()
        .unwrap_or_else(|| "System".to_string());

    let entry_id = entry.id;
    let preview_entry = entry.clone();
    let preview_entry2 = entry.clone();
    let preview_entry3 = entry.clone();

    let thumb_uri = entry
        .image
        .as_ref()
        .and_then(|img| service.get_cached_thumbnail_uri(&img.thumbnail_path));

    let code_lang = if entry.content_type == ContentType::Text {
        entry.text_content.as_deref().and_then(detect_code_language)
    } else {
        None
    };

    let url_domain = if entry.content_type == ContentType::Url {
        entry.text_content.as_deref().and_then(extract_url_domain)
    } else {
        None
    };

    let inspected_files = if entry.content_type == ContentType::File {
        entry
            .text_content
            .as_deref()
            .map(parse_file_uris)
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let exp_badge = entry.expires_at.map(|exp| {
        let secs = (exp - chrono::Utc::now()).num_seconds();
        if secs <= 0 {
            "Expiring".to_string()
        } else if secs < 60 {
            format!("Exp {}s", secs)
        } else if secs < 3600 {
            format!("Exp {}m", secs / 60)
        } else {
            format!("Exp {}h", secs / 3600)
        }
    });

    rsx! {
        div { class: if is_selected { "clip-card is-selected" } else { "clip-card" },
            div { class: "card-top",
                div { style: "display: flex; align-items: center; gap: 6px; flex-wrap: wrap;",
                    span { class: "{badge_class}", "{entry.content_type.label()}" }
                    if let Some(lang) = code_lang {
                        span { class: "code-lang-pill", "{lang}" }
                    }
                    if let Some(exp_lbl) = exp_badge {
                        span { class: "sensitive-badge", "{exp_lbl}" }
                    }
                    if entry.is_sensitive {
                        span { class: "sensitive-badge", "Sensitive" }
                    }
                }
                div { class: "card-meta",
                    span { "{source_label}" }
                    span { "{rel_time}" }
                }
            }

            if let Some(img) = &entry.image {
                div {
                    class: "card-thumb-wrap",
                    onclick: move |_| on_preview.call(preview_entry.clone()),
                    if let Some(uri) = thumb_uri {
                        img {
                            class: "card-thumb",
                            src: "{uri}",
                            alt: "Clipboard image",
                        }
                    } else {
                        div { style: "padding: 18px; text-align: center; font-size: 12px; color: var(--text-secondary);",
                            "Image file missing"
                        }
                    }
                    div { class: "card-img-info",
                        span { "{img.width} × {img.height}" }
                        span { "{format_bytes(img.byte_size)}" }
                    }
                }
            } else if !inspected_files.is_empty() {
                div {
                    class: "card-body",
                    onclick: move |_| on_preview.call(preview_entry2.clone()),
                    for f in inspected_files.iter().take(3) {
                        div {
                            key: "cf-{f.file_name}",
                            style: "display: flex; justify-content: space-between; align-items: center; gap: 8px; font-size: 13px; margin-bottom: 4px;",
                            span { style: "display: inline-flex; align-items: center; gap: 6px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                                svg {
                                    "aria-hidden": "true",
                                    width: "14",
                                    height: "14",
                                    view_box: "0 0 16 16",
                                    fill: "none",
                                    if f.is_dir {
                                        path {
                                            d: "M1.5 3.5h4.5l1.5 1.5h7v7.5h-13z",
                                            stroke: "currentColor",
                                            stroke_width: "1.4",
                                            stroke_linejoin: "round",
                                        }
                                    } else {
                                        path {
                                            d: "M3.5 2h6l3 3v9h-9z",
                                            stroke: "currentColor",
                                            stroke_width: "1.4",
                                            stroke_linejoin: "round",
                                        }
                                    }
                                }
                                "{f.file_name}"
                            }
                            span { class: "card-meta",
                                if let Some(sz) = f.byte_size {
                                    "{format_bytes(sz)}"
                                } else if f.exists {
                                    "Dir"
                                } else {
                                    "Missing"
                                }
                            }
                        }
                    }
                    if inspected_files.len() > 3 {
                        div { class: "setting-desc", "+{inspected_files.len() - 3} more files" }
                    }
                }
            } else if code_lang.is_some() {
                div {
                    class: "card-body card-code",
                    onclick: move |_| on_preview.call(preview_entry2.clone()),
                    "{entry.preview_text}"
                }
            } else {
                div {
                    class: if entry.content_type == ContentType::Url { "card-body card-url" } else { "card-body" },
                    onclick: move |_| on_preview.call(preview_entry2.clone()),
                    if let Some(dom) = url_domain {
                        div { style: "font-size: 11.5px; color: var(--text-secondary); margin-bottom: 3px; text-decoration: none;",
                            "{dom}"
                        }
                    }
                    "{entry.preview_text}"
                }
            }

            if !entry.tags.is_empty() {
                div { class: "tag-row",
                    for t in &entry.tags {
                        span { class: "tag-pill", key: "ctag-{t.id}", "#{t.name}" }
                    }
                }
            }

            div { class: "card-actions",
                div { class: "action-group",
                    button {
                        class: "btn btn-primary",
                        onclick: move |_| on_copy.call(entry_id),
                        span { "Copy" }
                        ChevronCapsule {}
                    }
                    button {
                        class: if entry.is_pinned { "btn-icon is-active" } else { "btn-icon" },
                        title: if entry.is_pinned { "Unpin" } else { "Pin" },
                        onclick: move |_| on_pin.call(entry_id),
                        if entry.is_pinned { "Pinned" } else { "Pin" }
                    }
                    button {
                        class: if entry.is_favorite { "btn-icon is-active" } else { "btn-icon" },
                        title: if entry.is_favorite { "Remove favorite" } else { "Favorite" },
                        onclick: move |_| on_favorite.call(entry_id),
                        if entry.is_favorite { "Starred" } else { "Star" }
                    }
                }

                div { class: "action-group",
                    button {
                        class: "btn-icon",
                        onclick: move |_| on_preview.call(preview_entry3.clone()),
                        "View"
                    }
                    button {
                        class: "btn-icon",
                        onclick: move |_| on_delete.call(entry_id),
                        "Delete"
                    }
                }
            }
        }
    }
}
