pub mod app;
pub mod cards;
pub mod command_palette;
pub mod dashboard;
pub mod onboarding;
pub mod paste_guard_modal;
pub mod popup;
pub mod preview_modal;
pub mod rules;
pub mod search_bar;
pub mod settings;
pub mod shortcuts_ui;
pub mod sidebar;
pub mod snippets;
pub mod stats;
pub mod timeline;
pub mod versions;

pub use app::ClipCraftUi;
pub use onboarding::OnboardingOnlyUi;
pub use popup::QuickPopupUi;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use dioxus::prelude::*;
use std::fs;
use std::sync::OnceLock;

const FONT_MONDWEST_OTF: &[u8] = include_bytes!("../../assets/fonts/PPMondwest-Regular.otf");
const FONT_JACQUARD_TTF: &[u8] = include_bytes!("../../assets/fonts/Jacquard12-Regular.ttf");
const FONT_ALBERTSANS_TTF: &[u8] =
    include_bytes!("../../assets/fonts/AlbertSans-VariableFont_wght.ttf");
const FONT_INTER_TTF: &[u8] = include_bytes!("../../assets/fonts/Inter-VariableFont_opsz,wght.ttf");
const BASE_STYLE_CSS: &str = include_str!("../../assets/style.css");

static COMPILED_CSS: OnceLock<String> = OnceLock::new();

/// Returns CSS with all four `DESIGN.md` font faces embedded as base64 `@font-face` rules
/// so WebKitGTK renders offline identically in development and packaged RPM/DEB installs.
pub fn compiled_stylesheet() -> &'static str {
    COMPILED_CSS.get_or_init(|| {
        let mw_b64 = STANDARD.encode(FONT_MONDWEST_OTF);
        let jq_b64 = STANDARD.encode(FONT_JACQUARD_TTF);
        let af_b64 = STANDARD.encode(FONT_ALBERTSANS_TTF);
        let in_b64 = STANDARD.encode(FONT_INTER_TTF);

        format!(
            "@font-face {{\n\
               font-family: 'ppmondwest';\n\
               src: url('data:font/otf;base64,{mw_b64}') format('opentype');\n\
               font-weight: 100 900;\n\
               font-style: normal;\n\
               font-display: swap;\n\
             }}\n\
             @font-face {{\n\
               font-family: 'Jacquard 12';\n\
               src: url('data:font/ttf;base64,{jq_b64}') format('truetype');\n\
               font-weight: 400;\n\
               font-style: normal;\n\
               font-display: swap;\n\
             }}\n\
             @font-face {{\n\
               font-family: 'af';\n\
               src: url('data:font/ttf;base64,{af_b64}') format('truetype');\n\
               font-weight: 100 900;\n\
               font-style: normal;\n\
               font-display: swap;\n\
             }}\n\
             @font-face {{\n\
               font-family: 'Inter';\n\
               src: url('data:font/ttf;base64,{in_b64}') format('truetype');\n\
               font-weight: 100 900;\n\
               font-style: normal;\n\
               font-display: swap;\n\
             }}\n\
             {BASE_STYLE_CSS}"
        )
    })
}

/// DESIGN.md 12x16px hardware chevron capsule beside primary actions.
#[component]
pub fn ChevronCapsule() -> Element {
    rsx! {
        span { class: "chevron-capsule", "aria-hidden": "true",
            svg {
                width: "6",
                height: "10",
                view_box: "0 0 6 10",
                fill: "none",
                path {
                    d: "M1 1.5L4.5 5L1 8.5",
                    stroke: "currentColor",
                    stroke_width: "1.6",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                }
            }
        }
    }
}

/// DESIGN.md stepped mint horizon stripes (6px bands with 2px gaps).
#[component]
pub fn HorizonStripes() -> Element {
    rsx! {
        div { class: "horizon-stripes", "aria-hidden": "true",
            div { class: "horizon-stripe stripe-1" }
            div { class: "horizon-stripe stripe-2" }
            div { class: "horizon-stripe stripe-3" }
        }
    }
}

/// Compact crisp pastoral pixel sprout specimen (< 80px) per DESIGN.md & Hallmark Gate 80.
#[component]
pub fn PixelSproutMark() -> Element {
    rsx! {
        svg {
            class: "pixel-specimen",
            "aria-hidden": "true",
            width: "56",
            height: "72",
            view_box: "0 0 14 18",
            shape_rendering: "crispEdges",
            rect { x: "6", y: "2", width: "2", height: "2", fill: "#ffe68a" }
            rect { x: "4", y: "4", width: "2", height: "2", fill: "#ffe68a" }
            rect { x: "8", y: "4", width: "2", height: "2", fill: "#ffe68a" }
            rect { x: "6", y: "4", width: "2", height: "2", fill: "#f7d6c2" }
            rect { x: "6", y: "6", width: "2", height: "2", fill: "#ffe68a" }
            rect { x: "6", y: "8", width: "2", height: "8", fill: "#576a6a" }
            rect { x: "3", y: "10", width: "3", height: "2", fill: "#a0d7d1" }
            rect { x: "8", y: "11", width: "3", height: "2", fill: "#a0d7d1" }
            rect { x: "4", y: "16", width: "6", height: "1", fill: "#dee2de" }
        }
    }
}

pub fn configure_gtk_theme(theme: crate::models::ThemeMode) {
    use gtk::prelude::*;

    let prefer_dark = crate::system::theme::is_effective_dark(theme);
    if let Some(settings) = gtk::Settings::default() {
        if settings.is_gtk_application_prefer_dark_theme() != prefer_dark {
            settings.set_gtk_application_prefer_dark_theme(prefer_dark);
        }
    }
}

pub fn configure_gtk_window_controls() {
    use dioxus::desktop::tao::platform::unix::WindowExtUnix;
    use gtk::prelude::*;

    let desktop = dioxus::desktop::window();
    let gtk_win = desktop.window.gtk_window().clone();
    gtk::glib::idle_add_local_once(move || {
        if let Some(titlebar) = gtk_win.titlebar() {
            let drag_area = if let Ok(event_box) = titlebar.clone().downcast::<gtk::EventBox>() {
                event_box.set_above_child(false);
                if let Some(child) = event_box.child() {
                    if let Ok(header) = child.downcast::<gtk::HeaderBar>() {
                        header.set_show_close_button(true);
                    }
                }
                event_box
            } else {
                if let Ok(header) = titlebar.clone().downcast::<gtk::HeaderBar>() {
                    header.set_show_close_button(true);
                }
                let event_box = gtk::EventBox::new();
                event_box.set_above_child(false);
                let no_titlebar: Option<&gtk::Widget> = None;
                gtk_win.set_titlebar(no_titlebar);
                event_box.add(&titlebar);
                gtk_win.set_titlebar(Some(&event_box));
                event_box
            };
            drag_area.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
            let gtk_win_for_drag = gtk_win.clone();
            drag_area.connect_button_press_event(move |_, event| {
                if event.button() != 1 {
                    return gtk::glib::Propagation::Proceed;
                }
                let (x, y) = event.root();
                gtk_win_for_drag.begin_move_drag(
                    event.button() as i32,
                    x.round() as i32,
                    y.round() as i32,
                    event.time(),
                );
                gtk::glib::Propagation::Stop
            });
        }
        gtk_win.set_deletable(true);
    });
}

pub fn file_to_data_uri(path: &str, mime: &str) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let b64 = STANDARD.encode(bytes);
    Some(format!("data:{};base64,{}", mime, b64))
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn format_relative_time(dt: chrono::DateTime<chrono::Utc>) -> String {
    let diff = chrono::Utc::now() - dt;
    if diff.num_seconds() < 60 {
        "Just now".to_string()
    } else if diff.num_minutes() < 60 {
        format!("{}m ago", diff.num_minutes())
    } else if diff.num_hours() < 24 {
        format!("{}h ago", diff.num_hours())
    } else if diff.num_days() < 30 {
        format!("{}d ago", diff.num_days())
    } else {
        dt.format("%b %d, %Y").to_string()
    }
}
