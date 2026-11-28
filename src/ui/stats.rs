use crate::models::HistoryStats;
use crate::ui::format_bytes;
use dioxus::prelude::*;

#[component]
pub fn StatsView(stats: HistoryStats, backend_name: &'static str) -> Element {
    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Clipboard Statistics" }
                    p { class: "editorial-subtitle", "Computed on demand from local SQLite indexes ({backend_name})." }
                }
            }

            div { class: "stats-grid",
                div { class: "stat-card",
                    div { class: "stat-value", "{stats.total_entries}" }
                    div { class: "stat-label", "Total Saved Entries" }
                }
                div { class: "stat-card",
                    div { class: "stat-value", "{stats.recent_24h_count}" }
                    div { class: "stat-label", "Captured Last 24h" }
                }
                div { class: "stat-card",
                    div { class: "stat-value", "{stats.text_count}" }
                    div { class: "stat-label", "Text Snippets" }
                }
                div { class: "stat-card",
                    div { class: "stat-value", "{stats.url_count}" }
                    div { class: "stat-label", "Saved Links" }
                }
                div { class: "stat-card",
                    div { class: "stat-value", "{stats.image_count}" }
                    div { class: "stat-label", "Images & Screenshots" }
                }
                div { class: "stat-card",
                    div { class: "stat-value", "{stats.file_count}" }
                    div { class: "stat-label", "File References" }
                }
                div { class: "stat-card",
                    div { class: "stat-value", "{stats.pinned_count}" }
                    div { class: "stat-label", "Pinned Items" }
                }
                div { class: "stat-card",
                    div { class: "stat-value", "{format_bytes(stats.image_storage_bytes)}" }
                    div { class: "stat-label", "Image Storage Used" }
                }
            }
        }
    }
}
