use crate::app::transforms::{
    apply_transform, detect_code_language, extract_url_domain, fetch_url_title, TextTransform,
};
use crate::models::{ClipboardEntry, ContentType, Folder, Tag};
use crate::ui::{file_to_data_uri, format_bytes};
use dioxus::prelude::*;

#[component]
pub fn PreviewModal(
    entry: ClipboardEntry,
    folders: Vec<Folder>,
    all_tags: Vec<Tag>,
    on_close: EventHandler<()>,
    on_copy: EventHandler<i64>,
    on_copy_text: EventHandler<String>,
    on_replace_text: EventHandler<(i64, String)>,
    on_pin: EventHandler<i64>,
    on_favorite: EventHandler<i64>,
    on_assign_folder: EventHandler<(i64, Option<i64>)>,
    on_add_tag: EventHandler<(i64, String)>,
    on_remove_tag: EventHandler<(i64, i64)>,
    on_delete: EventHandler<i64>,
) -> Element {
    let entry_id = entry.id;
    let created_str = entry.created_at.format("%Y-%m-%d %H:%M:%S UTC").to_string();

    let full_img_uri = entry
        .image
        .as_ref()
        .and_then(|img| file_to_data_uri(&img.original_path, &img.mime_type));

    let original_text = entry
        .text_content
        .clone()
        .unwrap_or_else(|| entry.preview_text.clone());

    let mut transformed_text = use_signal(|| Option::<String>::None);
    let mut url_title = use_signal(|| Option::<Result<String, String>>::None);
    let mut tag_input = use_signal(String::new);

    let code_lang = if entry.content_type == ContentType::Text {
        detect_code_language(&original_text)
    } else {
        None
    };

    let url_domain = if entry.content_type == ContentType::Url {
        extract_url_domain(&original_text)
    } else {
        None
    };

    let displayed_text = transformed_text
        .read()
        .clone()
        .unwrap_or_else(|| original_text.clone());

    let transforms = [
        TextTransform::Uppercase,
        TextTransform::Lowercase,
        TextTransform::Capitalize,
        TextTransform::TrimWhitespace,
        TextTransform::RemoveBlankLines,
        TextTransform::SortLines,
    ];

    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| on_close.call(()),
            div {
                class: "modal-panel",
                onclick: move |ev| ev.stop_propagation(),
                div { class: "modal-header",
                    div {
                        div { style: "display: flex; align-items: center; gap: 8px;",
                            h3 { "{entry.content_type.label()} Preview" }
                            if let Some(lang) = code_lang {
                                span { class: "code-lang-pill", "{lang}" }
                            }
                            if entry.is_sensitive {
                                span { class: "sensitive-badge", "Sensitive" }
                            }
                        }
                        div { class: "setting-desc",
                            "Captured {created_str} · {format_bytes(entry.byte_size)} · Used {entry.access_count}×"
                        }
                    }
                    button {
                        class: "btn",
                        onclick: move |_| on_close.call(()),
                        "Close"
                    }
                }

                div { class: "modal-body",
                    // Folder & Tag organization row
                    div { style: "display: flex; gap: 10px; flex-wrap: wrap; align-items: center; margin-bottom: 14px;",
                        select {
                            class: "select-pill",
                            onchange: move |ev| {
                                let fid = ev.value().parse::<i64>().ok();
                                on_assign_folder.call((entry_id, fid));
                            },
                            option { value: "", selected: entry.folder_id.is_none(), "No Folder" }
                            for f in &folders {
                                option {
                                    value: "{f.id}",
                                    selected: entry.folder_id == Some(f.id),
                                    "{f.name}"
                                }
                            }
                        }

                        div { style: "display: flex; gap: 6px; align-items: center;",
                            input {
                                class: "text-input",
                                style: "padding: 5px 10px; font-size: 12px; width: 150px;",
                                r#type: "text",
                                placeholder: "Add tag...",
                                value: "{tag_input}",
                                oninput: move |ev| tag_input.set(ev.value()),
                            }
                            button {
                                class: "btn",
                                onclick: move |_| {
                                    let t = tag_input.read().trim().to_string();
                                    if !t.is_empty() {
                                        on_add_tag.call((entry_id, t));
                                        tag_input.set(String::new());
                                    }
                                },
                                "+ Tag"
                            }
                        }

                        div { class: "tag-row",
                            for t in &entry.tags {
                                {
                                    let tid = t.id;
                                    rsx! {
                                        span { class: "exclusion-tag", key: "mtag-{tid}",
                                            "#{t.name}"
                                            button {
                                                class: "btn-icon",
                                                style: "padding: 0 4px;",
                                                onclick: move |_| on_remove_tag.call((entry_id, tid)),
                                                "×"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if let Some(img) = &entry.image {
                        if let Some(uri) = full_img_uri {
                            img {
                                class: "modal-full-img",
                                src: "{uri}",
                                alt: "Full clipboard image",
                            }
                        } else {
                            div { class: "empty-state", "Original image file could not be loaded." }
                        }
                        div {
                            class: "setting-desc",
                            style: "margin-top: 14px; text-align: center;",
                            "{img.width} × {img.height} · {img.mime_type} · {format_bytes(img.byte_size)}"
                        }
                    } else {
                        if entry.content_type == ContentType::Url {
                            div { style: "display: flex; align-items: center; justify-content: space-between; margin-bottom: 10px; gap: 10px;",
                                if let Some(dom) = url_domain {
                                    span { class: "code-lang-pill", "Domain: {dom}" }
                                }
                                button {
                                    class: "btn",
                                    onclick: move |_| {
                                        let u = original_text.clone();
                                        spawn(async move {
                                            let res = fetch_url_title(&u);
                                            url_title.set(Some(res));
                                        });
                                    },
                                    "Fetch Page Title"
                                }
                            }
                            if let Some(res) = url_title.read().as_ref() {
                                div {
                                    class: "setting-desc",
                                    style: "margin-bottom: 10px;",
                                    match res {
                                        Ok(title) => format!("Title: {}", title),
                                        Err(err) => format!("Preview unavailable: {}", err),
                                    }
                                }
                            }
                        }

                        if entry.content_type == ContentType::Text {
                            div { class: "transform-bar",
                                for tr in transforms {
                                    {
                                        let src = displayed_text.clone();
                                        rsx! {
                                            button {
                                                class: "chip",
                                                onclick: move |_| {
                                                    transformed_text.set(Some(apply_transform(&src, tr)));
                                                },
                                                "{tr.label()}"
                                            }
                                        }
                                    }
                                }
                                if transformed_text.read().is_some() {
                                    button {
                                        class: "chip",
                                        onclick: move |_| transformed_text.set(None),
                                        "Reset"
                                    }
                                }
                            }
                        }

                        pre {
                            class: if entry.content_type == ContentType::Url { "modal-pre card-url" } else { "modal-pre" },
                            "{displayed_text}"
                        }
                    }
                }

                div { class: "modal-footer",
                    div { class: "action-group",
                        if let Some(t_text) = transformed_text.read().clone() {
                            button {
                                class: "btn btn-primary",
                                onclick: move |_| on_copy_text.call(t_text.clone()),
                                "Copy Transformed"
                            }
                            button {
                                class: "btn",
                                onclick: move |_| {
                                    let t = transformed_text.read().clone().unwrap_or_default();
                                    on_replace_text.call((entry_id, t));
                                    transformed_text.set(None);
                                },
                                "Replace Original"
                            }
                        } else {
                            button {
                                class: "btn btn-primary",
                                onclick: move |_| on_copy.call(entry_id),
                                "Copy to Clipboard"
                            }
                        }
                        button {
                            class: "btn",
                            onclick: move |_| on_pin.call(entry_id),
                            if entry.is_pinned { "Unpin" } else { "Pin" }
                        }
                        button {
                            class: "btn",
                            onclick: move |_| on_favorite.call(entry_id),
                            if entry.is_favorite { "Unfavorite" } else { "Favorite" }
                        }
                    }
                    button {
                        class: "btn btn-danger",
                        onclick: move |_| {
                            on_delete.call(entry_id);
                            on_close.call(());
                        },
                        "Delete Entry"
                    }
                }
            }
        }
    }
}
