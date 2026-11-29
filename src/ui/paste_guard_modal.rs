use crate::app::paste_guard::PasteGuardAssessment;
use dioxus::prelude::*;

#[component]
pub fn PasteGuardModal(
    assessment: PasteGuardAssessment,
    full_text: String,
    on_copy_first_line: EventHandler<String>,
    on_copy_all: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    let first = assessment.first_line.clone();
    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| on_cancel.call(()),
            div {
                class: "modal-panel",
                role: "dialog",
                "aria-modal": "true",
                style: "max-width: 560px;",
                onclick: move |ev| ev.stop_propagation(),
                div { class: "modal-header",
                    div {
                        div { style: "display: flex; align-items: center; gap: 8px;",
                            h3 { "Terminal Paste Guard" }
                            span { class: "sensitive-badge", "{assessment.risk_level} Risk" }
                        }
                        div { class: "setting-desc",
                            "Review command sequence before copying to clipboard."
                        }
                    }
                    button {
                        class: "btn",
                        onclick: move |_| on_cancel.call(()),
                        "Close"
                    }
                }

                div { class: "modal-body",
                    div { style: "margin-bottom: 10px; display: flex; flex-direction: column; gap: 4px;",
                        for reason in &assessment.reasons {
                            div { class: "setting-desc", "• {reason}" }
                        }
                    }
                    pre { class: "modal-pre card-code", "{full_text}" }
                }

                div { class: "modal-footer", style: "flex-wrap: wrap; gap: 8px;",
                    button {
                        class: "btn",
                        onclick: move |_| on_cancel.call(()),
                        "Cancel"
                    }
                    if assessment.line_count > 1 && !first.is_empty() {
                        button {
                            class: "btn",
                            onclick: move |_| {
                                on_copy_first_line.call(first.clone());
                            },
                            "Copy First Line Only"
                        }
                    }
                    button {
                        class: "btn btn-primary",
                        onclick: move |_| on_copy_all.call(()),
                        "Copy All Anyway"
                    }
                }
            }
        }
    }
}
