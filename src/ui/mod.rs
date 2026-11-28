pub mod app;
pub mod cards;
pub mod command_palette;
pub mod dashboard;
pub mod paste_guard_modal;
pub mod paste_kits;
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
pub use popup::QuickPopupUi;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::fs;

pub fn configure_gtk_window_controls() {
    use dioxus::desktop::tao::platform::unix::WindowExtUnix;
    use gtk::prelude::*;

    let desktop = dioxus::desktop::window();
    let gtk_win = desktop.window.gtk_window().clone();
    gtk::glib::idle_add_local_once(move || {
        if let Some(titlebar) = gtk_win.titlebar() {
            if let Ok(eb) = titlebar.downcast::<gtk::EventBox>() {
                eb.set_above_child(false);
                if let Some(child) = eb.child() {
                    if let Ok(header) = child.downcast::<gtk::HeaderBar>() {
                        header.set_show_close_button(true);
                        eb.remove(&header);
                        gtk_win.set_titlebar(Some(&header));
                    }
                }
            }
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
