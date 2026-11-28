use crate::app::AppService;
use crate::models::{
    ClipboardEntry, ContentType, DateFilter, SearchQuery, SortOrder, ThemeMode, ViewMode,
};
use crate::ui::dashboard::Dashboard;
use crate::ui::preview_modal::PreviewModal;
use crate::ui::search_bar::SearchBar;
use crate::ui::settings::SettingsView;
use crate::ui::sidebar::{NavSection, Sidebar};
use crate::ui::snippets::SnippetsView;
use crate::ui::stats::StatsView;
use dioxus::prelude::*;
use gtk::prelude::ObjectExt;
use std::path::Path;
use std::time::Duration;

const STYLE_CSS: &str = include_str!("../../assets/style.css");

fn quit_app() {
    std::process::exit(0);
}

fn sync_gtk_clipboard(service: AppService) {
    gtk::glib::idle_add_once(move || {
        let cb = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        let svc_img = service.clone();
        cb.request_image(move |_, pixbuf_opt| {
            if let Some(pixbuf) = pixbuf_opt {
                let pixel_bytes = pixbuf.read_pixel_bytes();
                if !svc_img.should_encode_gtk_pixels(pixel_bytes.as_ref()) {
                    return;
                }
                if let Ok(png_bytes) = pixbuf.save_to_bufferv("png", &[]) {
                    svc_img.ingest_gtk_image(png_bytes);
                }
            }
        });
        let svc_txt = service;
        cb.request_text(move |_, text_opt| {
            if let Some(text) = text_opt {
                svc_txt.ingest_gtk_text(text.to_string());
            }
        });
    });
}

fn attach_gtk_clipboard_listener(service: AppService) {
    gtk::glib::idle_add_once(move || {
        let cb = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        let svc = service.clone();
        cb.connect("owner-change", false, move |_| {
            sync_gtk_clipboard(svc.clone());
            None
        });
    });
}

#[component]
pub fn ClipCraftUi() -> Element {
    let service = use_context::<AppService>();

    let mut active_section = use_signal(|| NavSection::All);
    let mut search_draft = use_signal(String::new);
    let mut debounced_search = use_signal(String::new);
    let mut type_filter = use_signal(|| Option::<ContentType>::None);
    let mut date_filter = use_signal(|| DateFilter::All);
    let mut sort_order = use_signal(|| SortOrder::Newest);
    let mut selected_folder = use_signal(|| Option::<i64>::None);
    let mut selected_tag = use_signal(|| Option::<i64>::None);
    let mut page_limit = use_signal(|| 25usize);
    let mut selected_card_idx = use_signal(|| Option::<usize>::None);
    let mut preview_entry = use_signal(|| Option::<ClipboardEntry>::None);
    let mut toast_msg = use_signal(|| Option::<String>::None);
    let mut revision_tick = use_signal(|| service.revision());

    // Background revision watcher + event-driven GTK clipboard listener
    let svc_poll = service.clone();
    use_effect(move || {
        crate::ui::configure_gtk_window_controls();
        attach_gtk_clipboard_listener(svc_poll.clone());
        sync_gtk_clipboard(svc_poll.clone());
        let svc = svc_poll.clone();
        spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                let rev = svc.revision();
                if rev != *revision_tick.read() {
                    revision_tick.set(rev);
                }
            }
        });
    });

    // Debounce search input by 180ms
    use_effect(move || {
        let current = search_draft.read().clone();
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(180)).await;
            if *search_draft.read() == current && *debounced_search.read() != current {
                debounced_search.set(current);
            }
        });
    });

    let _rev = *revision_tick.read();
    let current_section = *active_section.read();
    let settings = service.get_settings();
    let stats = service.get_stats();
    let exclusions = if current_section == NavSection::Settings {
        service.list_exclusions()
    } else {
        Vec::new()
    };
    let folders = service.list_folders();
    let tags = service.list_tags();
    let snippets = if current_section == NavSection::Snippets {
        service.list_snippets(*selected_folder.read())
    } else {
        Vec::new()
    };
    let monitor_status = service.monitor_status();

    let effective_type = active_section
        .read()
        .content_filter()
        .or(*type_filter.read());

    let limit = *page_limit.read();
    let query = SearchQuery {
        text: debounced_search.read().clone(),
        content_type: effective_type,
        date_filter: *date_filter.read(),
        sort_order: *sort_order.read(),
        folder_id: *selected_folder.read(),
        tag_id: *selected_tag.read(),
        only_pinned: *active_section.read() == NavSection::Pinned,
        only_favorites: *active_section.read() == NavSection::Favorites,
        limit: limit + 1,
        offset: 0,
    };

    let mut entries = service.query_entries(&query);
    let has_more = entries.len() > limit;
    if has_more {
        entries.truncate(limit);
    }

    let theme_attr = settings.theme.as_str();
    let accent_attr = settings.accent_color.as_str();
    let density_attr = settings.layout_density.as_str();
    let card_size_attr = settings.card_size.as_str();

    let mut show_toast = move |msg: &str| {
        toast_msg.set(Some(msg.to_string()));
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(2200)).await;
            toast_msg.set(None);
        });
    };

    let svc_copy = service.clone();
    let svc_pin = service.clone();
    let svc_fav = service.clone();
    let svc_del = service.clone();
    let svc_clear = service.clone();
    let svc_clear_imgs = service.clone();
    let svc_priv = service.clone();
    let svc_pause = service.clone();
    let svc_theme = service.clone();
    let svc_view = service.clone();
    let svc_save = service.clone();
    let svc_menu_save = service.clone();
    let svc_add_ex = service.clone();
    let svc_rem_ex = service.clone();
    let svc_mk_folder = service.clone();
    let svc_rm_folder = service.clone();
    let svc_rm_tag = service.clone();
    let svc_snip_copy = service.clone();
    let svc_snip_create = service.clone();
    let svc_snip_update = service.clone();
    let svc_snip_del = service.clone();
    let svc_export = service.clone();
    let svc_import = service.clone();
    let svc_backup = service.clone();
    let svc_restore = service.clone();
    let svc_modal_copy = service.clone();
    let svc_modal_copy_txt = service.clone();
    let svc_modal_replace = service.clone();
    let svc_modal_pin = service.clone();
    let svc_modal_fav = service.clone();
    let svc_modal_folder = service.clone();
    let svc_modal_add_tag = service.clone();
    let svc_modal_rm_tag = service.clone();
    let svc_modal_del = service.clone();

    let nav_count = entries.len();
    let nav_entries = entries.clone();
    let svc_kbd_copy = service.clone();

    let svc_focus_sync = service.clone();
    let svc_hover_sync = service.clone();

    rsx! {
        style { "{STYLE_CSS}" }
        div {
            class: "app-shell",
            "data-theme": "{theme_attr}",
            "data-accent": "{accent_attr}",
            "data-density": "{density_attr}",
            "data-card-size": "{card_size_attr}",
            onfocus: move |_| {
                svc_focus_sync.poll_now();
                sync_gtk_clipboard(svc_focus_sync.clone());
            },
            onmouseenter: move |_| {
                svc_hover_sync.poll_now();
                sync_gtk_clipboard(svc_hover_sync.clone());
            },
            onkeydown: move |ev| {
                if current_section == NavSection::Settings {
                    return;
                }
                if preview_entry.read().is_some() {
                    if ev.key() == Key::Escape {
                        preview_entry.set(None);
                    }
                    return;
                }
                match ev.key() {
                    Key::ArrowDown if nav_count > 0 => {
                        let next = match *selected_card_idx.read() {
                            Some(i) => (i + 1).min(nav_count - 1),
                            None => 0,
                        };
                        selected_card_idx.set(Some(next));
                    }
                    Key::ArrowUp if nav_count > 0 => {
                        let next = match *selected_card_idx.read() {
                            Some(i) => i.saturating_sub(1),
                            None => 0,
                        };
                        selected_card_idx.set(Some(next));
                    }
                    Key::Enter => {
                        if let Some(idx) = *selected_card_idx.read() {
                            if let Some(entry) = nav_entries.get(idx) {
                                if svc_kbd_copy.restore_to_clipboard(entry.id).is_ok() {
                                    show_toast("Copied selected entry");
                                }
                            }
                        }
                    }
                    Key::Escape => {
                        selected_card_idx.set(None);
                    }
                    _ => {}
                }
            },

            Sidebar {
                active: *active_section.read(),
                stats: stats.clone(),
                settings: settings.clone(),
                folders: folders.clone(),
                tags: tags.clone(),
                selected_folder: *selected_folder.read(),
                selected_tag: *selected_tag.read(),
                backend_name: service.backend_name(),
                monitor_status: monitor_status,
                on_select: move |sec| {
                    active_section.set(sec);
                    selected_card_idx.set(None);
                    if sec.content_filter().is_some() {
                        type_filter.set(None);
                    }
                },
                on_select_folder: move |fid| {
                    selected_folder.set(fid);
                    page_limit.set(60);
                },
                on_create_folder: move |name: String| {
                    if let Err(e) = svc_mk_folder.create_folder(&name, "#A9C5FF") {
                        show_toast(&e);
                    } else {
                        revision_tick.set(svc_mk_folder.revision());
                        show_toast("Folder created");
                    }
                },
                on_delete_folder: move |fid| {
                    if svc_rm_folder.delete_folder(fid).is_ok() {
                        if *selected_folder.read() == Some(fid) {
                            selected_folder.set(None);
                        }
                        revision_tick.set(svc_rm_folder.revision());
                        show_toast("Folder removed (entries kept)");
                    }
                },
                on_select_tag: move |tid| {
                    selected_tag.set(tid);
                    page_limit.set(25);
                },
                on_delete_tag: move |tid| {
                    if svc_rm_tag.delete_tag(tid).is_ok() {
                        if *selected_tag.read() == Some(tid) {
                            selected_tag.set(None);
                        }
                        revision_tick.set(svc_rm_tag.revision());
                        show_toast("Tag deleted");
                    }
                },
                on_toggle_private: move |_| {
                    let mut next = svc_priv.get_settings();
                    next.private_mode = !next.private_mode;
                    let _ = svc_priv.save_settings(&next);
                    revision_tick.set(svc_priv.revision());
                    show_toast(if next.private_mode { "Private mode enabled" } else { "Private mode disabled" });
                },
                on_toggle_pause: move |_| {
                    let mut next = svc_pause.get_settings();
                    next.monitoring_paused = !next.monitoring_paused;
                    let _ = svc_pause.save_settings(&next);
                    revision_tick.set(svc_pause.revision());
                    show_toast(if next.monitoring_paused { "Monitoring paused" } else { "Monitoring resumed" });
                },
                on_toggle_theme: move |_| {
                    let mut next = svc_theme.get_settings();
                    next.theme = if next.theme == ThemeMode::Light {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                    let _ = svc_theme.save_settings(&next);
                    revision_tick.set(svc_theme.revision());
                },
                on_save_settings: move |next| {
                    if svc_menu_save.save_settings(&next).is_ok() {
                        revision_tick.set(svc_menu_save.revision());
                        show_toast("Settings updated");
                    }
                },
                on_quit: move |_| {
                    quit_app();
                },
            }

            main { class: "main-area",
                if !matches!(
                    *active_section.read(),
                    NavSection::Settings | NavSection::Snippets | NavSection::Statistics
                ) {
                    SearchBar {
                        search_text: search_draft.read().clone(),
                        type_filter: *type_filter.read(),
                        date_filter: *date_filter.read(),
                        sort_order: *sort_order.read(),
                        view_mode: settings.view_mode,
                        on_search: move |txt| {
                            search_draft.set(txt);
                            page_limit.set(60);
                        },
                        on_type_change: move |ct| {
                            type_filter.set(ct);
                            page_limit.set(60);
                        },
                        on_date_change: move |df| {
                            date_filter.set(df);
                            page_limit.set(60);
                        },
                        on_sort_change: move |so| sort_order.set(so),
                        on_view_change: move |vm: ViewMode| {
                            let mut next = svc_view.get_settings();
                            next.view_mode = vm;
                            let _ = svc_view.save_settings(&next);
                            revision_tick.set(svc_view.revision());
                        },
                    }

                    Dashboard {
                        section: *active_section.read(),
                        entries: entries,
                        selected_index: *selected_card_idx.read(),
                        has_more: has_more,
                        view_mode: settings.view_mode,
                        private_mode: settings.private_mode,
                        monitoring_paused: settings.monitoring_paused,
                        on_copy: move |id| {
                            match svc_copy.restore_to_clipboard(id) {
                                Ok(_) => show_toast("Copied to clipboard"),
                                Err(e) => show_toast(&format!("Copy failed: {}", e)),
                            }
                        },
                        on_pin: move |id| {
                            if let Ok(pinned) = svc_pin.toggle_pin(id) {
                                revision_tick.set(svc_pin.revision());
                                show_toast(if pinned { "Pinned entry" } else { "Unpinned entry" });
                            }
                        },
                        on_favorite: move |id| {
                            if let Ok(fav) = svc_fav.toggle_favorite(id) {
                                revision_tick.set(svc_fav.revision());
                                show_toast(if fav { "Added to favorites" } else { "Removed from favorites" });
                            }
                        },
                        on_preview: move |entry| preview_entry.set(Some(entry)),
                        on_delete: move |id| {
                            if svc_del.delete_entry(id).is_ok() {
                                revision_tick.set(svc_del.revision());
                                show_toast("Entry deleted");
                            }
                        },
                        on_load_more: move |_| {
                            let cur = *page_limit.read();
                            page_limit.set(cur + 60);
                        },
                        on_clear_history: move |_| {
                            if svc_clear.clear_history(true).is_ok() {
                                revision_tick.set(svc_clear.revision());
                                show_toast("Cleared unpinned history");
                            }
                        },
                    }
                } else if *active_section.read() == NavSection::Snippets {
                    SnippetsView {
                        snippets: snippets,
                        folders: folders.clone(),
                        on_copy: move |text: String| {
                            if svc_snip_copy.copy_raw_text(&text).is_ok() {
                                show_toast("Snippet copied to clipboard");
                            }
                        },
                        on_create: move |(name, content, fid, tgs): (String, String, Option<i64>, Vec<String>)| {
                            if svc_snip_create.create_snippet(&name, &content, fid, &tgs).is_ok() {
                                revision_tick.set(svc_snip_create.revision());
                                show_toast("Snippet saved");
                            }
                        },
                        on_update: move |(id, name, content, fid, tgs): (i64, String, String, Option<i64>, Vec<String>)| {
                            if svc_snip_update.update_snippet(id, &name, &content, fid, &tgs).is_ok() {
                                revision_tick.set(svc_snip_update.revision());
                                show_toast("Snippet updated");
                            }
                        },
                        on_delete: move |id| {
                            if svc_snip_del.delete_snippet(id).is_ok() {
                                revision_tick.set(svc_snip_del.revision());
                                show_toast("Snippet deleted");
                            }
                        },
                    }
                } else if *active_section.read() == NavSection::Statistics {
                    StatsView {
                        stats: stats.clone(),
                        backend_name: service.backend_name(),
                    }
                } else {
                    SettingsView {
                        settings: settings.clone(),
                        exclusions: exclusions,
                        stats: stats,
                        on_save: move |next| {
                            if svc_save.save_settings(&next).is_ok() {
                                revision_tick.set(svc_save.revision());
                                show_toast("Settings saved");
                            }
                        },
                        on_add_exclusion: move |app_name: String| {
                            if svc_add_ex.add_exclusion(&app_name).is_ok() {
                                revision_tick.set(svc_add_ex.revision());
                                show_toast("Added excluded app");
                            }
                        },
                        on_remove_exclusion: move |id| {
                            if svc_rem_ex.remove_exclusion(id).is_ok() {
                                revision_tick.set(svc_rem_ex.revision());
                            }
                        },
                        on_clear_history: move |keep_pinned| {
                            if svc_clear.clear_history(keep_pinned).is_ok() {
                                revision_tick.set(svc_clear.revision());
                                show_toast("Clipboard history cleared");
                            }
                        },
                        on_clear_images: move |keep_pinned| {
                            if svc_clear_imgs.clear_images(keep_pinned).is_ok() {
                                revision_tick.set(svc_clear_imgs.revision());
                                show_toast("Unpinned images cleared");
                            }
                        },
                        on_export: move |(path, inc_imgs): (String, bool)| {
                            match svc_export.export_bundle(Path::new(&path), inc_imgs) {
                                Ok(sum) => show_toast(&format!(
                                    "Exported {} entries, {} snippets",
                                    sum.entries_exported, sum.snippets_exported
                                )),
                                Err(e) => show_toast(&e),
                            }
                        },
                        on_import: move |path: String| {
                            match svc_import.import_bundle(Path::new(&path)) {
                                Ok(sum) => {
                                    revision_tick.set(svc_import.revision());
                                    show_toast(&format!(
                                        "Imported {} entries ({} skipped)",
                                        sum.entries_imported, sum.duplicates_skipped
                                    ));
                                }
                                Err(e) => show_toast(&e),
                            }
                        },
                        on_backup: move |path: String| {
                            match svc_backup.backup_database(Path::new(&path)) {
                                Ok(_) => show_toast("Database backup created"),
                                Err(e) => show_toast(&e),
                            }
                        },
                        on_restore: move |path: String| {
                            match svc_restore.restore_database(Path::new(&path)) {
                                Ok(_) => {
                                    revision_tick.set(svc_restore.revision());
                                    show_toast("Database restored");
                                }
                                Err(e) => show_toast(&e),
                            }
                        },
                    }
                }
            }

            if let Some(entry) = preview_entry.read().clone() {
                PreviewModal {
                    entry: entry,
                    folders: folders,
                    all_tags: tags,
                    on_close: move |_| preview_entry.set(None),
                    on_copy: move |id| {
                        if svc_modal_copy.restore_to_clipboard(id).is_ok() {
                            show_toast("Copied to clipboard");
                        }
                    },
                    on_copy_text: move |text: String| {
                        if svc_modal_copy_txt.copy_raw_text(&text).is_ok() {
                            show_toast("Copied transformed text");
                        }
                    },
                    on_replace_text: move |(id, text): (i64, String)| {
                        if svc_modal_replace.update_entry_text(id, &text).is_ok() {
                            revision_tick.set(svc_modal_replace.revision());
                            if let Some(updated) = svc_modal_replace.get_entry(id) {
                                preview_entry.set(Some(updated));
                            }
                            show_toast("Entry updated");
                        }
                    },
                    on_pin: move |id| {
                        if let Ok(pinned) = svc_modal_pin.toggle_pin(id) {
                            revision_tick.set(svc_modal_pin.revision());
                            if let Some(updated) = svc_modal_pin.get_entry(id) {
                                preview_entry.set(Some(updated));
                            }
                            show_toast(if pinned { "Pinned" } else { "Unpinned" });
                        }
                    },
                    on_favorite: move |id| {
                        if let Ok(fav) = svc_modal_fav.toggle_favorite(id) {
                            revision_tick.set(svc_modal_fav.revision());
                            if let Some(updated) = svc_modal_fav.get_entry(id) {
                                preview_entry.set(Some(updated));
                            }
                            show_toast(if fav { "Favorited" } else { "Unfavorited" });
                        }
                    },
                    on_assign_folder: move |(id, fid): (i64, Option<i64>)| {
                        if svc_modal_folder.assign_entry_folder(id, fid).is_ok() {
                            revision_tick.set(svc_modal_folder.revision());
                            if let Some(updated) = svc_modal_folder.get_entry(id) {
                                preview_entry.set(Some(updated));
                            }
                            show_toast("Folder updated");
                        }
                    },
                    on_add_tag: move |(id, name): (i64, String)| {
                        if let Ok(tid) = svc_modal_add_tag.create_tag(&name, "#A6DDB5") {
                            let _ = svc_modal_add_tag.add_tag_to_entry(id, tid);
                            revision_tick.set(svc_modal_add_tag.revision());
                            if let Some(updated) = svc_modal_add_tag.get_entry(id) {
                                preview_entry.set(Some(updated));
                            }
                        }
                    },
                    on_remove_tag: move |(id, tid): (i64, i64)| {
                        if svc_modal_rm_tag.remove_tag_from_entry(id, tid).is_ok() {
                            revision_tick.set(svc_modal_rm_tag.revision());
                            if let Some(updated) = svc_modal_rm_tag.get_entry(id) {
                                preview_entry.set(Some(updated));
                            }
                        }
                    },
                    on_delete: move |id| {
                        if svc_modal_del.delete_entry(id).is_ok() {
                            revision_tick.set(svc_modal_del.revision());
                            show_toast("Entry deleted");
                        }
                    },
                }
            }

            if let Some(msg) = toast_msg.read().clone() {
                div { class: "toast", "{msg}" }
            }
        }
    }
}
