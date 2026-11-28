use crate::models::HistoryStats;
use crate::ui::{format_bytes, HorizonStripes};
use dioxus::prelude::*;

#[component]
pub fn StatsView(
    stats: HistoryStats,
    daily_activity: Vec<(String, usize)>,
    workspace_count: usize,
    backend_name: &'static str,
) -> Element {
    let max_day = daily_activity
        .iter()
        .map(|(_, c)| *c)
        .max()
        .unwrap_or(1)
        .max(1);

    rsx! {
        div { class: "workspace",
            div { class: "editorial-header",
                div {
                    h1 { class: "editorial-title", "Clipboard Statistics" }
                    p { class: "editorial-subtitle", "Computed locally via {backend_name} across {workspace_count} workspaces." }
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

            div { class: "settings-card", style: "margin-top: 20px;",
                h3 { "Daily Clipboard Activity (Last 14 Days)" }
                if daily_activity.is_empty() {
                    div { class: "setting-desc", "No recent daily activity recorded yet." }
                } else {
                    div { style: "display: flex; flex-direction: column; gap: 8px; margin-top: 10px;",
                        for (day, count) in daily_activity {
                            {
                                let pct = ((count as f32 / max_day as f32) * 100.0).round() as i32;
                                rsx! {
                                    div { key: "daystat-{day}", style: "display: flex; align-items: center; gap: 10px; font-size: 13px;",
                                        span { style: "width: 96px; color: var(--text-secondary);", "{day}" }
                                        div { style: "flex: 1; height: 10px; border-radius: 999px; background: var(--bg-app); overflow: hidden; border: 1px solid var(--border);",
                                            div { style: "width: {pct}%; height: 100%; background: var(--accent-blue);" }
                                        }
                                        span { style: "width: 48px; text-align: right; font-weight: 600;", "{count}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            HorizonStripes {}
        }
    }
}
