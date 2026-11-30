use crate::app::AppService;
use crate::models::{SearchQuery, SortOrder};
use crate::ui::{format_bytes, ChevronCapsule, HorizonStripes};
use dioxus::prelude::*;
use std::time::Duration;

fn close_popup() {
    std::process::exit(0);
}

fn copy_paste_and_exit(service: AppService, entry_id: i64) {
    dioxus::desktop::window().window.set_visible(false);
    std::thread::spawn(move || {
        // Allow compositor/WM to restore focus to the previously active app input box.
        std::thread::sleep(Duration::from_millis(120));
        let (sender, receiver) = std::sync::mpsc::channel();
        service.restore_to_clipboard_with_callback(entry_id, move |result| {
            let _ = sender.send(result);
        });
        match receiver.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::error!(
                    "Quick Paste could not restore clipboard entry {entry_id}: {error}"
                );
                std::process::exit(1);
            }
            Err(error) => {
                tracing::error!("Timed out restoring clipboard entry {entry_id}: {error}");
                std::process::exit(1);
            }
        }
        std::thread::sleep(Duration::from_millis(60));
        if let Err(error) = crate::system::paste::simulate_ctrl_v() {
            tracing::error!("Quick Paste could not send Ctrl+V: {error}");
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(120));
        std::process::exit(0);
    });
}

#[component]
pub fn QuickPopupUi() -> Element {
    let service = use_context::<AppService>();
    let theme = service.get_settings().theme;
    use_effect(move || {
        crate::ui::configure_gtk_theme(theme);
        crate::ui::configure_gtk_window_controls();
    });
    let settings = service.get_settings();
    let mut query_text = use_signal(String::new);
    let mut selected_idx = use_signal(|| 0usize);
    let mut pin_tick = use_signal(|| 0u64);
    let mut is_pasting = use_signal(|| false);

    let _pin_rev = *pin_tick.read();
    let entries = service.query_entries(&SearchQuery {
        text: query_text.read().clone(),
        sort_order: SortOrder::Newest,
        limit: 25,
        ..Default::default()
    });

    let count = entries.len();
    let theme_attr = crate::system::theme::resolve_theme_attr(settings.theme);
    let accent_attr = settings.accent_color.as_str();

    use_effect(move || {
        let _selection = *selected_idx.read();
        spawn(async move {
            let _ = document::eval(
                r#"await new Promise(requestAnimationFrame); document.querySelector(".popup-list .popup-item.selected")?.scrollIntoView({ block: "nearest" }); true;"#,
            )
            .await;
        });
    });

    let svc_enter = service.clone();
    let entries_enter = entries.clone();
    let entries_for_click = entries.clone();

    rsx! {
        style { "{crate::ui::compiled_stylesheet()}" }
        div {
            class: "popup-shell",
            "data-theme": "{theme_attr}",
            "data-accent": "{accent_attr}",
            tabindex: 0,
            onkeydown: move |ev| {
                if *is_pasting.read() {
                    return;
                }
                match ev.key() {
                    Key::ArrowDown => {
                        ev.prevent_default();
                        if count > 0 {
                            let cur = *selected_idx.read();
                            selected_idx.set((cur + 1).min(count - 1));
                        }
                    }
                    Key::ArrowUp => {
                        ev.prevent_default();
                        let cur = *selected_idx.read();
                        selected_idx.set(cur.saturating_sub(1));
                    }
                    Key::Enter => {
                        let idx = *selected_idx.read();
                        if let Some(entry) = entries_enter.get(idx) {
                            is_pasting.set(true);
                            copy_paste_and_exit(svc_enter.clone(), entry.id);
                        }
                    }
                    Key::Escape => {
                        close_popup();
                    }
                    _ => {}
                }
            },

            div { class: "popup-header",
                div {
                    class: "popup-title-group popup-drag-handle",
                    onmousedown: move |_| dioxus::desktop::window().drag(),
                    h1 { class: "popup-title", "Quick Paste" }
                    span { class: "nav-count", "{count}" }
                }
                button {
                    class: "btn",
                    style: "min-height: 32px; padding: 4px 10px; font-size: 12.5px;",
                    onclick: move |_| close_popup(),
                    "Esc"
                }
            }

            div { class: "popup-search-box",
                svg {
                    class: "popup-search-icon",
                    "aria-hidden": "true",
                    width: "15",
                    height: "15",
                    view_box: "0 0 16 16",
                    fill: "none",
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
                    class: "popup-search-input",
                    r#type: "text",
                    autofocus: true,
                    placeholder: "Search clips to paste",
                    value: "{query_text}",
                    onmounted: move |ev| async move {
                        let _ = ev.set_focus(true).await;
                    },
                    oninput: move |ev| {
                        query_text.set(ev.value());
                        selected_idx.set(0);
                    },
                }
                if !query_text.read().is_empty() {
                    button {
                        class: "btn-icon",
                        style: "min-height: 26px; padding: 2px 8px; font-size: 12px;",
                        onclick: move |_| {
                            query_text.set(String::new());
                            selected_idx.set(0);
                        },
                        "Clear"
                    }
                }
            }

            HorizonStripes {}

            div { class: "popup-frame",
                div { class: "popup-list",
                    if entries.is_empty() {
                        div { class: "empty-state", style: "padding: 28px 18px;",
                            p { "No matching clipboard entries." }
                        }
                    } else {
                        for (idx, item) in entries.into_iter().enumerate() {
                            {
                                let is_sel = *selected_idx.read() == idx;
                                let eid = item.id;
                                let entries_click = entries_for_click.clone();
                                let click_id = entries_click
                                    .get(idx)
                                    .map(|entry| entry.id)
                                    .unwrap_or(eid);
                                let is_pinned = item.is_pinned;
                                let svc_click = service.clone();
                                let svc_pin = service.clone();
                                let thumb_uri = item
                                    .image
                                    .as_ref()
                                    .and_then(|img| service.get_cached_thumbnail_uri(&img.thumbnail_path));
                                let img_meta = item
                                    .image
                                    .as_ref()
                                    .map(|img| format!("{} × {} ({})", img.width, img.height, format_bytes(img.byte_size)));
                                let preview: String = img_meta.unwrap_or_else(|| {
                                    item.preview_text.split_whitespace().collect::<Vec<_>>().join(" ")
                                });
                                rsx! {
                                    div {
                                        key: "pop-{eid}",
                                        class: if is_sel { "popup-item selected" } else { "popup-item" },
                                        onclick: move |_| {
                                            if !*is_pasting.read() {
                                                selected_idx.set(idx);
                                                is_pasting.set(true);
                                                tracing::debug!("Quick Paste clicked entry {click_id}");
                                                copy_paste_and_exit(svc_click.clone(), click_id);
                                            }
                                        },
                                        span { class: "popup-item-idx", "{idx + 1}" }
                                        if let Some(uri) = thumb_uri {
                                            img {
                                                class: "popup-item-thumb",
                                                src: "{uri}",
                                                alt: "Clipboard image preview",
                                            }
                                        }
                                        span { class: "popup-item-text", "{preview}" }
                                        span { class: "code-lang-pill", "{item.content_type.label()}" }
                                        button {
                                            class: if is_pinned { "btn-icon is-active" } else { "btn-icon" },
                                            style: "min-height: 28px; padding: 3px 8px; font-size: 12px;",
                                            title: if is_pinned { "Unpin entry" } else { "Pin entry" },
                                            onclick: move |ev| {
                                                ev.stop_propagation();
                                                if svc_pin.toggle_pin(eid).is_ok() {
                                                    let next = *pin_tick.read() + 1;
                                                    pin_tick.set(next);
                                                }
                                            },
                                            if is_pinned { "Pinned" } else { "Pin" }
                                        }
                                        if is_sel {
                                            span { class: "popup-item-action",
                                                ChevronCapsule {}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "popup-footer",
                span { class: "popup-hint",
                    kbd { class: "keycap", "↑" }
                    kbd { class: "keycap", "↓" }
                    span { "Navigate" }
                }
                span { class: "popup-hint",
                    kbd { class: "keycap", "return" }
                    span { "Paste" }
                }
                span { class: "popup-hint",
                    kbd { class: "keycap", "esc" }
                    span { "Close" }
                }
            }
        }
    }
}
