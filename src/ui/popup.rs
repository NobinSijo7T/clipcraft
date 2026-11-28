use crate::app::AppService;
use crate::models::{SearchQuery, SortOrder};
use dioxus::prelude::*;

const STYLE_CSS: &str = include_str!("../../assets/style.css");

fn close_popup() {
    std::process::exit(0);
}

#[component]
pub fn QuickPopupUi() -> Element {
    let service = use_context::<AppService>();
    use_effect(move || {
        crate::ui::configure_gtk_window_controls();
    });
    let settings = service.get_settings();
    let mut query_text = use_signal(String::new);
    let mut selected_idx = use_signal(|| 0usize);

    let entries = service.query_entries(&SearchQuery {
        text: query_text.read().clone(),
        sort_order: SortOrder::Newest,
        limit: 25,
        ..Default::default()
    });

    let count = entries.len();
    let theme_attr = settings.theme.as_str();
    let accent_attr = settings.accent_color.as_str();

    let svc_enter = service.clone();
    let entries_enter = entries.clone();

    rsx! {
        style { "{STYLE_CSS}" }
        div {
            class: "popup-shell",
            "data-theme": "{theme_attr}",
            "data-accent": "{accent_attr}",
            tabindex: 0,
            onkeydown: move |ev| {
                match ev.key() {
                    Key::ArrowDown => {
                        if count > 0 {
                            let cur = *selected_idx.read();
                            selected_idx.set((cur + 1).min(count - 1));
                        }
                    }
                    Key::ArrowUp => {
                        let cur = *selected_idx.read();
                        selected_idx.set(cur.saturating_sub(1));
                    }
                    Key::Enter => {
                        let idx = *selected_idx.read();
                        if let Some(entry) = entries_enter.get(idx) {
                            let _ = svc_enter.restore_to_clipboard(entry.id);
                            std::process::exit(0);
                        }
                    }
                    Key::Escape => {
                        std::process::exit(0);
                    }
                    _ => {}
                }
            },

            div { class: "search-box",
                input {
                    class: "search-input",
                    r#type: "text",
                    autofocus: true,
                    placeholder: "Quick paste (↑↓ navigate, Enter copy, Esc close)...",
                    value: "{query_text}",
                    oninput: move |ev| {
                        query_text.set(ev.value());
                        selected_idx.set(0);
                    },
                }
                button {
                    class: "btn-icon",
                    onclick: move |_| close_popup(),
                    "Esc"
                }
            }

            div { class: "popup-list",
                if entries.is_empty() {
                    div { class: "empty-state", style: "padding: 28px;",
                        p { "No matching clipboard entries." }
                    }
                } else {
                    for (idx, item) in entries.into_iter().enumerate() {
                        {
                            let is_sel = *selected_idx.read() == idx;
                            let eid = item.id;
                            let svc_click = service.clone();
                            rsx! {
                                div {
                                    key: "pop-{eid}",
                                    class: if is_sel { "popup-item selected" } else { "popup-item" },
                                    onclick: move |_| {
                                        let _ = svc_click.restore_to_clipboard(eid);
                                        close_popup();
                                    },
                                    span { class: "popup-item-text", "{item.preview_text}" }
                                    span { class: "code-lang-pill", "{item.content_type.label()}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
