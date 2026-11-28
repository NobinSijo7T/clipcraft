use crate::app::file_inspect::parse_file_uris;
use crate::app::inspector::{
    base64_decode, base64_encode, detect_format, escape_string, format_json_pretty, format_sql,
    format_xml, markdown_to_safe_html, minify_json, parse_csv_table, parse_hex_color,
    sanitize_html, unescape_string, url_decode, url_encode, DetectedFormat,
};
use crate::app::redaction::{apply_redactions_to_file, RedactionKind, RedactionRectPct};
use crate::app::transforms::{apply_transform, extract_url_domain, fetch_url_title, TextTransform};
use crate::models::{ClipboardEntry, ContentType, Folder, Tag, Workspace};
use crate::ui::{file_to_data_uri, format_bytes};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use dioxus::prelude::*;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InspectorTab {
    Source,
    Preview,
    Tools,
}

#[component]
pub fn PreviewModal(
    entry: ClipboardEntry,
    folders: Vec<Folder>,
    all_tags: Vec<Tag>,
    workspaces: Vec<Workspace>,
    similar_candidates: Vec<(ClipboardEntry, f32)>,
    on_close: EventHandler<()>,
    on_copy: EventHandler<i64>,
    on_copy_text: EventHandler<String>,
    on_replace_text: EventHandler<(i64, String)>,
    on_save_as_new: EventHandler<String>,
    on_pin: EventHandler<i64>,
    on_favorite: EventHandler<i64>,
    on_assign_folder: EventHandler<(i64, Option<i64>)>,
    on_assign_workspace: EventHandler<(i64, i64)>,
    on_set_expiry: EventHandler<(i64, Option<i64>)>,
    on_add_tag: EventHandler<(i64, String)>,
    on_remove_tag: EventHandler<(i64, i64)>,
    on_find_similar: EventHandler<i64>,
    on_group_versions: EventHandler<(Vec<i64>, String)>,
    on_save_redacted_image: EventHandler<Vec<u8>>,
    on_delete: EventHandler<i64>,
) -> Element {
    let _ = &all_tags;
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
    let mut inspect_error = use_signal(|| Option::<String>::None);
    let mut url_title = use_signal(|| Option::<Result<String, String>>::None);
    let mut tag_input = use_signal(String::new);
    let mut active_tab = use_signal(|| InspectorTab::Source);
    let mut allow_remote_html = use_signal(|| false);
    let mut show_similar = use_signal(|| false);

    // Screenshot redaction state (Undo/Redo stack)
    let mut redact_open = use_signal(|| false);
    let mut redact_regions = use_signal(Vec::<RedactionRectPct>::new);
    let mut redact_redo = use_signal(Vec::<RedactionRectPct>::new);
    let mut redact_bytes = use_signal(|| Option::<Vec<u8>>::None);
    let mut redact_kind = use_signal(|| RedactionKind::Pixelate);
    let mut rx_pct = use_signal(|| String::from("10"));
    let mut ry_pct = use_signal(|| String::from("10"));
    let mut rw_pct = use_signal(|| String::from("40"));
    let mut rh_pct = use_signal(|| String::from("20"));

    let displayed_text = transformed_text
        .read()
        .clone()
        .unwrap_or_else(|| original_text.clone());

    let detected_fmt = if entry.content_type != ContentType::Image {
        Some(detect_format(&displayed_text))
    } else {
        None
    };

    let url_domain = if entry.content_type == ContentType::Url {
        extract_url_domain(&original_text)
    } else {
        None
    };

    let has_rich_preview = matches!(
        detected_fmt,
        Some(
            DetectedFormat::HexColor
                | DetectedFormat::Csv
                | DetectedFormat::Markdown
                | DetectedFormat::Html
        )
    );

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
                        div { style: "display: flex; align-items: center; gap: 8px; flex-wrap: wrap;",
                            h3 { "{entry.content_type.label()} Inspector" }
                            if let Some(fmt) = detected_fmt {
                                span { class: "code-lang-pill", "{fmt.label()}" }
                            }
                            if entry.is_sensitive {
                                span { class: "sensitive-badge", "Sensitive" }
                            }
                        }
                        div { class: "setting-desc", style: "display: flex; gap: 12px; flex-wrap: wrap;",
                            span { "Captured {created_str}" }
                            span { "{format_bytes(entry.byte_size)}" }
                            span { "Used {entry.access_count} times" }
                        }
                    }
                    div { class: "action-group",
                        if entry.content_type != ContentType::Image {
                            button {
                                class: if *show_similar.read() { "btn btn-primary" } else { "btn" },
                                onclick: move |_| {
                                    let next = !*show_similar.read();
                                    show_similar.set(next);
                                    if next {
                                        on_find_similar.call(entry_id);
                                    }
                                },
                                "Find Similar"
                            }
                        }
                        button {
                            class: "btn",
                            onclick: move |_| on_close.call(()),
                            "Close"
                        }
                    }
                }

                div { class: "modal-body",
                    // Workspace, Folder & Tag organization row
                    div { style: "display: flex; gap: 10px; flex-wrap: wrap; align-items: center; margin-bottom: 14px;",
                        select {
                            class: "select-pill",
                            title: "Workspace",
                            onchange: move |ev| {
                                if let Ok(wid) = ev.value().parse::<i64>() {
                                    on_assign_workspace.call((entry_id, wid));
                                }
                            },
                            for ws in &workspaces {
                                option {
                                    value: "{ws.id}",
                                    selected: entry.workspace_id == ws.id,
                                    "WS: {ws.name}"
                                }
                            }
                        }

                        select {
                            class: "select-pill",
                            title: "Folder",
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

                        select {
                            class: "select-pill",
                            title: "Auto-expire entry",
                            onchange: move |ev| {
                                let secs = ev.value().parse::<i64>().ok();
                                on_set_expiry.call((entry_id, secs));
                            },
                            option { value: "", selected: entry.expires_at.is_none(), "Expires: Never" }
                            option { value: "30", "Expire in 30s" }
                            option { value: "60", "Expire in 1m" }
                            option { value: "300", "Expire in 5m" }
                            option { value: "900", "Expire in 15m" }
                            option { value: "3600", "Expire in 1h" }
                            option { value: "86400", "Expire in 24h" }
                        }

                        div { style: "display: flex; gap: 6px; align-items: center;",
                            input {
                                class: "text-input",
                                style: "padding: 5px 10px; font-size: 12px; width: 140px;",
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

                    if *show_similar.read() {
                        div {
                            class: "settings-card",
                            style: "margin-bottom: 14px; padding: 12px;",
                            div { style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 8px;",
                                strong { "Similar Revisions in Workspace" }
                                if !similar_candidates.is_empty() {
                                    {
                                        let mut ids = vec![entry_id];
                                        ids.extend(similar_candidates.iter().map(|(c, _)| c.id));
                                        let default_title = entry
                                            .preview_text
                                            .lines()
                                            .next()
                                            .unwrap_or("Revision Group")
                                            .chars()
                                            .take(40)
                                            .collect::<String>();
                                        rsx! {
                                            button {
                                                class: "btn btn-primary",
                                                onclick: move |_| {
                                                    on_group_versions.call((ids.clone(), default_title.clone()));
                                                    show_similar.set(false);
                                                },
                                                "Group into Version History"
                                            }
                                        }
                                    }
                                }
                            }
                            if similar_candidates.is_empty() {
                                div { class: "setting-desc", "No similar text entries (≥40% overlap) found in this workspace." }
                            } else {
                                div { style: "display: flex; flex-direction: column; gap: 6px; max-height: 150px; overflow-y: auto;",
                                    for (cand, score) in &similar_candidates {
                                        div {
                                            key: "sim-{cand.id}",
                                            style: "display: flex; justify-content: space-between; gap: 8px; font-size: 12px;",
                                            span { style: "overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                                                "#{cand.id}: {cand.preview_text}"
                                            }
                                            span { class: "pill", "{(score * 100.0).round() as i32}% match" }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if let Some(img) = &entry.image {
                        {
                            let preview_uri = redact_bytes
                                .read()
                                .as_ref()
                                .map(|b| format!("data:image/png;base64,{}", STANDARD.encode(b)))
                                .or(full_img_uri);
                            let orig_path_str = img.original_path.clone();
                            let orig_path_undo = orig_path_str.clone();
                            let orig_path_redo = orig_path_str.clone();
                            let can_undo = !redact_regions.read().is_empty();
                            let can_redo = !redact_redo.read().is_empty();
                            rsx! {
                                div { style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 10px;",
                                    span { class: "setting-desc", style: "display: flex; gap: 10px;",
                                        span { "{img.width} × {img.height}" }
                                        span { "{img.mime_type}" }
                                        span { "{format_bytes(img.byte_size)}" }
                                    }
                                    button {
                                        class: if *redact_open.read() { "btn btn-primary" } else { "btn" },
                                        onclick: move |_| {
                                            let v = !*redact_open.read();
                                            redact_open.set(v);
                                        },
                                        "Redact Screenshot"
                                    }
                                }

                                if *redact_open.read() {
                                    div { class: "settings-card", style: "margin-bottom: 12px; padding: 12px;",
                                        div { style: "display: flex; gap: 6px; flex-wrap: wrap; align-items: center;",
                                            select {
                                                class: "select-pill",
                                                onchange: move |e| redact_kind.set(RedactionKind::from_str(&e.value())),
                                                option { value: "pixelate", selected: *redact_kind.read() == RedactionKind::Pixelate, "Pixelate" }
                                                option { value: "blur", selected: *redact_kind.read() == RedactionKind::Blur, "Blur" }
                                                option { value: "solid", selected: *redact_kind.read() == RedactionKind::SolidBlack, "Solid Box" }
                                            }
                                            span { class: "setting-desc", "X%" }
                                            input { class: "text-input", style: "width: 56px; padding: 4px 6px;", value: "{rx_pct}", oninput: move |e| rx_pct.set(e.value()) }
                                            span { class: "setting-desc", "Y%" }
                                            input { class: "text-input", style: "width: 56px; padding: 4px 6px;", value: "{ry_pct}", oninput: move |e| ry_pct.set(e.value()) }
                                            span { class: "setting-desc", "W%" }
                                            input { class: "text-input", style: "width: 56px; padding: 4px 6px;", value: "{rw_pct}", oninput: move |e| rw_pct.set(e.value()) }
                                            span { class: "setting-desc", "H%" }
                                            input { class: "text-input", style: "width: 56px; padding: 4px 6px;", value: "{rh_pct}", oninput: move |e| rh_pct.set(e.value()) }
                                            button {
                                                class: "btn btn-primary",
                                                onclick: move |_| {
                                                    let rect = RedactionRectPct {
                                                        x_pct: rx_pct.read().trim().parse::<u32>().unwrap_or(10),
                                                        y_pct: ry_pct.read().trim().parse::<u32>().unwrap_or(10),
                                                        w_pct: rw_pct.read().trim().parse::<u32>().unwrap_or(40),
                                                        h_pct: rh_pct.read().trim().parse::<u32>().unwrap_or(20),
                                                        kind: *redact_kind.read(),
                                                    };
                                                    let mut regs = redact_regions.read().clone();
                                                    regs.push(rect);
                                                    redact_redo.set(Vec::new());
                                                    if let Ok(png) = apply_redactions_to_file(Path::new(&orig_path_str), &regs) {
                                                        redact_bytes.set(Some(png));
                                                    }
                                                    redact_regions.set(regs);
                                                },
                                                "Add Mask"
                                            }
                                            button {
                                                class: "btn",
                                                disabled: !can_undo,
                                                onclick: move |_| {
                                                    let mut regs = redact_regions.read().clone();
                                                    if let Some(popped) = regs.pop() {
                                                        let mut redo = redact_redo.read().clone();
                                                        redo.push(popped);
                                                        redact_redo.set(redo);
                                                        if regs.is_empty() {
                                                            redact_bytes.set(None);
                                                        } else if let Ok(png) = apply_redactions_to_file(Path::new(&orig_path_undo), &regs) {
                                                            redact_bytes.set(Some(png));
                                                        }
                                                        redact_regions.set(regs);
                                                    }
                                                },
                                                "Undo"
                                            }
                                            button {
                                                class: "btn",
                                                disabled: !can_redo,
                                                onclick: move |_| {
                                                    let mut redo = redact_redo.read().clone();
                                                    if let Some(item) = redo.pop() {
                                                        let mut regs = redact_regions.read().clone();
                                                        regs.push(item);
                                                        redact_redo.set(redo);
                                                        if let Ok(png) = apply_redactions_to_file(Path::new(&orig_path_redo), &regs) {
                                                            redact_bytes.set(Some(png));
                                                        }
                                                        redact_regions.set(regs);
                                                    }
                                                },
                                                "Redo"
                                            }
                                            if let Some(png_out) = redact_bytes.read().clone() {
                                                button {
                                                    class: "btn btn-primary",
                                                    onclick: move |_| {
                                                        on_save_redacted_image.call(png_out.clone());
                                                        redact_regions.set(Vec::new());
                                                        redact_redo.set(Vec::new());
                                                        redact_bytes.set(None);
                                                        redact_open.set(false);
                                                    },
                                                    "Save Redacted Copy"
                                                }
                                            }
                                        }
                                    }
                                }

                                if let Some(uri) = preview_uri {
                                    img {
                                        class: "modal-full-img",
                                        src: "{uri}",
                                        alt: "Full clipboard image",
                                    }
                                } else {
                                    div { class: "empty-state", "Original image file could not be loaded." }
                                }
                            }
                        }
                    } else {
                        if entry.content_type == ContentType::File {
                            {
                                let files = parse_file_uris(&displayed_text);
                                rsx! {
                                    div { class: "csv-table-wrap", style: "margin-bottom: 12px;",
                                        table { class: "csv-table",
                                            tr {
                                                th { "File" }
                                                th { "Type / MIME" }
                                                th { "Size" }
                                                th { "Status" }
                                                th { "Path" }
                                            }
                                            for (fi, f) in files.iter().enumerate() {
                                                {
                                                    let p = f.display_path.clone();
                                                    let sz_label = f.byte_size.map(format_bytes).unwrap_or_else(|| "-".into());
                                                    let st_label = if !f.exists {
                                                        "Missing"
                                                    } else if f.is_dir {
                                                        "Directory"
                                                    } else {
                                                        "Present"
                                                    };
                                                    rsx! {
                                                        tr { key: "fmeta-{fi}",
                                                            td { "{f.file_name}" }
                                                            td { "{f.mime_guess}" }
                                                            td { "{sz_label}" }
                                                            td { "{st_label}" }
                                                            td {
                                                                title: "Click to copy path",
                                                                onclick: move |_| on_copy_text.call(p.clone()),
                                                                "{f.display_path}"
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

                        div { class: "inspector-tabs",
                            button {
                                class: if *active_tab.read() == InspectorTab::Source { "chip active" } else { "chip" },
                                onclick: move |_| active_tab.set(InspectorTab::Source),
                                "Source"
                            }
                            if has_rich_preview {
                                button {
                                    class: if *active_tab.read() == InspectorTab::Preview { "chip active" } else { "chip" },
                                    onclick: move |_| active_tab.set(InspectorTab::Preview),
                                    "Rich Preview"
                                }
                            }
                            button {
                                class: if *active_tab.read() == InspectorTab::Tools { "chip active" } else { "chip" },
                                onclick: move |_| active_tab.set(InspectorTab::Tools),
                                "Developer Tools"
                            }
                        }

                        if let Some(err) = inspect_error.read().as_ref() {
                            div { class: "sensitive-badge", style: "margin-bottom: 8px; display: inline-block;",
                                "Syntax/Decode: {err}"
                            }
                        }

                        if *active_tab.read() == InspectorTab::Tools {
                            div { class: "transform-bar",
                                {
                                    let s1 = displayed_text.clone();
                                    let s2 = displayed_text.clone();
                                    let s3 = displayed_text.clone();
                                    let s4 = displayed_text.clone();
                                    let s5 = displayed_text.clone();
                                    let s6 = displayed_text.clone();
                                    let s7 = displayed_text.clone();
                                    let s8 = displayed_text.clone();
                                    let s9 = displayed_text.clone();
                                    let s10 = displayed_text.clone();
                                    rsx! {
                                        button {
                                            class: "chip",
                                            onclick: move |_| match format_json_pretty(&s1) {
                                                Ok(v) => {
                                                    inspect_error.set(None);
                                                    transformed_text.set(Some(v));
                                                }
                                                Err(e) => inspect_error.set(Some(e)),
                                            },
                                            "JSON Pretty"
                                        }
                                        button {
                                            class: "chip",
                                            onclick: move |_| match minify_json(&s2) {
                                                Ok(v) => {
                                                    inspect_error.set(None);
                                                    transformed_text.set(Some(v));
                                                }
                                                Err(e) => inspect_error.set(Some(e)),
                                            },
                                            "JSON Minify"
                                        }
                                        button {
                                            class: "chip",
                                            onclick: move |_| {
                                                inspect_error.set(None);
                                                transformed_text.set(Some(format_xml(&s3)));
                                            },
                                            "XML Format"
                                        }
                                        button {
                                            class: "chip",
                                            onclick: move |_| {
                                                inspect_error.set(None);
                                                transformed_text.set(Some(format_sql(&s4)));
                                            },
                                            "SQL Format"
                                        }
                                        button {
                                            class: "chip",
                                            onclick: move |_| {
                                                inspect_error.set(None);
                                                transformed_text.set(Some(url_encode(&s5)));
                                            },
                                            "URL Encode"
                                        }
                                        button {
                                            class: "chip",
                                            onclick: move |_| {
                                                inspect_error.set(None);
                                                transformed_text.set(Some(url_decode(&s6)));
                                            },
                                            "URL Decode"
                                        }
                                        button {
                                            class: "chip",
                                            onclick: move |_| {
                                                inspect_error.set(None);
                                                transformed_text.set(Some(base64_encode(&s7)));
                                            },
                                            "Base64 Encode"
                                        }
                                        button {
                                            class: "chip",
                                            onclick: move |_| match base64_decode(&s8) {
                                                Ok(v) => {
                                                    inspect_error.set(None);
                                                    transformed_text.set(Some(v));
                                                }
                                                Err(e) => inspect_error.set(Some(e)),
                                            },
                                            "Base64 Decode"
                                        }
                                        button {
                                            class: "chip",
                                            onclick: move |_| {
                                                inspect_error.set(None);
                                                transformed_text.set(Some(escape_string(&s9)));
                                            },
                                            "Escape"
                                        }
                                        button {
                                            class: "chip",
                                            onclick: move |_| {
                                                inspect_error.set(None);
                                                transformed_text.set(Some(unescape_string(&s10)));
                                            },
                                            "Unescape"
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
                                                        inspect_error.set(None);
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
                                            onclick: move |_| {
                                                inspect_error.set(None);
                                                transformed_text.set(None);
                                            },
                                            "Reset"
                                        }
                                    }
                                }
                            }
                        }

                        if *active_tab.read() == InspectorTab::Preview {
                            if let Some((hex_norm, r, g, b, a)) = parse_hex_color(&displayed_text) {
                                {
                                    let rgb_str = format!("rgb({}, {}, {})", r, g, b);
                                    let rgba_str = format!("rgba({}, {}, {}, {:.2})", r, g, b, a as f32 / 255.0);
                                    let hex_c = hex_norm.clone();
                                    let rgb_c = rgb_str.clone();
                                    rsx! {
                                        div { class: "color-swatch-box",
                                            div { class: "color-swatch", style: "background: {hex_norm};" }
                                            div {
                                                div { strong { "{hex_norm}" } }
                                                div { class: "setting-desc", "{rgb_str} / {rgba_str}" }
                                                div { style: "display: flex; gap: 6px; margin-top: 8px;",
                                                    button {
                                                        class: "btn",
                                                        onclick: move |_| on_copy_text.call(hex_c.clone()),
                                                        "Copy HEX"
                                                    }
                                                    button {
                                                        class: "btn",
                                                        onclick: move |_| on_copy_text.call(rgb_c.clone()),
                                                        "Copy RGB"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if let Some((_, rows)) = parse_csv_table(&displayed_text) {
                                div { class: "csv-table-wrap",
                                    table { class: "csv-table",
                                        for (r_idx, row) in rows.iter().enumerate() {
                                            tr { key: "csv-r-{r_idx}",
                                                for (c_idx, cell) in row.iter().enumerate() {
                                                    {
                                                        let cell_val = cell.clone();
                                                        if r_idx == 0 {
                                                            rsx! {
                                                                th {
                                                                    key: "csv-c-{c_idx}",
                                                                    title: "Click to copy cell",
                                                                    onclick: move |_| on_copy_text.call(cell_val.clone()),
                                                                    "{cell}"
                                                                }
                                                            }
                                                        } else {
                                                            rsx! {
                                                                td {
                                                                    key: "csv-c-{c_idx}",
                                                                    title: "Click to copy cell",
                                                                    onclick: move |_| on_copy_text.call(cell_val.clone()),
                                                                    "{cell}"
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if detected_fmt == Some(DetectedFormat::Markdown) {
                                {
                                    let safe_md = markdown_to_safe_html(&displayed_text);
                                    rsx! {
                                        div {
                                            class: "md-preview",
                                            dangerous_inner_html: "{safe_md}",
                                        }
                                    }
                                }
                            } else if detected_fmt == Some(DetectedFormat::Html) {
                                {
                                    let remote_allowed = *allow_remote_html.read();
                                    let safe_html = sanitize_html(&displayed_text, remote_allowed);
                                    rsx! {
                                        div { style: "display: flex; justify-content: flex-end; margin-bottom: 8px;",
                                            button {
                                                class: "btn",
                                                onclick: move |_| allow_remote_html.set(!remote_allowed),
                                                if remote_allowed { "Remote Resources: Allowed" } else { "Remote Resources: Blocked" }
                                            }
                                        }
                                        div {
                                            class: "md-preview",
                                            dangerous_inner_html: "{safe_html}",
                                        }
                                    }
                                }
                            }
                        } else {
                            pre {
                                class: if entry.content_type == ContentType::Url { "modal-pre card-url" } else { "modal-pre" },
                                "{displayed_text}"
                            }
                        }
                    }
                }

                div { class: "modal-footer",
                    div { class: "action-group",
                        if let Some(t_text) = transformed_text.read().clone() {
                            {
                                let t1 = t_text.clone();
                                let t2 = t_text.clone();
                                let t3 = t_text;
                                rsx! {
                                    button {
                                        class: "btn btn-primary",
                                        onclick: move |_| on_copy_text.call(t1.clone()),
                                        "Copy Transformed"
                                    }
                                    button {
                                        class: "btn",
                                        onclick: move |_| {
                                            on_replace_text.call((entry_id, t2.clone()));
                                            transformed_text.set(None);
                                        },
                                        "Replace Original"
                                    }
                                    button {
                                        class: "btn",
                                        onclick: move |_| {
                                            on_save_as_new.call(t3.clone());
                                            transformed_text.set(None);
                                        },
                                        "Save as New Entry"
                                    }
                                }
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
