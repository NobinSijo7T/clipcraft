use crate::app::AppService;
use crate::models::{ContentType, HistoryStats, StatisticsDashboardData, StatsRange};
use crate::ui::format_bytes;
use dioxus::prelude::*;

const WEEKDAY_LABELS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const WEEKDAY_FULL_LABELS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

const RANGES: [StatsRange; 4] = [
    StatsRange::Last7Days,
    StatsRange::Last14Days,
    StatsRange::Last30Days,
    StatsRange::AllTime,
];

fn content_type_color(ct: ContentType) -> &'static str {
    match ct {
        ContentType::Text => "var(--chart-text)",
        ContentType::Url => "var(--chart-links)",
        ContentType::Image => "var(--chart-images)",
        ContentType::File => "var(--chart-files)",
    }
}

fn nice_y_max(raw_max: usize) -> usize {
    if raw_max <= 4 {
        return 4;
    }
    if raw_max <= 8 {
        return 8;
    }
    let raw_step = (raw_max as f64 / 4.0).ceil();
    let exp = raw_step.log10().floor();
    let base = 10f64.powf(exp);
    let frac = raw_step / base;
    let nice_frac = if frac <= 1.0 {
        1.0
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 2.5 {
        2.5
    } else if frac <= 5.0 {
        5.0
    } else {
        10.0
    };
    let step = (nice_frac * base).ceil() as usize;
    (step.max(1)) * 4
}

fn format_percent(part: usize, total: usize) -> String {
    if total == 0 || part == 0 {
        return "0%".to_string();
    }
    let pct = (part as f64 / total as f64) * 100.0;
    if pct < 0.1 {
        "<0.1%".to_string()
    } else if pct >= 10.0 || (pct - pct.round()).abs() < 0.05 {
        format!("{:.0}%", pct)
    } else {
        format!("{:.1}%", pct)
    }
}

fn plural_entries(n: usize) -> &'static str {
    if n == 1 {
        "entry"
    } else {
        "entries"
    }
}

fn trend_badge(points: &[crate::models::DailyActivityPoint]) -> Option<(String, &'static str)> {
    if points.len() < 4 {
        return None;
    }
    let mid = points.len() / 2;
    let first_half: usize = points[..mid].iter().map(|p| p.count).sum();
    let second_half: usize = points[mid..].iter().map(|p| p.count).sum();
    if first_half == 0 && second_half == 0 {
        return None;
    }
    if first_half == 0 {
        return Some(("New activity".to_string(), "trend-up"));
    }
    let delta = ((second_half as f64 - first_half as f64) / first_half as f64) * 100.0;
    if delta.abs() < 4.0 {
        Some(("Steady pace".to_string(), "trend-flat"))
    } else if delta > 0.0 {
        Some((format!("+{:.0}% vs earlier", delta), "trend-up"))
    } else {
        Some((format!("{:.0}% vs earlier", delta), "trend-down"))
    }
}

#[component]
pub fn StatsView(
    revision: u64,
    stats: HistoryStats,
    workspace_count: usize,
    backend_name: &'static str,
) -> Element {
    let service = use_context::<AppService>();
    let mut selected_range = use_signal(|| StatsRange::Last14Days);
    let mut retry_nonce = use_signal(|| 0u64);

    let mut hover_day = use_signal(|| None::<usize>);
    let hover_slice = use_signal(|| None::<ContentType>);
    let selected_slice = use_signal(|| None::<ContentType>);
    let mut hover_hour = use_signal(|| None::<usize>);
    let mut hover_weekday = use_signal(|| None::<usize>);
    let mut hover_app = use_signal(|| None::<usize>);

    // Touch reactive triggers so changes to DB or Retry reload cleanly.
    let _rev = revision;
    let _retry = *retry_nonce.read();
    let current_range = *selected_range.read();

    let dashboard_res = service.get_statistics_dashboard(current_range);

    let ws_label = if workspace_count == 1 {
        "workspace"
    } else {
        "workspaces"
    };

    rsx! {
        div { class: "workspace stats-page",
            div { class: "editorial-header stats-header",
                div {
                    h1 { class: "editorial-title", "Clipboard Statistics" }
                    p { class: "editorial-subtitle stats-subtitle",
                        "{current_range.label()} · {workspace_count} active {ws_label} · {backend_name}"
                    }
                }
                div { class: "stats-toolbar",
                    div {
                        class: "stats-range-pills",
                        role: "tablist",
                        "aria-label": "Statistics date range",
                        for range_opt in RANGES {
                            button {
                                key: "{range_opt.label()}",
                                class: if current_range == range_opt { "range-pill active" } else { "range-pill" },
                                role: "tab",
                                "aria-selected": if current_range == range_opt { "true" } else { "false" },
                                onclick: move |_| {
                                    selected_range.set(range_opt);
                                    hover_day.set(None);
                                    hover_hour.set(None);
                                    hover_weekday.set(None);
                                    hover_app.set(None);
                                },
                                "{range_opt.label()}"
                            }
                        }
                    }
                    if current_range != StatsRange::Last14Days {
                        button {
                            class: "btn btn-ghost btn-sm stats-reset-btn",
                            title: "Reset date filter to Last 14 days",
                            onclick: move |_| {
                                selected_range.set(StatsRange::Last14Days);
                                hover_day.set(None);
                            },
                            "Reset"
                        }
                    }
                }
            }

            // Preserved 8 KPI summary cards (all-time workspace totals directly from HistoryStats)
            div { class: "stats-grid stats-kpi-grid",
                div { class: "stat-card stats-kpi-primary",
                    div { class: "stat-value", "{stats.total_entries}" }
                    div { class: "stat-label", "Total Saved Entries" }
                }
                div { class: "stat-card stats-kpi-accent",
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

            match dashboard_res {
                Err(err) => rsx! {
                    div { class: "panel-card stats-state-card stats-error-card",
                        div { class: "stats-state-title", "Could not load analytics data" }
                        p { class: "stats-state-body", "{err}" }
                        button {
                            class: "btn btn-primary btn-sm",
                            onclick: move |_| {
                                let next = *retry_nonce.read() + 1;
                                retry_nonce.set(next);
                            },
                            "Retry"
                        }
                    }
                },
                Ok(_data) if stats.total_entries == 0 => rsx! {
                    div { class: "panel-card stats-state-card",
                        div { class: "stats-state-title", "Not enough clipboard activity yet" }
                        p { class: "stats-state-body",
                            "Your statistics will become more useful as you use ClipCraft."
                        }
                    }
                },
                Ok(data) if data.filtered_total == 0 => rsx! {
                    div { class: "panel-card stats-state-card",
                        div { class: "stats-state-title", "No entries recorded in {current_range.label()}" }
                        p { class: "stats-state-body",
                            "You have {stats.total_entries} saved {plural_entries(stats.total_entries)} in your full history, but none inside this selected time window."
                        }
                        div { class: "stats-state-actions",
                            button {
                                class: "btn btn-primary btn-sm",
                                onclick: move |_| selected_range.set(StatsRange::AllTime),
                                "View All History"
                            }
                            if current_range != StatsRange::Last14Days {
                                button {
                                    class: "btn btn-ghost btn-sm",
                                    onclick: move |_| selected_range.set(StatsRange::Last14Days),
                                    "Reset Filter"
                                }
                            }
                        }
                    }
                },
                Ok(data) => rsx! {
                    DashboardChartsGrid {
                        data,
                        hover_day,
                        hover_slice,
                        selected_slice,
                        hover_hour,
                        hover_weekday,
                        hover_app,
                    }
                },
            }
        }
    }
}

#[component]
fn DashboardChartsGrid(
    data: StatisticsDashboardData,
    mut hover_day: Signal<Option<usize>>,
    mut hover_slice: Signal<Option<ContentType>>,
    mut selected_slice: Signal<Option<ContentType>>,
    mut hover_hour: Signal<Option<usize>>,
    mut hover_weekday: Signal<Option<usize>>,
    mut hover_app: Signal<Option<usize>>,
) -> Element {
    rsx! {
        div { class: "stats-dashboard-grid",
            // Row 1: Prominent Daily Activity + Mutually Exclusive Content Breakdown
            div { class: "stats-row-primary",
                DailyActivityCard {
                    data: data.clone(),
                    hover_day,
                }
                ContentBreakdownCard {
                    data: data.clone(),
                    hover_slice,
                    selected_slice,
                }
            }

            // Row 2: Time of Day + Source Apps
            div { class: "stats-row-secondary",
                HourlyActivityCard {
                    data: data.clone(),
                    hover_hour,
                }
                SourceAppsCard {
                    data: data.clone(),
                    hover_app,
                }
            }

            // Row 3: Storage Breakdown + Day of Week Pattern
            div { class: "stats-row-secondary",
                StorageBreakdownCard {
                    data: data.clone(),
                }
                WeekdayActivityCard {
                    data,
                    hover_weekday,
                }
            }
        }
    }
}

#[component]
fn DailyActivityCard(
    data: StatisticsDashboardData,
    mut hover_day: Signal<Option<usize>>,
) -> Element {
    let points = &data.daily_activity;
    let n = points.len();
    let total = data.filtered_total;
    let raw_max = points.iter().map(|p| p.count).max().unwrap_or(0);
    let y_max = nice_y_max(raw_max);
    let peak_point = points.iter().max_by_key(|p| p.count);
    let avg_per_bucket = if n > 0 { total as f64 / n as f64 } else { 0.0 };
    let trend = trend_badge(points);

    let vw = 680.0_f64;
    let vh = 228.0_f64;
    let pad_l = 42.0_f64;
    let pad_r = 18.0_f64;
    let pad_t = 16.0_f64;
    let pad_b = 32.0_f64;
    let plot_w = vw - pad_l - pad_r;
    let plot_h = vh - pad_t - pad_b;
    let base_y = pad_t + plot_h;

    let coords: Vec<(f64, f64)> = points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let x = if n <= 1 {
                pad_l + plot_w / 2.0
            } else {
                pad_l + (i as f64) * (plot_w / ((n - 1) as f64))
            };
            let y = base_y - ((p.count as f64) / (y_max as f64)) * plot_h;
            (x, y)
        })
        .collect();

    let line_path = if coords.is_empty() {
        String::new()
    } else {
        let mut s = format!("M {:.1} {:.1}", coords[0].0, coords[0].1);
        for &(x, y) in &coords[1..] {
            s.push_str(&format!(" L {:.1} {:.1}", x, y));
        }
        s
    };

    let area_path = if coords.len() >= 2 {
        let first_x = coords[0].0;
        let last_x = coords[coords.len() - 1].0;
        format!(
            "M {:.1} {:.1} {} L {:.1} {:.1} Z",
            first_x,
            base_y,
            &line_path[1..],
            last_x,
            base_y
        )
    } else {
        String::new()
    };

    let y_ticks = [0, y_max / 2, y_max];
    let slot_w = if n > 1 {
        plot_w / ((n - 1) as f64)
    } else {
        plot_w
    };
    let hovered_idx = *hover_day.read();
    let hovered_point = hovered_idx.and_then(|i| points.get(i));

    // Select non-overlapping X-axis tick indices
    let x_tick_indices: Vec<usize> = if n <= 7 {
        (0..n).collect()
    } else if n <= 16 {
        vec![0, n / 3, (2 * n) / 3, n - 1]
    } else {
        vec![0, n / 4, n / 2, (3 * n) / 4, n - 1]
    };

    rsx! {
        div { class: "panel-card chart-card chart-card-wide",
            div { class: "chart-card-head",
                div {
                    h2 { class: "chart-title", "Daily Clipboard Activity" }
                    div { class: "chart-meta-row",
                        span { class: "chart-meta-pill",
                            strong { "{total}" }
                            " in range"
                        }
                        span { class: "chart-meta-pill",
                            strong { "{avg_per_bucket:.1}" }
                            " / day"
                        }
                        if let Some(pk) = peak_point {
                            span { class: "chart-meta-pill",
                                "Peak: "
                                strong { "{pk.count}" }
                                " ({pk.label})"
                            }
                        }
                        if let Some((txt, cls)) = trend {
                            span { class: "chart-trend-pill {cls}", "{txt}" }
                        }
                    }
                }
                div { class: "chart-readout-slot",
                    if let Some(hp) = hovered_point {
                        div { class: "chart-tooltip-pill",
                            span { class: "tooltip-date", "{hp.date_iso}" }
                            span { class: "tooltip-sep", "·" }
                            strong { "{hp.count} {plural_entries(hp.count)}" }
                        }
                    } else {
                        span { class: "chart-hint", "Hover chart for daily totals" }
                    }
                }
            }

            div {
                class: "chart-svg-wrap",
                onmouseleave: move |_| hover_day.set(None),
                svg {
                    class: "chart-svg",
                    view_box: "0 0 680 228",
                    role: "img",
                    "aria-label": "Daily clipboard activity chart",
                    defs {
                        linearGradient {
                            id: "daily-area-fill",
                            x1: "0",
                            y1: "0",
                            x2: "0",
                            y2: "1",
                            stop {
                                offset: "0%",
                                "stop-color": "var(--color-sky)",
                                "stop-opacity": "0.28",
                            }
                            stop {
                                offset: "100%",
                                "stop-color": "var(--color-sky)",
                                "stop-opacity": "0.02",
                            }
                        }
                    }

                    // Horizontal Y gridlines
                    for tick in y_ticks {
                        {
                            let ty = base_y - ((tick as f64) / (y_max as f64)) * plot_h;
                            rsx! {
                                g { key: "y-{tick}",
                                    line {
                                        x1: "{pad_l:.1}",
                                        y1: "{ty:.1}",
                                        x2: "{vw - pad_r:.1}",
                                        y2: "{ty:.1}",
                                        class: if tick == 0 { "chart-axis-line" } else { "chart-grid-line" },
                                    }
                                    text {
                                        x: "{pad_l - 8.0:.1}",
                                        y: "{ty + 3.5:.1}",
                                        class: "chart-axis-label",
                                        "text-anchor": "end",
                                        "{tick}"
                                    }
                                }
                            }
                        }
                    }

                    // Area + trend line
                    if !area_path.is_empty() {
                        path {
                            d: "{area_path}",
                            fill: "url(#daily-area-fill)",
                        }
                    }
                    if coords.len() >= 2 {
                        path {
                            d: "{line_path}",
                            fill: "none",
                            stroke: "var(--color-sky)",
                            "stroke-width": "2.4",
                            "stroke-linecap": "round",
                            "stroke-linejoin": "round",
                        }
                    } else if let Some(&(sx, sy)) = coords.first() {
                        line {
                            x1: "{sx:.1}",
                            y1: "{base_y:.1}",
                            x2: "{sx:.1}",
                            y2: "{sy:.1}",
                            stroke: "var(--color-sky)",
                            "stroke-width": "6",
                            "stroke-linecap": "round",
                        }
                    }

                    // Hovered guide line
                    if let Some(hi) = hovered_idx {
                        if let Some(&(hx, _hy)) = coords.get(hi) {
                            line {
                                x1: "{hx:.1}",
                                y1: "{pad_t:.1}",
                                x2: "{hx:.1}",
                                y2: "{base_y:.1}",
                                class: "chart-hover-guide",
                            }
                        }
                    }

                    // Points
                    for (i, &(cx, cy)) in coords.iter().enumerate() {
                        {
                            let is_hovered = hovered_idx == Some(i);
                            let dot_r = if is_hovered { "5.5" } else if n <= 15 { "3.2" } else { "2.2" };
                            rsx! {
                                g { key: "pt-{i}",
                                    if is_hovered {
                                        circle {
                                            cx: "{cx:.1}",
                                            cy: "{cy:.1}",
                                            r: "10",
                                            fill: "var(--color-sky)",
                                            opacity: "0.18",
                                        }
                                    }
                                    circle {
                                        cx: "{cx:.1}",
                                        cy: "{cy:.1}",
                                        r: "{dot_r}",
                                        fill: if is_hovered { "var(--color-sky)" } else { "var(--color-white)" },
                                        stroke: "var(--color-sky)",
                                        "stroke-width": if is_hovered { "2.5" } else { "2" },
                                    }
                                }
                            }
                        }
                    }

                    // X-axis tick labels
                    for idx in x_tick_indices {
                        if let (Some(&(lx, _)), Some(pt)) = (coords.get(idx), points.get(idx)) {
                            text {
                                key: "xtick-{idx}",
                                x: "{lx:.1}",
                                y: "{vh - 10.0:.1}",
                                class: "chart-axis-label",
                                "text-anchor": if idx == 0 {
                                    "start"
                                } else if idx + 1 == n {
                                    "end"
                                } else {
                                    "middle"
                                },
                                "{pt.label}"
                            }
                        }
                    }

                    // Full-height transparent hover hit targets per point
                    for (i, &(cx, _)) in coords.iter().enumerate() {
                        {
                            let rect_x = (cx - slot_w / 2.0).max(pad_l);
                            let rect_end = (cx + slot_w / 2.0).min(vw - pad_r);
                            let rect_w = (rect_end - rect_x).max(8.0);
                            rsx! {
                                rect {
                                    key: "hit-{i}",
                                    x: "{rect_x:.1}",
                                    y: "{pad_t:.1}",
                                    width: "{rect_w:.1}",
                                    height: "{plot_h:.1}",
                                    fill: "transparent",
                                    class: "chart-hit-area",
                                    onmouseenter: move |_| hover_day.set(Some(i)),
                                    onclick: move |_| hover_day.set(Some(i)),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ContentBreakdownCard(
    data: StatisticsDashboardData,
    mut hover_slice: Signal<Option<ContentType>>,
    mut selected_slice: Signal<Option<ContentType>>,
) -> Element {
    let total = data.filtered_total;
    let radius = 56.0_f64;
    let circumference = 2.0 * std::f64::consts::PI * radius;
    let non_zero_count = data
        .content_breakdown
        .iter()
        .filter(|s| s.count > 0)
        .count();

    let focused_ct = (*hover_slice.read()).or(*selected_slice.read());
    let focused_slice =
        focused_ct.and_then(|ct| data.content_breakdown.iter().find(|s| s.content_type == ct));

    // Precompute arc segments around 12 o'clock
    let mut offset_acc = 0.0_f64;
    let segments: Vec<(ContentType, String, usize, f64, f64)> = data
        .content_breakdown
        .iter()
        .map(|slice| {
            let frac = if total > 0 {
                slice.count as f64 / total as f64
            } else {
                0.0
            };
            let full_arc = frac * circumference;
            let gap = if non_zero_count > 1 && slice.count > 0 {
                2.0_f64.min(full_arc * 0.25)
            } else {
                0.0
            };
            let draw_len = (full_arc - gap).max(0.0);
            let seg = (
                slice.content_type,
                slice.label.clone(),
                slice.count,
                draw_len,
                offset_acc,
            );
            offset_acc += full_arc;
            seg
        })
        .collect();

    rsx! {
        div { class: "panel-card chart-card",
            div { class: "chart-card-head",
                div {
                    h2 { class: "chart-title", "Content Breakdown" }
                    p { class: "chart-subtitle", "Mutually exclusive entry types" }
                }
            }

            div {
                class: "donut-layout",
                onmouseleave: move |_| hover_slice.set(None),
                div { class: "donut-svg-wrap",
                    svg {
                        class: "donut-svg",
                        view_box: "0 0 160 160",
                        role: "img",
                        "aria-label": "Clipboard content type breakdown donut chart",
                        circle {
                            cx: "80",
                            cy: "80",
                            r: "{radius:.1}",
                            fill: "none",
                            stroke: "var(--color-frame-wash)",
                            "stroke-width": "20",
                        }
                        g { transform: "rotate(-90 80 80)",
                            for (ct, _label, cnt, draw_len, start_off) in segments.iter().cloned() {
                                if cnt > 0 && draw_len > 0.0 {
                                    {
                                        let is_focused = focused_ct == Some(ct);
                                        let dim_other = focused_ct.is_some() && !is_focused;
                                        let stroke_w = if is_focused { "23" } else { "20" };
                                        let opacity = if dim_other { "0.38" } else { "1" };
                                        rsx! {
                                            circle {
                                                key: "seg-{ct.as_str()}",
                                                cx: "80",
                                                cy: "80",
                                                r: "{radius:.1}",
                                                fill: "none",
                                                stroke: "{content_type_color(ct)}",
                                                "stroke-width": "{stroke_w}",
                                                "stroke-dasharray": "{draw_len:.2} {circumference:.2}",
                                                "stroke-dashoffset": "{-start_off:.2}",
                                                opacity: "{opacity}",
                                                class: "donut-segment",
                                                onmouseenter: move |_| hover_slice.set(Some(ct)),
                                                onclick: move |_| {
                                                    let cur = *selected_slice.read();
                                                    if cur == Some(ct) {
                                                        selected_slice.set(None);
                                                    } else {
                                                        selected_slice.set(Some(ct));
                                                    }
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        // Center text
                        if let Some(fs) = focused_slice {
                            text {
                                x: "80",
                                y: "76",
                                "text-anchor": "middle",
                                class: "donut-center-value",
                                "{format_percent(fs.count, total)}"
                            }
                            text {
                                x: "80",
                                y: "94",
                                "text-anchor": "middle",
                                class: "donut-center-label",
                                "{fs.label} ({fs.count})"
                            }
                        } else {
                            text {
                                x: "80",
                                y: "76",
                                "text-anchor": "middle",
                                class: "donut-center-value",
                                "{total}"
                            }
                            text {
                                x: "80",
                                y: "94",
                                "text-anchor": "middle",
                                class: "donut-center-label",
                                "{plural_entries(total)}"
                            }
                        }
                    }
                }

                div { class: "donut-legend",
                    for slice in data.content_breakdown.iter() {
                        {
                            let ct = slice.content_type;
                            let is_active = focused_ct == Some(ct);
                            let pct_str = format_percent(slice.count, total);
                            rsx! {
                                button {
                                    key: "leg-{ct.as_str()}",
                                    class: if is_active { "donut-legend-row active" } else { "donut-legend-row" },
                                    onmouseenter: move |_| hover_slice.set(Some(ct)),
                                    onclick: move |_| {
                                        let cur = *selected_slice.read();
                                        if cur == Some(ct) {
                                            selected_slice.set(None);
                                        } else {
                                            selected_slice.set(Some(ct));
                                        }
                                    },
                                    span {
                                        class: "legend-swatch",
                                        style: "background-color: {content_type_color(ct)};",
                                    }
                                    span { class: "legend-name", "{slice.label}" }
                                    span { class: "legend-count", "{slice.count}" }
                                    span { class: "legend-pct", "{pct_str}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn HourlyActivityCard(
    data: StatisticsDashboardData,
    mut hover_hour: Signal<Option<usize>>,
) -> Element {
    let hours = data.hourly_activity;
    let total = data.filtered_total;
    let max_val = hours.iter().copied().max().unwrap_or(0);
    let peak_hour = hours
        .iter()
        .enumerate()
        .max_by_key(|&(_, v)| v)
        .map(|(h, v)| (h, *v));
    let hovered = *hover_hour.read();

    let vw = 520.0_f64;
    let vh = 184.0_f64;
    let pad_l = 32.0_f64;
    let pad_r = 10.0_f64;
    let pad_t = 14.0_f64;
    let pad_b = 26.0_f64;
    let plot_w = vw - pad_l - pad_r;
    let plot_h = vh - pad_t - pad_b;
    let base_y = pad_t + plot_h;
    let slot_w = plot_w / 24.0;
    let bar_w = (slot_w * 0.68).max(8.0);
    let y_max = nice_y_max(max_val);

    rsx! {
        div { class: "panel-card chart-card",
            div { class: "chart-card-head",
                div {
                    h2 { class: "chart-title", "Activity by Time of Day" }
                    p { class: "chart-subtitle",
                        if let Some((pk_h, pk_cnt)) = peak_hour {
                            if pk_cnt > 0 {
                                "Peak hour: {pk_h:02}:00–{pk_h:02}:59 ({pk_cnt} {plural_entries(pk_cnt)})"
                            } else {
                                "Local 24-hour distribution"
                            }
                        } else {
                            "Local 24-hour distribution"
                        }
                    }
                }
                div { class: "chart-readout-slot",
                    if let Some(hh) = hovered {
                        {
                            let cnt = hours[hh];
                            rsx! {
                                div { class: "chart-tooltip-pill",
                                    span { class: "tooltip-date", "{hh:02}:00–{hh:02}:59" }
                                    span { class: "tooltip-sep", "·" }
                                    strong { "{cnt} ({format_percent(cnt, total)})" }
                                }
                            }
                        }
                    } else {
                        span { class: "chart-hint", "Hover a bar" }
                    }
                }
            }

            div {
                class: "chart-svg-wrap",
                onmouseleave: move |_| hover_hour.set(None),
                svg {
                    class: "chart-svg",
                    view_box: "0 0 520 184",
                    role: "img",
                    "aria-label": "24-hour clipboard activity bar chart",
                    // Subtle gridlines at 0, half, max
                    for tick in [0, y_max / 2, y_max] {
                        {
                            let ty = base_y - ((tick as f64) / (y_max as f64)) * plot_h;
                            rsx! {
                                g { key: "hy-{tick}",
                                    line {
                                        x1: "{pad_l:.1}",
                                        y1: "{ty:.1}",
                                        x2: "{vw - pad_r:.1}",
                                        y2: "{ty:.1}",
                                        class: if tick == 0 { "chart-axis-line" } else { "chart-grid-line" },
                                    }
                                    text {
                                        x: "{pad_l - 6.0:.1}",
                                        y: "{ty + 3.5:.1}",
                                        class: "chart-axis-label",
                                        "text-anchor": "end",
                                        "{tick}"
                                    }
                                }
                            }
                        }
                    }

                    for h in 0..24usize {
                        {
                            let cnt = hours[h];
                            let bar_h = if cnt == 0 {
                                2.0
                            } else {
                                (((cnt as f64) / (y_max as f64)) * plot_h).max(4.0)
                            };
                            let x = pad_l + (h as f64) * slot_w + (slot_w - bar_w) / 2.0;
                            let y = base_y - bar_h;
                            let is_hovered = hovered == Some(h);
                            let is_peak = peak_hour.map(|(ph, pc)| pc > 0 && ph == h).unwrap_or(false);
                            let fill = if cnt == 0 {
                                "var(--color-rule)"
                            } else if is_hovered || is_peak {
                                "var(--color-sky)"
                            } else {
                                "var(--chart-links)"
                            };
                            let opacity = if cnt == 0 {
                                "0.45"
                            } else if hovered.is_some() && !is_hovered {
                                "0.55"
                            } else {
                                "0.9"
                            };
                            rsx! {
                                g { key: "hr-{h}",
                                    rect {
                                        x: "{x:.1}",
                                        y: "{y:.1}",
                                        width: "{bar_w:.1}",
                                        height: "{bar_h:.1}",
                                        rx: "2.5",
                                        fill: "{fill}",
                                        opacity: "{opacity}",
                                        class: "chart-bar",
                                    }
                                    rect {
                                        x: "{pad_l + (h as f64) * slot_w:.1}",
                                        y: "{pad_t:.1}",
                                        width: "{slot_w:.1}",
                                        height: "{plot_h:.1}",
                                        fill: "transparent",
                                        class: "chart-hit-area",
                                        onmouseenter: move |_| hover_hour.set(Some(h)),
                                        onclick: move |_| hover_hour.set(Some(h)),
                                    }
                                }
                            }
                        }
                    }

                    for tick_h in [0usize, 6, 12, 18, 23] {
                        {
                            let tx = pad_l + (tick_h as f64) * slot_w + slot_w / 2.0;
                            rsx! {
                                text {
                                    key: "hx-{tick_h}",
                                    x: "{tx:.1}",
                                    y: "{vh - 8.0:.1}",
                                    class: "chart-axis-label",
                                    "text-anchor": "middle",
                                    "{tick_h:02}:00"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SourceAppsCard(data: StatisticsDashboardData, mut hover_app: Signal<Option<usize>>) -> Element {
    let apps = &data.top_source_apps;
    let max_app_cnt = apps.first().map(|a| a.count).unwrap_or(0).max(1);
    let attributed_total: usize = apps.iter().map(|a| a.count).sum();
    let hovered = *hover_app.read();

    rsx! {
        div { class: "panel-card chart-card",
            div { class: "chart-card-head",
                div {
                    h2 { class: "chart-title", "Most-Used Source Applications" }
                    p { class: "chart-subtitle",
                        if apps.is_empty() {
                            "Recorded from active window metadata"
                        } else {
                            "{attributed_total} attributed {plural_entries(attributed_total)} in range"
                        }
                    }
                }
            }

            if apps.is_empty() {
                div { class: "chart-empty-inline",
                    div { class: "chart-empty-title", "No source application data available" }
                    p { class: "chart-empty-note",
                        "{data.unattributed_app_count} {plural_entries(data.unattributed_app_count)} in this period did not include active-window app metadata."
                    }
                }
            } else {
                div {
                    class: "hbar-list",
                    onmouseleave: move |_| hover_app.set(None),
                    for (idx, app) in apps.iter().enumerate() {
                        {
                            let pct_bar = ((app.count as f64 / max_app_cnt as f64) * 100.0).max(4.0);
                            let pct_share = format_percent(app.count, data.filtered_total);
                            let is_hovered = hovered == Some(idx);
                            rsx! {
                                div {
                                    key: "app-{app.app_name}",
                                    class: if is_hovered { "hbar-row active" } else { "hbar-row" },
                                    onmouseenter: move |_| hover_app.set(Some(idx)),
                                    div { class: "hbar-top",
                                        span { class: "hbar-name", "{app.app_name}" }
                                        span { class: "hbar-val",
                                            "{app.count} "
                                            span { class: "hbar-share", "({pct_share})" }
                                        }
                                    }
                                    div { class: "hbar-track",
                                        div {
                                            class: "hbar-fill",
                                            style: "width: {pct_bar:.1}%;",
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if data.unattributed_app_count > 0 {
                        p { class: "chart-footnote",
                            "{data.unattributed_app_count} {plural_entries(data.unattributed_app_count)} without app attribution omitted."
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn StorageBreakdownCard(data: StatisticsDashboardData) -> Element {
    let storage = &data.storage;
    let total_disk = storage
        .images_bytes
        .saturating_add(storage.database_file_bytes);
    let img_pct = if total_disk > 0 {
        (storage.images_bytes as f64 / total_disk as f64) * 100.0
    } else {
        0.0
    };
    let db_pct = if total_disk > 0 {
        (storage.database_file_bytes as f64 / total_disk as f64) * 100.0
    } else {
        0.0
    };

    rsx! {
        div { class: "panel-card chart-card",
            div { class: "chart-card-head",
                div {
                    h2 { class: "chart-title", "Storage Usage" }
                    p { class: "chart-subtitle", "Measured on-disk footprint" }
                }
                span { class: "storage-total-badge", "{format_bytes(total_disk)} total" }
            }

            div { class: "storage-stack-wrap",
                div {
                    class: "storage-stack-bar",
                    role: "img",
                    "aria-label": "Storage split between image files and SQLite database",
                    if storage.images_bytes > 0 {
                        div {
                            class: "storage-seg storage-seg-images",
                            style: "width: {img_pct:.1}%;",
                            title: "Images on disk: {format_bytes(storage.images_bytes)}",
                        }
                    }
                    if storage.database_file_bytes > 0 {
                        div {
                            class: "storage-seg storage-seg-db",
                            style: "width: {db_pct:.1}%;",
                            title: "SQLite database & WAL: {format_bytes(storage.database_file_bytes)}",
                        }
                    }
                }

                div { class: "storage-rows",
                    div { class: "storage-row",
                        span { class: "storage-row-label",
                            span {
                                class: "legend-swatch",
                                style: "background-color: var(--chart-images);",
                            }
                            "Images & thumbnails (on disk)"
                        }
                        strong { class: "storage-row-val", "{format_bytes(storage.images_bytes)}" }
                    }
                    div { class: "storage-row",
                        span { class: "storage-row-label",
                            span {
                                class: "legend-swatch",
                                style: "background-color: var(--chart-text);",
                            }
                            "SQLite database & WAL (on disk)"
                        }
                        strong { class: "storage-row-val", "{format_bytes(storage.database_file_bytes)}" }
                    }
                }

                div { class: "storage-payload-box",
                    div { class: "storage-payload-heading", "Content payload inside SQLite" }
                    div { class: "storage-row",
                        span { class: "storage-row-label", "Text & link data" }
                        span { class: "storage-row-val", "{format_bytes(storage.text_links_bytes)}" }
                    }
                    div { class: "storage-row",
                        span { class: "storage-row-label", "File path references" }
                        span { class: "storage-row-val", "{format_bytes(storage.file_refs_bytes)}" }
                    }
                }
            }
        }
    }
}

#[component]
fn WeekdayActivityCard(
    data: StatisticsDashboardData,
    mut hover_weekday: Signal<Option<usize>>,
) -> Element {
    let has_enough_span = data.distinct_active_days >= 2 && data.filtered_total >= 3;
    let weekdays = data.weekday_activity;
    let total = data.filtered_total;
    let max_val = weekdays.iter().copied().max().unwrap_or(0);
    let peak_wd = weekdays
        .iter()
        .enumerate()
        .max_by_key(|&(_, v)| v)
        .map(|(w, v)| (w, *v));
    let hovered = *hover_weekday.read();

    let vw = 460.0_f64;
    let vh = 184.0_f64;
    let pad_l = 32.0_f64;
    let pad_r = 12.0_f64;
    let pad_t = 14.0_f64;
    let pad_b = 26.0_f64;
    let plot_w = vw - pad_l - pad_r;
    let plot_h = vh - pad_t - pad_b;
    let base_y = pad_t + plot_h;
    let slot_w = plot_w / 7.0;
    let bar_w = (slot_w * 0.56).min(36.0);
    let y_max = nice_y_max(max_val);

    rsx! {
        div { class: "panel-card chart-card",
            div { class: "chart-card-head",
                div {
                    h2 { class: "chart-title", "Activity by Day of Week" }
                    p { class: "chart-subtitle",
                        if has_enough_span {
                            if let Some((pw, pc)) = peak_wd {
                                "Most active on {WEEKDAY_FULL_LABELS[pw]} ({pc} {plural_entries(pc)})"
                            } else {
                                "Monday through Sunday pattern"
                            }
                        } else {
                            "Requires activity across 2+ distinct days"
                        }
                    }
                }
                if has_enough_span {
                    div { class: "chart-readout-slot",
                        if let Some(hw) = hovered {
                            {
                                let cnt = weekdays[hw];
                                rsx! {
                                    div { class: "chart-tooltip-pill",
                                        span { class: "tooltip-date", "{WEEKDAY_FULL_LABELS[hw]}" }
                                        span { class: "tooltip-sep", "·" }
                                        strong { "{cnt} ({format_percent(cnt, total)})" }
                                    }
                                }
                            }
                        } else {
                            span { class: "chart-hint", "Hover a day" }
                        }
                    }
                }
            }

            if !has_enough_span {
                div { class: "chart-empty-inline",
                    div { class: "chart-empty-title", "Not enough multi-day history yet" }
                    p { class: "chart-empty-note",
                        "Weekly patterns unlock once this period includes activity on at least 2 different days and 3+ entries."
                    }
                }
            } else {
                div {
                    class: "chart-svg-wrap",
                    onmouseleave: move |_| hover_weekday.set(None),
                    svg {
                        class: "chart-svg",
                        view_box: "0 0 460 184",
                        role: "img",
                        "aria-label": "Clipboard activity by day of week bar chart",
                        for tick in [0, y_max / 2, y_max] {
                            {
                                let ty = base_y - ((tick as f64) / (y_max as f64)) * plot_h;
                                rsx! {
                                    g { key: "wy-{tick}",
                                        line {
                                            x1: "{pad_l:.1}",
                                            y1: "{ty:.1}",
                                            x2: "{vw - pad_r:.1}",
                                            y2: "{ty:.1}",
                                            class: if tick == 0 { "chart-axis-line" } else { "chart-grid-line" },
                                        }
                                        text {
                                            x: "{pad_l - 6.0:.1}",
                                            y: "{ty + 3.5:.1}",
                                            class: "chart-axis-label",
                                            "text-anchor": "end",
                                            "{tick}"
                                        }
                                    }
                                }
                            }
                        }

                        for wd in 0..7usize {
                            {
                                let cnt = weekdays[wd];
                                let bar_h = if cnt == 0 {
                                    2.0
                                } else {
                                    (((cnt as f64) / (y_max as f64)) * plot_h).max(4.0)
                                };
                                let x = pad_l + (wd as f64) * slot_w + (slot_w - bar_w) / 2.0;
                                let y = base_y - bar_h;
                                let cx = pad_l + (wd as f64) * slot_w + slot_w / 2.0;
                                let is_hovered = hovered == Some(wd);
                                let is_peak = peak_wd.map(|(pw, pc)| pc > 0 && pw == wd).unwrap_or(false);
                                let fill = if cnt == 0 {
                                    "var(--color-rule)"
                                } else if is_hovered || is_peak {
                                    "var(--chart-files)"
                                } else {
                                    "var(--color-sky)"
                                };
                                let opacity = if cnt == 0 {
                                    "0.45"
                                } else if hovered.is_some() && !is_hovered {
                                    "0.55"
                                } else {
                                    "0.9"
                                };
                                rsx! {
                                    g { key: "wd-{wd}",
                                        rect {
                                            x: "{x:.1}",
                                            y: "{y:.1}",
                                            width: "{bar_w:.1}",
                                            height: "{bar_h:.1}",
                                            rx: "4",
                                            fill: "{fill}",
                                            opacity: "{opacity}",
                                            class: "chart-bar",
                                        }
                                        text {
                                            x: "{cx:.1}",
                                            y: "{vh - 8.0:.1}",
                                            class: "chart-axis-label",
                                            "text-anchor": "middle",
                                            "{WEEKDAY_LABELS[wd]}"
                                        }
                                        rect {
                                            x: "{pad_l + (wd as f64) * slot_w:.1}",
                                            y: "{pad_t:.1}",
                                            width: "{slot_w:.1}",
                                            height: "{plot_h:.1}",
                                            fill: "transparent",
                                            class: "chart-hit-area",
                                            onmouseenter: move |_| hover_weekday.set(Some(wd)),
                                            onclick: move |_| hover_weekday.set(Some(wd)),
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
}
