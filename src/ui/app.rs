use crate::app::paste_guard::{assess_paste_risk, PasteGuardAssessment};
use crate::app::AppService;
use crate::models::{
    ClipboardEntry, ContentType, DateFilter, SearchQuery, SortOrder, ThemeMode, UserSettings,
    ViewMode, WorkspaceDeleteAction,
};
use crate::ui::command_palette::CommandPaletteModal;
use crate::ui::dashboard::Dashboard;
use crate::ui::onboarding::OnboardingFlow;
use crate::ui::paste_guard_modal::PasteGuardModal;
use crate::ui::preview_modal::PreviewModal;
use crate::ui::rules::{RuleCreatePayload, RulesView};
use crate::ui::search_bar::SearchBar;
use crate::ui::settings::SettingsView;
use crate::ui::sidebar::{NavSection, Sidebar};
use crate::ui::snippets::SnippetsView;
use crate::ui::stats::StatsView;
use crate::ui::timeline::TimelineView;
use crate::ui::versions::VersionsView;
use dioxus::prelude::*;
use gtk::prelude::ObjectExt;
use std::path::Path;
use std::time::Duration;

fn quit_app() {
    std::process::exit(0);
}

fn start_update_check(
    service: AppService,
    automatic: bool,
    mut checking: Signal<bool>,
    mut error_message: Signal<Option<String>>,
) {
    if *checking.read() {
        return;
    }
    checking.set(true);
    error_message.set(None);

    spawn(async move {
        let result = tokio::task::spawn_blocking(move || {
            if automatic {
                service.check_for_updates_automatically()
            } else {
                service.check_for_updates_manually()
            }
        })
        .await
        .map_err(|error| error.to_string())
        .and_then(|result| result);
        checking.set(false);

        if automatic {
            if let Err(error) = result {
                tracing::warn!("Automatic update check failed: {error}");
                error_message.set(Some(format!("Automatic update check failed: {error}")));
            }
        } else if let Err(error) = result {
            error_message.set(Some(error));
        }
    });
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
    let mut pending_version_entry_id = use_signal(|| Option::<i64>::None);
    let mut palette_open = use_signal(|| false);
    let mut sidebar_collapsed = use_signal(|| false);
    let mut replay_onboarding = use_signal(|| false);
    let mut guard_prompt = use_signal(|| Option::<(i64, PasteGuardAssessment, String)>::None);
    let mut startup_update_check_started = use_signal(|| false);
    let update_checking = use_signal(|| false);
    let update_check_error = use_signal(|| Option::<String>::None);
    let mut smart_search = use_signal(|| false);
    let mut smart_results = use_signal(|| Option::<Vec<ClipboardEntry>>::None);
    let smart_loading = use_signal(|| false);
    let mut smart_error = use_signal(|| Option::<String>::None);
    let smart_generation = use_hook(|| std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)));
    let semantic_job_busy =
        use_hook(|| std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));

    // Lazy-loaded view selections
    let mut selected_kit_id = use_signal(|| Option::<i64>::None);
    let mut selected_version_group = use_signal(|| Option::<i64>::None);

    let mut toast_msg = use_signal(|| Option::<String>::None);
    let mut toast_seq = use_signal(|| 0u64);
    let mut revision_tick = use_signal(|| service.revision());

    // Event-driven GTK clipboard listener + Notify-driven UI refresh (5s external fallback)
    let svc_poll = service.clone();
    use_effect(move || {
        crate::ui::configure_gtk_window_controls();
        attach_gtk_clipboard_listener(svc_poll.clone());
        sync_gtk_clipboard(svc_poll.clone());
        let svc = svc_poll.clone();
        let notify = svc.revision_notifier();
        spawn(async move {
            loop {
                let _ = tokio::time::timeout(Duration::from_secs(5), notify.notified()).await;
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
    let auto_update_checks_enabled = settings.automatic_update_checks_enabled;
    let update_banner = settings
        .update_latest_version
        .as_deref()
        .filter(|latest| {
            crate::system::update::is_newer_version(env!("CARGO_PKG_VERSION"), latest)
                .unwrap_or(false)
        })
        .filter(|latest| settings.update_dismissed_version.as_deref() != Some(*latest))
        .map(str::to_string);
    let svc_startup_update_check = service.clone();
    use_effect(move || {
        if auto_update_checks_enabled && !*startup_update_check_started.read() {
            startup_update_check_started.set(true);
            start_update_check(
                svc_startup_update_check.clone(),
                true,
                update_checking,
                update_check_error,
            );
        }
    });

    let gtk_theme = settings.theme;
    let gtk_revision_tick = revision_tick;
    use_effect(move || {
        let _ = *gtk_revision_tick.read();
        crate::ui::configure_gtk_theme(gtk_theme);
    });
    let active_ws_id = settings.active_workspace_id;
    let stats = service.get_stats();
    let all_workspaces = service.list_workspaces(true);
    let active_workspaces: Vec<_> = all_workspaces
        .iter()
        .filter(|w| !w.is_archived)
        .cloned()
        .collect();
    let archived_workspaces: Vec<_> = all_workspaces
        .into_iter()
        .filter(|w| w.is_archived)
        .collect();
    let active_workspace_name = active_workspaces
        .iter()
        .find(|w| w.id == active_ws_id)
        .map(|w| w.name.clone())
        .unwrap_or_else(|| "Default".to_string());

    let show_onboarding = !settings.onboarding_completed || *replay_onboarding.read();
    let exclusions = if current_section == NavSection::Settings || show_onboarding {
        service.list_exclusions()
    } else {
        Vec::new()
    };
    let folders = service.list_folders();
    let tags = service.list_tags();
    let snippets = if *palette_open.read() {
        service.list_snippets(*selected_folder.read(), None)
    } else {
        Vec::new()
    };
    let rules = if current_section == NavSection::Rules {
        service.list_rules()
    } else {
        Vec::new()
    };

    let paste_kits = if *palette_open.read() {
        service.list_paste_kits(Some(active_ws_id))
    } else {
        Vec::new()
    };

    let version_groups = if current_section == NavSection::Versions {
        service.list_version_group_summaries(Some(active_ws_id))
    } else {
        Vec::new()
    };
    let eff_group_id = selected_version_group
        .read()
        .filter(|id| version_groups.iter().any(|g| g.group.id == *id))
        .or_else(|| version_groups.first().map(|g| g.group.id));
    let version_revisions = if current_section == NavSection::Versions {
        if let Some(gid) = eff_group_id {
            service.query_entries(&SearchQuery {
                text: String::new(),
                content_type: None,
                date_filter: DateFilter::All,
                sort_order: SortOrder::Newest,
                workspace_id: None,
                folder_id: None,
                tag_id: None,
                version_group_id: Some(gid),
                only_pinned: false,
                only_favorites: false,
                limit: 50,
                offset: 0,
            })
        } else {
            Vec::new()
        }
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
        workspace_id: Some(active_ws_id),
        folder_id: *selected_folder.read(),
        tag_id: *selected_tag.read(),
        version_group_id: None,
        only_pinned: *active_section.read() == NavSection::Pinned,
        only_favorites: *active_section.read() == NavSection::Favorites,
        limit: limit + 1,
        offset: 0,
    };

    let mut smart_results_effect = smart_results;
    let mut smart_loading_effect = smart_loading;
    let mut smart_error_effect = smart_error;
    let smart_mode_effect = smart_search;
    let svc_smart = service.clone();
    let generation = smart_generation.clone();
    use_effect(move || {
        let enabled = *smart_mode_effect.read();
        let text = debounced_search.read().clone();
        let _ = *type_filter.read();
        let _ = *date_filter.read();
        let _ = *sort_order.read();
        let _ = *selected_folder.read();
        let _ = *selected_tag.read();
        let _ = *active_section.read();
        let limit_now = *page_limit.read();
        let _ = *revision_tick.read();
        let gen = generation.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1;
        if !enabled {
            smart_results_effect.set(None);
            smart_loading_effect.set(false);
            smart_error_effect.set(None);
            return;
        }
        if text.trim().is_empty() {
            smart_results_effect.set(None);
            smart_loading_effect.set(false);
            smart_error_effect.set(svc_smart.semantic_error());
            return;
        }
        smart_loading_effect.set(true);
        smart_error_effect.set(None);
        let filter = active_section
            .read()
            .content_filter()
            .or(*type_filter.read());
        let q = SearchQuery {
            text,
            content_type: filter,
            date_filter: *date_filter.read(),
            sort_order: *sort_order.read(),
            workspace_id: Some(active_ws_id),
            folder_id: *selected_folder.read(),
            tag_id: *selected_tag.read(),
            version_group_id: None,
            only_pinned: *active_section.read() == NavSection::Pinned,
            only_favorites: *active_section.read() == NavSection::Favorites,
            limit: limit_now + 1,
            offset: 0,
        };
        if semantic_job_busy
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::AcqRel,
                std::sync::atomic::Ordering::Acquire,
            )
            .is_err()
        {
            return;
        }
        let svc = svc_smart.clone();
        let mut results = smart_results_effect;
        let mut loading = smart_loading_effect;
        let mut error = smart_error_effect;
        let generation = generation.clone();
        let busy = semantic_job_busy.clone();
        let mut refresh = revision_tick;
        spawn(async move {
            if generation.load(std::sync::atomic::Ordering::Acquire) != gen {
                busy.store(false, std::sync::atomic::Ordering::Release);
                let next_revision = *refresh.read() + 1;
                refresh.set(next_revision);
                return;
            }
            let result = tokio::task::spawn_blocking(move || svc.query_hybrid(&q, limit_now + 1))
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r);
            busy.store(false, std::sync::atomic::Ordering::Release);
            if generation.load(std::sync::atomic::Ordering::Acquire) != gen {
                let next_revision = *refresh.read() + 1;
                refresh.set(next_revision);
                return;
            }
            if generation.load(std::sync::atomic::Ordering::Acquire) == gen {
                loading.set(false);
                match result {
                    Ok(entries) => {
                        results.set(Some(entries));
                        error.set(None);
                    }
                    Err(message) => {
                        results.set(None);
                        error.set(Some(message));
                    }
                }
            }
        });
    });

    let mut entries = if *smart_search.read() {
        smart_results
            .read()
            .clone()
            .unwrap_or_else(|| service.query_entries(&query))
    } else {
        service.query_entries(&query)
    };
    let has_more = entries.len() > limit;
    if has_more {
        entries.truncate(limit);
    }

    let theme_attr = crate::system::theme::resolve_theme_attr(settings.theme);
    let accent_attr = settings.accent_color.as_str();
    let density_attr = settings.layout_density.as_str();
    let card_size_attr = settings.card_size.as_str();

    let mut show_toast = move |msg: &str| {
        let next_seq = *toast_seq.read() + 1;
        toast_seq.set(next_seq);
        toast_msg.set(Some(msg.to_string()));
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(2200)).await;
            if *toast_seq.read() == next_seq {
                toast_msg.set(None);
            }
        });
    };

    let svc_ws_switch = service.clone();
    let svc_ws_create = service.clone();
    let svc_ws_rename = service.clone();
    let svc_ws_arch = service.clone();
    let svc_ws_del = service.clone();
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
    let svc_smart_toggle = service.clone();
    let svc_save = service.clone();
    let svc_menu_save = service.clone();
    let svc_add_ex = service.clone();
    let svc_rem_ex = service.clone();
    let svc_mk_folder = service.clone();
    let svc_rm_folder = service.clone();
    let svc_rm_tag = service.clone();
    let svc_ver_restore = service.clone();
    let svc_ver_copy = service.clone();
    let svc_ver_rename = service.clone();
    let svc_ver_dismiss = service.clone();
    let svc_ver_ungroup = service.clone();
    let svc_ver_del_rev = service.clone();
    let svc_ver_del_grp = service.clone();
    let svc_ver_created = service.clone();
    let svc_export = service.clone();
    let svc_import = service.clone();
    let svc_backup = service.clone();
    let svc_restore = service.clone();
    let svc_manual_update_check = service.clone();
    let svc_update_dismiss = service.clone();
    let svc_modal_copy = service.clone();
    let svc_modal_copy_txt = service.clone();
    let svc_modal_replace = service.clone();
    let svc_modal_save_new = service.clone();
    let svc_modal_pin = service.clone();
    let svc_modal_fav = service.clone();
    let svc_modal_folder = service.clone();
    let svc_modal_ws = service.clone();
    let svc_modal_exp = service.clone();
    let svc_modal_add_tag = service.clone();
    let svc_modal_rm_tag = service.clone();
    let svc_modal_redact = service.clone();
    let svc_modal_del = service.clone();
    let svc_pal_copy = service.clone();
    let svc_pal_txt = service.clone();
    let svc_pal_ws = service.clone();
    let svc_pal_priv = service.clone();
    let svc_pal_pause = service.clone();
    let svc_rule_mk = service.clone();
    let svc_rule_tog = service.clone();
    let svc_rule_del = service.clone();
    let svc_rule_rst = service.clone();
    let svc_guard_all = service.clone();
    let svc_guard_line = service.clone();
    let svc_tl_ws = service.clone();
    let svc_tl_copy = service.clone();
    let svc_tl_pin = service.clone();
    let paste_guard_on = settings.paste_guard_enabled;

    let nav_count = entries.len();
    let nav_entries = entries.clone();
    let palette_entries: Vec<_> = entries.iter().take(20).cloned().collect();
    let svc_kbd_copy = service.clone();

    let svc_focus_sync = service.clone();
    let svc_hover_sync = service.clone();
    let svc_ob_add_ex = service.clone();
    let svc_ob_rem_ex = service.clone();
    let svc_ob_done = service.clone();
    let svc_ob_skip = service.clone();

    if show_onboarding {
        return rsx! {
            style { "{crate::ui::compiled_stylesheet()}" }
            OnboardingFlow {
                initial_settings: settings.clone(),
                exclusions: exclusions,
                standalone: false,
                on_add_exclusion: move |app_name: String| {
                    if svc_ob_add_ex.add_exclusion(&app_name).is_ok() {
                        revision_tick.set(svc_ob_add_ex.revision());
                    }
                },
                on_remove_exclusion: move |id: i64| {
                    if svc_ob_rem_ex.remove_exclusion(id).is_ok() {
                        revision_tick.set(svc_ob_rem_ex.revision());
                    }
                },
                on_complete: move |final_settings: UserSettings| {
                    match svc_ob_done.save_settings(&final_settings) {
                        Ok(()) => {
                            if final_settings.automatic_update_checks_enabled {
                                startup_update_check_started.set(true);
                                start_update_check(
                                    svc_ob_done.clone(),
                                    true,
                                    update_checking,
                                    update_check_error,
                                );
                            }
                            replay_onboarding.set(false);
                            revision_tick.set(svc_ob_done.revision());
                        }
                        Err(error) => {
                            tracing::error!("Could not save onboarding settings: {error}");
                        }
                    }
                },
                on_skip: move |_| {
                    let mut next = svc_ob_skip.get_settings();
                    next.onboarding_completed = true;
                    let _ = svc_ob_skip.save_settings(&next);
                    replay_onboarding.set(false);
                    revision_tick.set(svc_ob_skip.revision());
                },
            }
        };
    }

    rsx! {
        style { "{crate::ui::compiled_stylesheet()}" }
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
                if ev.modifiers().ctrl()
                    && matches!(ev.key(), Key::Character(ref c) if c.eq_ignore_ascii_case("k"))
                {
                    let next = !*palette_open.read();
                    palette_open.set(next);
                    return;
                }
                if *palette_open.read() {
                    if ev.key() == Key::Escape {
                        palette_open.set(false);
                    }
                    return;
                }
                if current_section == NavSection::Settings {
                    return;
                }
                if preview_entry.read().is_some() {
                    if ev.key() == Key::Escape {
                        preview_entry.set(None);
                    }
                    return;
                }
                if guard_prompt.read().is_some() {
                    if ev.key() == Key::Escape {
                        guard_prompt.set(None);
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
                collapsed: *sidebar_collapsed.read(),
                stats: stats.clone(),
                settings: settings.clone(),
                workspaces: active_workspaces.clone(),
                archived_workspaces: archived_workspaces,
                folders: folders.clone(),
                tags: tags.clone(),
                selected_folder: *selected_folder.read(),
                selected_tag: *selected_tag.read(),
                backend_name: service.backend_name(),
                monitor_status: monitor_status,
                on_toggle_collapse: move |_| {
                    let cur = *sidebar_collapsed.read();
                    sidebar_collapsed.set(!cur);
                },
                on_select: move |sec| {
                    active_section.set(sec);
                    selected_card_idx.set(None);
                    if sec == NavSection::Snippets {
                        selected_kit_id.set(None);
                    }
                    if sec.content_filter().is_some() {
                        type_filter.set(None);
                    }
                },
                on_switch_workspace: move |wid| {
                    if svc_ws_switch.switch_workspace(wid).is_ok() {
                        selected_card_idx.set(None);
                        page_limit.set(25);
                        revision_tick.set(svc_ws_switch.revision());
                        show_toast("Switched workspace");
                    }
                },
                on_create_workspace: move |(name, temp, ret): (String, bool, Option<u32>)| {
                    match svc_ws_create.create_workspace(&name, "#A9C5FF", temp, ret) {
                        Ok(wid) => {
                            let _ = svc_ws_create.switch_workspace(wid);
                            revision_tick.set(svc_ws_create.revision());
                            show_toast("Workspace created");
                        }
                        Err(e) => show_toast(&e),
                    }
                },
                on_rename_workspace: move |(wid, new_name): (i64, String)| {
                    if svc_ws_rename.rename_workspace(wid, &new_name).is_ok() {
                        revision_tick.set(svc_ws_rename.revision());
                        show_toast("Workspace renamed");
                    }
                },
                on_archive_workspace: move |(wid, archived): (i64, bool)| {
                    if svc_ws_arch.archive_workspace(wid, archived).is_ok() {
                        if archived && wid == active_ws_id {
                            let _ = svc_ws_arch.switch_workspace(1);
                        }
                        revision_tick.set(svc_ws_arch.revision());
                        show_toast(if archived { "Workspace archived" } else { "Workspace restored" });
                    }
                },
                on_delete_workspace: move |(wid, action): (i64, WorkspaceDeleteAction)| {
                    match svc_ws_del.delete_workspace(wid, action) {
                        Ok(_) => {
                            revision_tick.set(svc_ws_del.revision());
                            show_toast("Workspace updated");
                        }
                        Err(e) => show_toast(&e),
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
                on_open_palette: move |_| palette_open.set(true),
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
                    next.theme = if crate::system::theme::is_effective_dark(next.theme) {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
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
                if let Some(version) = update_banner.clone() {
                    div {
                        class: "update-status",
                        style: "margin-bottom: 12px;",
                        div {
                            strong { "Update available: ClipCraft v{version}" }
                            p { class: "setting-desc",
                                "Installed v{env!(\"CARGO_PKG_VERSION\")}. Open Settings for release notes and safe update instructions."
                            }
                        }
                        div { style: "display: flex; flex-wrap: wrap; gap: 8px;",
                            button {
                                class: "btn",
                                onclick: move |_| active_section.set(NavSection::Settings),
                                "Update Instructions"
                            }
                            button {
                                class: "btn",
                                onclick: {
                                    let version = version.clone();
                                    move |_| {
                                        let _ = crate::system::update::open_official_release(&version);
                                    }
                                },
                                "Open Official Release"
                            }
                            button {
                                class: "btn",
                                onclick: {
                                    let version = version.clone();
                                    move |_| {
                                        let mut next = svc_update_dismiss.get_settings();
                                        next.update_dismissed_version = Some(version.clone());
                                        if svc_update_dismiss.save_settings(&next).is_ok() {
                                            revision_tick.set(svc_update_dismiss.revision());
                                        }
                                    }
                                },
                                "Dismiss"
                            }
                        }
                    }
                }
                if !matches!(
                    *active_section.read(),
                    NavSection::Settings
                        | NavSection::Snippets
                        | NavSection::Versions
                        | NavSection::Timeline
                        | NavSection::Rules
                        | NavSection::Statistics
                ) {
                    SearchBar {
                        search_text: search_draft.read().clone(),
                        type_filter: *type_filter.read(),
                        date_filter: *date_filter.read(),
                        sort_order: *sort_order.read(),
                        view_mode: settings.view_mode,
                        smart_search: *smart_search.read(),
                        smart_search_available: crate::semantic::available(),
                        smart_search_loading: *smart_loading.read(),
                        smart_search_error: smart_error.read().clone(),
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
                        on_smart_search: move |enabled| {
                            smart_search.set(enabled);
                            svc_smart_toggle.set_semantic_search_enabled(enabled);
                            smart_results.set(None);
                            smart_error.set(None);
                            if enabled && *smart_search.read() {
                                let next_revision = *revision_tick.read() + 1;
                                revision_tick.set(next_revision);
                            }
                        },
                    }

                    Dashboard {
                        section: *active_section.read(),
                        entries: entries,
                        smart_search: *smart_search.read(),
                        search_text: debounced_search.read().clone(),
                        selected_index: *selected_card_idx.read(),
                        has_more: has_more,
                        view_mode: settings.view_mode,
                        private_mode: settings.private_mode,
                        monitoring_paused: settings.monitoring_paused,
                        on_copy: move |id| {
                            if paste_guard_on {
                                if let Some(entry) = svc_copy.get_entry(id) {
                                    if entry.content_type == ContentType::Text {
                                        if let Some(txt) = entry.text_content {
                                            let assessment = assess_paste_risk(&txt);
                                            if assessment.is_risky {
                                                guard_prompt.set(Some((id, assessment, txt)));
                                                return;
                                            }
                                        }
                                    }
                                }
                            }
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
                        on_preview: move |entry| {
                            preview_entry.set(Some(entry));
                        },
                        on_find_versions: move |entry: ClipboardEntry| {
                            pending_version_entry_id.set(Some(entry.id));
                            active_section.set(NavSection::Versions);
                        },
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
                        revision: _rev,
                        active_workspace_id: active_ws_id,
                        selected_folder_id: *selected_folder.read(),
                        folders: folders.clone(),
                        opened_sequence_id: *selected_kit_id.read(),
                        on_select_sequence: move |kid| {
                            selected_kit_id.set(kid);
                        },
                        on_changed: move |rev| {
                            revision_tick.set(rev);
                        },
                        on_toast: move |msg: String| {
                            show_toast(&msg);
                        },
                    }
                } else if *active_section.read() == NavSection::Versions {
                    VersionsView {
                        groups: version_groups,
                        selected_group_id: eff_group_id,
                        revisions: version_revisions,
                        active_workspace_id: active_ws_id,
                        how_it_works_dismissed: settings.version_how_it_works_dismissed,
                        pending_entry_scan: *pending_version_entry_id.read(),
                        on_clear_pending_entry_scan: move |_| pending_version_entry_id.set(None),
                        on_select_group: move |gid| selected_version_group.set(gid),
                        on_dismiss_how_it_works: move |_| {
                            let mut next = svc_ver_dismiss.get_settings();
                            next.version_how_it_works_dismissed = true;
                            if svc_ver_dismiss.save_settings(&next).is_ok() {
                                revision_tick.set(svc_ver_dismiss.revision());
                            }
                        },
                        on_restore_version: move |id| {
                            match svc_ver_restore.restore_version_entry(id) {
                                Ok(_) => {
                                    revision_tick.set(svc_ver_restore.revision());
                                    show_toast("Version restored to clipboard");
                                }
                                Err(err) => show_toast(&format!("Restore failed: {}", err)),
                            }
                        },
                        on_copy_version: move |id| {
                            match svc_ver_copy.restore_to_clipboard(id) {
                                Ok(_) => show_toast("Copied version to clipboard"),
                                Err(err) => show_toast(&format!("Copy failed: {}", err)),
                            }
                        },
                        on_rename_group: move |(gid, title): (i64, String)| {
                            match svc_ver_rename.rename_version_group(gid, &title) {
                                Ok(_) => {
                                    revision_tick.set(svc_ver_rename.revision());
                                    show_toast("Version group renamed");
                                }
                                Err(err) => show_toast(&err),
                            }
                        },
                        on_ungroup_revision: move |id| {
                            if svc_ver_ungroup.ungroup_entry(id).is_ok() {
                                revision_tick.set(svc_ver_ungroup.revision());
                                show_toast("Version removed from group");
                            }
                        },
                        on_delete_entries: move |ids: Vec<i64>| {
                            let mut deleted_any = false;
                            for id in ids {
                                if svc_ver_del_rev.delete_entry(id).is_ok() {
                                    deleted_any = true;
                                }
                            }
                            if deleted_any {
                                revision_tick.set(svc_ver_del_rev.revision());
                                show_toast("Clipboard entries permanently deleted");
                            }
                        },
                        on_delete_group: move |(gid, del_entries): (i64, bool)| {
                            if svc_ver_del_grp.delete_version_group(gid, del_entries).is_ok() {
                                if *selected_version_group.read() == Some(gid) {
                                    selected_version_group.set(None);
                                }
                                revision_tick.set(svc_ver_del_grp.revision());
                                show_toast("Versions ungrouped");
                            }
                        },
                        on_group_created: move |gid| {
                            selected_version_group.set(Some(gid));
                            revision_tick.set(svc_ver_created.revision());
                        },
                    }
                } else if *active_section.read() == NavSection::Timeline {
                    TimelineView {
                        entries: entries.clone(),
                        has_more: has_more,
                        workspaces: active_workspaces.clone(),
                        active_workspace_id: active_ws_id,
                        on_switch_workspace: move |wid| {
                            if svc_tl_ws.switch_workspace(wid).is_ok() {
                                page_limit.set(50);
                                revision_tick.set(svc_tl_ws.revision());
                            }
                        },
                        on_copy: move |id| {
                            if svc_tl_copy.restore_to_clipboard(id).is_ok() {
                                show_toast("Copied to clipboard");
                            }
                        },
                        on_pin: move |id| {
                            if svc_tl_pin.toggle_pin(id).is_ok() {
                                revision_tick.set(svc_tl_pin.revision());
                            }
                        },
                        on_preview: move |entry| {
                            preview_entry.set(Some(entry));
                        },
                        on_load_more: move |_| {
                            let cur = *page_limit.read();
                            page_limit.set(cur + 60);
                        },
                    }
                } else if *active_section.read() == NavSection::Rules {
                    RulesView {
                        rules: rules,
                        workspaces: active_workspaces.clone(),
                        active_workspace_id: active_ws_id,
                        last_rule_match: service.last_rule_match(),
                        on_create_rule: move |(name, prio, ws_id, ck, cv, ak, av): RuleCreatePayload| {
                            match svc_rule_mk.create_rule(&name, prio, ws_id, ck, &cv, ak, &av) {
                                Ok(_) => {
                                    revision_tick.set(svc_rule_mk.revision());
                                    show_toast("Automation rule created");
                                }
                                Err(error) => show_toast(&format!("Could not create rule: {error}")),
                            }
                        },
                        on_toggle_rule: move |(id, enabled): (i64, bool)| {
                            match svc_rule_tog.toggle_rule(id, enabled) {
                                Ok(()) => {
                                    revision_tick.set(svc_rule_tog.revision());
                                    show_toast("Rule updated");
                                }
                                Err(error) => show_toast(&format!("Could not update rule: {error}")),
                            }
                        },
                        on_delete_rule: move |id| {
                            match svc_rule_del.delete_rule(id) {
                                Ok(()) => {
                                    revision_tick.set(svc_rule_del.revision());
                                    show_toast("Rule deleted");
                                }
                                Err(error) => show_toast(&format!("Could not delete rule: {error}")),
                            }
                        },
                        on_reset_defaults: move |_| {
                            match svc_rule_rst.reset_default_rules() {
                                Ok(()) => {
                                    revision_tick.set(svc_rule_rst.revision());
                                    show_toast("Default rules restored");
                                }
                                Err(error) => show_toast(&format!("Could not reset rules: {error}")),
                            }
                        },
                    }
                } else if *active_section.read() == NavSection::Statistics {
                    StatsView {
                        revision: _rev,
                        stats: stats.clone(),
                        workspace_count: active_workspaces.len(),
                        backend_name: service.backend_name(),
                    }
                } else {
                    SettingsView {
                        settings: settings.clone(),
                        exclusions: exclusions,
                        stats: stats,
                        active_workspace_name: active_workspace_name,
                        on_save: move |next| {
                            match svc_save.save_settings(&next) {
                                Ok(()) => {
                                    if !auto_update_checks_enabled
                                        && next.automatic_update_checks_enabled
                                    {
                                        startup_update_check_started.set(true);
                                        start_update_check(
                                            svc_save.clone(),
                                            true,
                                            update_checking,
                                            update_check_error,
                                        );
                                    }
                                    revision_tick.set(svc_save.revision());
                                    show_toast("Settings saved");
                                }
                                Err(error) => {
                                    show_toast(&format!("Could not save settings: {error}"));
                                }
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
                        on_export: move |(path, inc_imgs, ws_opt): (String, bool, Option<i64>)| {
                            match svc_export.export_bundle(Path::new(&path), inc_imgs, ws_opt) {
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
                        on_replay_onboarding: move |_| {
                            replay_onboarding.set(true);
                        },
                        on_check_updates: move |_| {
                            start_update_check(
                                svc_manual_update_check.clone(),
                                false,
                                update_checking,
                                update_check_error,
                            );
                        },
                        on_open_release: move |version: String| {
                            if let Err(error) = crate::system::update::open_official_release(&version) {
                                show_toast(&error);
                            }
                        },
                        checking_updates: *update_checking.read(),
                        update_check_error: update_check_error.read().clone(),
                    }
                }
            }

            if let Some(entry) = preview_entry.read().clone() {
                PreviewModal {
                    entry: entry,
                    folders: folders,
                    all_tags: tags,
                    workspaces: active_workspaces.clone(),
                    on_close: move |_| {
                        preview_entry.set(None);
                    },
                    on_copy: move |id| {
                        if svc_modal_copy.restore_to_clipboard(id).is_ok() {
                            show_toast("Copied to clipboard");
                        }
                    },
                    on_copy_text: move |text: String| {
                        if svc_modal_copy_txt.copy_raw_text(&text).is_ok() {
                            show_toast("Copied text");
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
                    on_save_as_new: move |text: String| {
                        if svc_modal_save_new.save_transformed_as_new(&text, active_ws_id).is_ok() {
                            revision_tick.set(svc_modal_save_new.revision());
                            show_toast("Saved transformed copy as new entry");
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
                    on_assign_workspace: move |(id, wid): (i64, i64)| {
                        if svc_modal_ws.assign_entry_workspace(id, wid).is_ok() {
                            revision_tick.set(svc_modal_ws.revision());
                            if let Some(updated) = svc_modal_ws.get_entry(id) {
                                preview_entry.set(Some(updated));
                            }
                            show_toast("Moved entry to workspace");
                        }
                    },
                    on_set_expiry: move |(id, secs): (i64, Option<i64>)| {
                        if svc_modal_exp.set_entry_expiry(id, secs).is_ok() {
                            revision_tick.set(svc_modal_exp.revision());
                            if let Some(updated) = svc_modal_exp.get_entry(id) {
                                preview_entry.set(Some(updated));
                            }
                            show_toast(if secs.is_some() { "Expiration timer set" } else { "Expiration cleared" });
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
                    on_find_similar: move |id| {
                        preview_entry.set(None);
                        pending_version_entry_id.set(Some(id));
                        active_section.set(NavSection::Versions);
                    },
                    on_save_redacted_image: move |png_bytes: Vec<u8>| {
                        match svc_modal_redact.save_redacted_image(&png_bytes, active_ws_id) {
                            Ok(_) => {
                                revision_tick.set(svc_modal_redact.revision());
                                show_toast("Saved redacted image as new entry");
                            }
                            Err(e) => show_toast(&e),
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

            if *palette_open.read() {
                CommandPaletteModal {
                    entries: palette_entries,
                    workspaces: active_workspaces,
                    kits: paste_kits,
                    snippets: snippets,
                    private_mode: settings.private_mode,
                    monitoring_paused: settings.monitoring_paused,
                    on_close: move |_| palette_open.set(false),
                    on_copy_entry: move |id| {
                        if svc_pal_copy.restore_to_clipboard(id).is_ok() {
                            show_toast("Copied entry");
                        }
                    },
                    on_copy_text: move |text: String| {
                        if svc_pal_txt.copy_raw_text(&text).is_ok() {
                            show_toast("Snippet expanded to clipboard");
                        }
                    },
                    on_switch_workspace: move |wid| {
                        if svc_pal_ws.switch_workspace(wid).is_ok() {
                            revision_tick.set(svc_pal_ws.revision());
                            show_toast("Switched workspace");
                        }
                    },
                    on_open_kit: move |kid| {
                        selected_kit_id.set(Some(kid));
                        active_section.set(NavSection::Snippets);
                    },
                    on_command: move |cmd_id: &'static str| match cmd_id {
                        "private" => {
                            let mut next = svc_pal_priv.get_settings();
                            next.private_mode = !next.private_mode;
                            let _ = svc_pal_priv.save_settings(&next);
                            revision_tick.set(svc_pal_priv.revision());
                            show_toast(if next.private_mode { "Private mode enabled" } else { "Private mode disabled" });
                        }
                        "pause" => {
                            let mut next = svc_pal_pause.get_settings();
                            next.monitoring_paused = !next.monitoring_paused;
                            let _ = svc_pal_pause.save_settings(&next);
                            revision_tick.set(svc_pal_pause.revision());
                            show_toast(if next.monitoring_paused { "Monitoring paused" } else { "Monitoring resumed" });
                        }
                        "timeline" => active_section.set(NavSection::Timeline),
                        "snippets" | "kits" => {
                            selected_kit_id.set(None);
                            active_section.set(NavSection::Snippets);
                        }
                        "versions" => active_section.set(NavSection::Versions),
                        "rules" => active_section.set(NavSection::Rules),
                        "settings" => active_section.set(NavSection::Settings),
                        _ => {}
                    },
                }
            }

            if let Some((entry_id, assessment, full_text)) = guard_prompt.read().clone() {
                PasteGuardModal {
                    assessment: assessment,
                    full_text: full_text,
                    on_copy_first_line: move |line: String| {
                        if svc_guard_line.copy_raw_text(&line).is_ok() {
                            show_toast("Copied first line safely");
                        }
                        guard_prompt.set(None);
                    },
                    on_copy_all: move |_| {
                        if svc_guard_all.restore_to_clipboard(entry_id).is_ok() {
                            show_toast("Copied command sequence");
                        }
                        guard_prompt.set(None);
                    },
                    on_cancel: move |_| guard_prompt.set(None),
                }
            }

            if let Some(msg) = toast_msg.read().clone() {
                div {
                    class: "toast",
                    role: "status",
                    "aria-live": "polite",
                    "{msg}"
                }
            }
        }
    }
}
