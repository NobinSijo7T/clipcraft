use crate::app::diff::text_similarity_score;
use crate::app::privacy::{
    detect_active_app, evaluate_text_sensitivity, is_app_excluded, SensitiveAction,
};
use crate::app::rules::{default_automation_rules, evaluate_rules};
use crate::clipboard::detector::detect_text_type;
use crate::clipboard::{create_adapter, ClipboardAdapter, ClipboardPayload};
use crate::models::{
    AppExclusion, AutomationRule, ClipboardEntry, ContentType, Folder, HistoryStats, PasteKit,
    PasteKitItem, RuleActionKind, RuleConditionKind, SearchQuery, Snippet, Tag, UserSettings,
    VersionGroup, Workspace, WorkspaceDeleteAction,
};
use crate::storage::export::{export_to_file, import_from_file, ExportSummary, ImportSummary};
use crate::storage::{Database, ImageStore};
use crate::system::{autostart, notifications, shortcuts, update};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::{SecondsFormat, Utc};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tracing::{info, warn};

const MAX_THUMB_CACHE_ENTRIES: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorStatus {
    Active,
    Paused,
    PrivateMode,
    Error(String),
}

#[derive(Clone)]
pub struct AppService {
    db: Database,
    adapter: Arc<Box<dyn ClipboardAdapter>>,
    last_hash: Arc<Mutex<Option<String>>>,
    last_gtk_pixel_hash: Arc<Mutex<Option<String>>>,
    suppress_next_hash: Arc<Mutex<Option<String>>>,
    thumb_cache: Arc<Mutex<HashMap<String, String>>>,
    monitor_status: Arc<Mutex<MonitorStatus>>,
    last_rule_match: Arc<Mutex<Option<String>>>,
    revision: Arc<AtomicU64>,
    update_check_generation: Arc<AtomicU64>,
    update_check_in_progress: Arc<AtomicBool>,
    update_state_lock: Arc<Mutex<()>>,
    running: Arc<AtomicBool>,
    data_dir: PathBuf,
}

impl AppService {
    pub fn initialize() -> Result<Self, Box<dyn std::error::Error>> {
        let proj_dirs = directories::ProjectDirs::from("org", "clipcraft", "ClipCraft")
            .ok_or("Unable to determine XDG data directory")?;
        let data_dir = proj_dirs.data_dir().to_path_buf();
        std::fs::create_dir_all(&data_dir)?;

        let image_store = ImageStore::new(&data_dir)?;
        let db = Database::open(&data_dir.join("clipcraft.db"), image_store)?;
        let adapter = create_adapter();
        info!(
            "Initialized ClipCraft with clipboard backend: {}",
            adapter.backend_name()
        );

        let service = Self {
            db,
            adapter: Arc::new(adapter),
            last_hash: Arc::new(Mutex::new(None)),
            last_gtk_pixel_hash: Arc::new(Mutex::new(None)),
            suppress_next_hash: Arc::new(Mutex::new(None)),
            thumb_cache: Arc::new(Mutex::new(HashMap::with_capacity(MAX_THUMB_CACHE_ENTRIES))),
            monitor_status: Arc::new(Mutex::new(MonitorStatus::Active)),
            last_rule_match: Arc::new(Mutex::new(None)),
            revision: Arc::new(AtomicU64::new(1)),
            update_check_generation: Arc::new(AtomicU64::new(0)),
            update_check_in_progress: Arc::new(AtomicBool::new(false)),
            update_state_lock: Arc::new(Mutex::new(())),
            running: Arc::new(AtomicBool::new(true)),
            data_dir,
        };

        if let Ok(settings) = service.db.get_settings() {
            let _ = service.db.cleanup_retention(
                settings.retention_days,
                settings.max_history_items,
                settings.max_image_storage_mb,
            );
            let _ = shortcuts::register_all_gnome_shortcuts(&settings);
        }

        Ok(service)
    }

    pub fn backend_name(&self) -> &'static str {
        self.adapter.backend_name()
    }

    /// Probes the active clipboard backend without modifying history, for onboarding diagnostics.
    pub fn test_clipboard_access(&self) -> Result<String, String> {
        match self.adapter.read() {
            Ok(Some(ClipboardPayload::Text { text, .. })) => {
                let chars = text.chars().count();
                Ok(format!(
                    "Clipboard read ready ({} characters readable)",
                    chars
                ))
            }
            Ok(Some(ClipboardPayload::Image { bytes, .. })) => Ok(format!(
                "Clipboard image read ready ({} bytes readable)",
                bytes.len()
            )),
            Ok(Some(ClipboardPayload::Files { .. })) => {
                Ok("Clipboard file URI read ready".to_string())
            }
            Ok(None) => {
                Ok("Clipboard backend reachable (clipboard is currently empty)".to_string())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    pub fn monitor_status(&self) -> MonitorStatus {
        self.monitor_status.lock().unwrap().clone()
    }

    pub fn last_rule_match(&self) -> Option<String> {
        self.last_rule_match.lock().unwrap().clone()
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    fn bump_revision(&self) {
        self.revision.fetch_add(1, Ordering::Relaxed);
    }

    /// Bounded in-memory thumbnail cache to avoid repeated disk reads & base64 encoding.
    pub fn get_cached_thumbnail_uri(&self, path: &str) -> Option<String> {
        {
            let cache = self.thumb_cache.lock().unwrap();
            if let Some(uri) = cache.get(path) {
                return Some(uri.clone());
            }
        }
        let bytes = std::fs::read(path).ok()?;
        let uri = format!("data:image/png;base64,{}", STANDARD.encode(bytes));
        let mut cache = self.thumb_cache.lock().unwrap();
        if cache.len() >= MAX_THUMB_CACHE_ENTRIES {
            cache.clear();
        }
        cache.insert(path.to_string(), uri.clone());
        Some(uri)
    }

    pub fn start_monitoring(&self) {
        let svc = self.clone();
        thread::spawn(move || {
            let mut cleanup_counter: u64 = 0;
            let mut idle_streak: u32 = 0;

            while svc.running.load(Ordering::Relaxed) {
                let settings = svc.db.get_settings().unwrap_or_default();
                let base_poll = settings.poll_interval_ms.clamp(300, 5000);

                if settings.private_mode {
                    *svc.monitor_status.lock().unwrap() = MonitorStatus::PrivateMode;
                    thread::sleep(Duration::from_millis(1200));
                    continue;
                }
                if settings.monitoring_paused {
                    *svc.monitor_status.lock().unwrap() = MonitorStatus::Paused;
                    thread::sleep(Duration::from_millis(1200));
                    continue;
                }

                let changed = svc.poll_once(&settings);
                if changed {
                    idle_streak = 0;
                } else {
                    idle_streak = idle_streak.saturating_add(1);
                }

                // Adaptive backoff: stay responsive when active, save CPU when idle
                let delay = if idle_streak > 10 {
                    (base_poll * 3).min(2000)
                } else if idle_streak > 4 {
                    (base_poll * 2).min(1500)
                } else {
                    base_poll
                };

                cleanup_counter += 1;
                if cleanup_counter.is_multiple_of(30)
                    && svc.db.purge_expired_entries().unwrap_or(0) > 0
                {
                    svc.bump_revision();
                }
                if cleanup_counter.is_multiple_of(120)
                    && svc
                        .db
                        .cleanup_retention(
                            settings.retention_days,
                            settings.max_history_items,
                            settings.max_image_storage_mb,
                        )
                        .unwrap_or(0)
                        > 0
                {
                    svc.bump_revision();
                }

                thread::sleep(Duration::from_millis(delay));
            }
        });
    }

    pub fn poll_now(&self) {
        let svc = self.clone();
        thread::spawn(move || {
            let settings = svc.db.get_settings().unwrap_or_default();
            if !settings.private_mode && !settings.monitoring_paused {
                svc.poll_once(&settings);
            }
        });
    }

    pub fn should_encode_gtk_pixels(&self, pixel_bytes: &[u8]) -> bool {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(pixel_bytes);
        let digest = hex::encode(hasher.finalize());
        let mut guard = self.last_gtk_pixel_hash.lock().unwrap();
        if guard.as_deref() == Some(&digest) {
            return false;
        }
        *guard = Some(digest);
        true
    }

    pub fn ingest_gtk_image(&self, png_bytes: Vec<u8>) {
        if png_bytes.is_empty() {
            return;
        }
        let settings = self.db.get_settings().unwrap_or_default();
        if settings.private_mode || settings.monitoring_paused {
            return;
        }
        let payload = ClipboardPayload::Image {
            bytes: png_bytes,
            mime: "image/png".to_string(),
        };
        let hash = payload.content_hash();
        {
            let last = self.last_hash.lock().unwrap();
            if last.as_deref() == Some(&hash) {
                return;
            }
        }
        {
            let mut suppress = self.suppress_next_hash.lock().unwrap();
            if suppress.as_deref() == Some(&hash) {
                *suppress = None;
                *self.last_hash.lock().unwrap() = Some(hash);
                return;
            }
        }
        if let ClipboardPayload::Image { bytes, mime } = payload {
            if self
                .db
                .insert_image_entry(
                    &bytes,
                    &mime,
                    Some("Wayland/GTK"),
                    settings.active_workspace_id,
                )
                .is_ok()
            {
                *self.last_hash.lock().unwrap() = Some(hash);
                self.bump_revision();
            }
        }
    }

    fn ingest_text_with_rules(
        &self,
        raw_text: &str,
        ct: ContentType,
        mime: &str,
        source_app: Option<&str>,
        settings: &UserSettings,
        raw_hash: &str,
    ) -> bool {
        let rules = self.db.list_automation_rules().unwrap_or_default();
        let outcome = evaluate_rules(&rules, raw_text, ct, settings.active_workspace_id);
        if outcome.should_ignore {
            *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
            if !outcome.matched_reasons.is_empty() {
                *self.last_rule_match.lock().unwrap() = Some(outcome.matched_reasons.join("; "));
            }
            return false;
        }

        let is_sensitive = outcome.mark_sensitive
            || match evaluate_text_sensitivity(&outcome.text, settings.sensitive_handling) {
                SensitiveAction::Skip => {
                    *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
                    return false;
                }
                SensitiveAction::StoreFlagged => true,
                SensitiveAction::StoreNormal => false,
            };

        let final_ct = if outcome.text == raw_text {
            ct
        } else {
            detect_text_type(&outcome.text, mime)
        };
        let target_ws = outcome
            .assign_workspace_id
            .unwrap_or(settings.active_workspace_id);

        if let Ok(Some(entry_id)) = self.db.insert_text_entry_with_options(
            final_ct,
            &outcome.text,
            mime,
            source_app,
            settings.duplicate_handling,
            is_sensitive,
            target_ws,
        ) {
            if outcome.mark_pinned {
                let _ = self.db.set_pinned(entry_id, true);
            }
            for tag_name in outcome.add_tags {
                if let Ok(tid) = self.db.create_tag(&tag_name, "#A6DDB5") {
                    let _ = self.db.add_tag_to_entry(entry_id, tid);
                }
            }
            if !outcome.matched_reasons.is_empty() {
                *self.last_rule_match.lock().unwrap() = Some(outcome.matched_reasons.join("; "));
            }
            *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
            true
        } else {
            false
        }
    }

    pub fn ingest_gtk_text(&self, text: String) {
        if text.trim().is_empty() {
            return;
        }
        let settings = self.db.get_settings().unwrap_or_default();
        if settings.private_mode || settings.monitoring_paused {
            return;
        }
        let payload = ClipboardPayload::Text {
            text: text.clone(),
            mime: "text/plain;charset=utf-8".to_string(),
        };
        let hash = payload.content_hash();
        {
            let last = self.last_hash.lock().unwrap();
            if last.as_deref() == Some(&hash) {
                return;
            }
        }
        {
            let mut suppress = self.suppress_next_hash.lock().unwrap();
            if suppress.as_deref() == Some(&hash) {
                *suppress = None;
                *self.last_hash.lock().unwrap() = Some(hash);
                return;
            }
        }
        let ct = payload.detected_type();
        if self.ingest_text_with_rules(
            &text,
            ct,
            "text/plain;charset=utf-8",
            Some("Wayland/GTK"),
            &settings,
            &hash,
        ) {
            self.bump_revision();
        }
    }

    fn poll_once(&self, settings: &UserSettings) -> bool {
        let payload = match self.adapter.read() {
            Ok(Some(p)) => {
                *self.monitor_status.lock().unwrap() = MonitorStatus::Active;
                p
            }
            Ok(None) => {
                *self.monitor_status.lock().unwrap() = MonitorStatus::Active;
                return false;
            }
            Err(e) => {
                *self.monitor_status.lock().unwrap() = MonitorStatus::Error(e.to_string());
                return false;
            }
        };

        let hash = payload.content_hash();

        {
            let last = self.last_hash.lock().unwrap();
            if last.as_deref() == Some(&hash) {
                return false;
            }
        }

        {
            let mut suppress = self.suppress_next_hash.lock().unwrap();
            if suppress.as_deref() == Some(&hash) {
                *suppress = None;
                *self.last_hash.lock().unwrap() = Some(hash);
                return false;
            }
        }

        let active_app = detect_active_app();
        if let Ok(exclusions) = self.db.list_exclusions() {
            if is_app_excluded(active_app.as_deref(), &exclusions) {
                *self.last_hash.lock().unwrap() = Some(hash);
                return false;
            }
        }

        let inserted = match &payload {
            ClipboardPayload::Text { text, mime } => {
                let ct = payload.detected_type();
                self.ingest_text_with_rules(text, ct, mime, active_app.as_deref(), settings, &hash)
            }
            ClipboardPayload::Files { uris, mime } => {
                if uris.trim().is_empty() {
                    return false;
                }
                matches!(
                    self.db.insert_text_entry_with_options(
                        ContentType::File,
                        uris,
                        mime,
                        active_app.as_deref(),
                        settings.duplicate_handling,
                        false,
                        settings.active_workspace_id,
                    ),
                    Ok(Some(_))
                )
            }
            ClipboardPayload::Image { bytes, mime } => {
                match self.db.insert_image_entry(
                    bytes,
                    mime,
                    active_app.as_deref(),
                    settings.active_workspace_id,
                ) {
                    Ok(_) => true,
                    Err(e) => {
                        warn!("Failed to store clipboard image: {}", e);
                        false
                    }
                }
            }
        };

        *self.last_hash.lock().unwrap() = Some(hash);
        if inserted {
            self.bump_revision();
        }
        inserted
    }

    pub fn query_entries(&self, query: &SearchQuery) -> Vec<ClipboardEntry> {
        self.db.query_entries(query).unwrap_or_default()
    }

    pub fn get_entry(&self, id: i64) -> Option<ClipboardEntry> {
        self.db.get_entry(id).ok().flatten()
    }

    pub fn restore_to_clipboard(&self, id: i64) -> Result<(), String> {
        let entry = self
            .db
            .get_entry(id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Entry not found".to_string())?;

        let payload = if let Some(img) = &entry.image {
            let bytes = self
                .db
                .image_store()
                .read_original(&img.original_path)
                .map_err(|e| e.to_string())?;
            ClipboardPayload::Image {
                bytes,
                mime: img.mime_type.clone(),
            }
        } else if entry.content_type == ContentType::File {
            ClipboardPayload::Files {
                uris: entry.text_content.clone().unwrap_or_default(),
                mime: entry.mime_type.clone(),
            }
        } else {
            ClipboardPayload::Text {
                text: entry.text_content.clone().unwrap_or_default(),
                mime: entry.mime_type.clone(),
            }
        };

        let hash = payload.content_hash();
        *self.last_hash.lock().unwrap() = Some(hash.clone());
        *self.suppress_next_hash.lock().unwrap() = Some(hash);

        if gtk::is_initialized() {
            Self::write_payload_gtk(payload);
        } else {
            self.adapter.write(&payload).map_err(|e| e.to_string())?;
        }
        let _ = self.db.increment_access_count(id);
        self.bump_revision();

        let settings = self.get_settings();
        if settings.show_notifications {
            notifications::send_notification("ClipCraft", "Copied entry to clipboard");
        }
        Ok(())
    }

    pub fn copy_raw_text(&self, text: &str) -> Result<(), String> {
        let payload = ClipboardPayload::Text {
            text: text.to_string(),
            mime: "text/plain;charset=utf-8".to_string(),
        };
        let hash = payload.content_hash();
        *self.last_hash.lock().unwrap() = Some(hash.clone());
        *self.suppress_next_hash.lock().unwrap() = Some(hash);

        if gtk::is_initialized() {
            Self::write_payload_gtk(payload);
            return Ok(());
        }
        self.adapter.write(&payload).map_err(|e| e.to_string())
    }

    fn write_payload_gtk(payload: ClipboardPayload) {
        gtk::glib::idle_add_once(move || {
            let cb = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
            match payload {
                ClipboardPayload::Text { text, .. } => {
                    cb.set_text(&text);
                    cb.store();
                }
                ClipboardPayload::Files { uris, .. } => {
                    let uris: Vec<String> = uris
                        .lines()
                        .map(str::trim)
                        .filter(|uri| !uri.is_empty() && !uri.starts_with('#'))
                        .map(str::to_string)
                        .collect();
                    let targets = [gtk::TargetEntry::new(
                        "text/uri-list",
                        gtk::TargetFlags::OTHER_APP,
                        0,
                    )];
                    if !cb.set_with_data(&targets, move |_, selection_data, _| {
                        let uris: Vec<&str> = uris.iter().map(String::as_str).collect();
                        selection_data.set_uris(&uris);
                    }) {
                        warn!("Failed to set file URIs on the GTK clipboard");
                        return;
                    }
                    cb.store();
                }
                ClipboardPayload::Image { bytes, .. } => {
                    if let Ok(pixbuf) =
                        gdk::gdk_pixbuf::Pixbuf::from_read(std::io::Cursor::new(bytes))
                    {
                        cb.set_image(&pixbuf);
                        cb.store();
                    }
                }
            }
        });
    }

    pub fn update_entry_text(&self, id: i64, new_text: &str) -> Result<(), String> {
        self.db
            .update_entry_text(id, new_text)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn toggle_pin(&self, id: i64) -> Result<bool, String> {
        let res = self.db.toggle_pin(id).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(res)
    }

    pub fn toggle_favorite(&self, id: i64) -> Result<bool, String> {
        let res = self.db.toggle_favorite(id).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(res)
    }

    pub fn delete_entry(&self, id: i64) -> Result<(), String> {
        self.db.delete_entry(id).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn clear_history(&self, keep_pinned: bool) -> Result<(), String> {
        self.db
            .clear_history(keep_pinned)
            .map_err(|e| e.to_string())?;
        self.thumb_cache.lock().unwrap().clear();
        self.bump_revision();
        Ok(())
    }

    pub fn clear_images(&self, keep_pinned: bool) -> Result<(), String> {
        self.db
            .clear_images(keep_pinned)
            .map_err(|e| e.to_string())?;
        self.thumb_cache.lock().unwrap().clear();
        self.bump_revision();
        Ok(())
    }

    // Folders & Tags
    pub fn list_folders(&self) -> Vec<Folder> {
        self.db.list_folders().unwrap_or_default()
    }

    pub fn create_folder(&self, name: &str, color: &str) -> Result<i64, String> {
        let id = self
            .db
            .create_folder(name, color)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    pub fn delete_folder(&self, id: i64) -> Result<(), String> {
        self.db.delete_folder(id).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn assign_entry_folder(&self, entry_id: i64, folder_id: Option<i64>) -> Result<(), String> {
        self.db
            .assign_entry_folder(entry_id, folder_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn list_tags(&self) -> Vec<Tag> {
        self.db.list_tags().unwrap_or_default()
    }

    pub fn create_tag(&self, name: &str, color: &str) -> Result<i64, String> {
        let id = self.db.create_tag(name, color).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    pub fn delete_tag(&self, id: i64) -> Result<(), String> {
        self.db.delete_tag(id).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn add_tag_to_entry(&self, entry_id: i64, tag_id: i64) -> Result<(), String> {
        self.db
            .add_tag_to_entry(entry_id, tag_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn remove_tag_from_entry(&self, entry_id: i64, tag_id: i64) -> Result<(), String> {
        self.db
            .remove_tag_from_entry(entry_id, tag_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    // Snippets
    pub fn list_snippets(&self, folder_id: Option<i64>, workspace_id: Option<i64>) -> Vec<Snippet> {
        self.db
            .list_snippets(folder_id, workspace_id)
            .unwrap_or_default()
    }

    pub fn create_snippet(
        &self,
        name: &str,
        content: &str,
        folder_id: Option<i64>,
        tags: &[String],
        workspace_id: i64,
        abbreviation: &str,
    ) -> Result<i64, String> {
        let id = self
            .db
            .create_snippet(name, content, folder_id, tags, workspace_id, abbreviation)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_snippet(
        &self,
        id: i64,
        name: &str,
        content: &str,
        folder_id: Option<i64>,
        tags: &[String],
        workspace_id: i64,
        abbreviation: &str,
    ) -> Result<(), String> {
        self.db
            .update_snippet(
                id,
                name,
                content,
                folder_id,
                tags,
                workspace_id,
                abbreviation,
            )
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    // Automation Rules
    pub fn list_rules(&self) -> Vec<AutomationRule> {
        self.db.list_automation_rules().unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_rule(
        &self,
        name: &str,
        priority: i32,
        workspace_id: Option<i64>,
        condition_kind: RuleConditionKind,
        condition_value: &str,
        action_kind: RuleActionKind,
        action_value: &str,
    ) -> Result<i64, String> {
        let id = self
            .db
            .create_automation_rule(
                name,
                priority,
                workspace_id,
                condition_kind,
                condition_value,
                action_kind,
                action_value,
            )
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    pub fn toggle_rule(&self, id: i64, enabled: bool) -> Result<(), String> {
        self.db
            .toggle_automation_rule(id, enabled)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn delete_rule(&self, id: i64) -> Result<(), String> {
        self.db
            .delete_automation_rule(id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn reset_default_rules(&self) -> Result<(), String> {
        let defaults = default_automation_rules();
        self.db
            .reset_default_automation_rules(&defaults)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn delete_snippet(&self, id: i64) -> Result<(), String> {
        self.db.delete_snippet(id).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    // Export / Import / Backup / Restore
    pub fn export_bundle(
        &self,
        dest: &Path,
        include_images: bool,
        workspace_id: Option<i64>,
    ) -> Result<ExportSummary, String> {
        export_to_file(&self.db, dest, include_images, false, workspace_id)
    }

    pub fn save_transformed_as_new(&self, text: &str, workspace_id: i64) -> Result<i64, String> {
        let ct = crate::clipboard::detector::detect_text_type(text, "text/plain;charset=utf-8");
        let id = self
            .db
            .insert_text_entry_with_options(
                ct,
                text,
                "text/plain;charset=utf-8",
                Some("Inspector"),
                crate::models::DuplicateHandling::KeepBoth,
                false,
                workspace_id,
            )
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Failed to save transformed entry".to_string())?;
        self.bump_revision();
        Ok(id)
    }

    // Workspaces
    pub fn list_workspaces(&self, include_archived: bool) -> Vec<Workspace> {
        self.db
            .list_workspaces(include_archived)
            .unwrap_or_default()
    }

    pub fn create_workspace(
        &self,
        name: &str,
        color: &str,
        is_temporary: bool,
        retention_days: Option<u32>,
    ) -> Result<i64, String> {
        let id = self
            .db
            .create_workspace(name, color, is_temporary, retention_days)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    pub fn rename_workspace(&self, id: i64, new_name: &str) -> Result<(), String> {
        self.db
            .rename_workspace(id, new_name)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn archive_workspace(&self, id: i64, archived: bool) -> Result<(), String> {
        self.db
            .archive_workspace(id, archived)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn delete_workspace(&self, id: i64, action: WorkspaceDeleteAction) -> Result<(), String> {
        self.db
            .delete_workspace(id, action)
            .map_err(|e| e.to_string())?;
        let mut s = self.get_settings();
        if s.active_workspace_id == id {
            s.active_workspace_id = 1;
            let _ = self.db.save_settings(&s);
        }
        self.bump_revision();
        Ok(())
    }

    pub fn switch_workspace(&self, workspace_id: i64) -> Result<(), String> {
        let mut s = self.get_settings();
        s.active_workspace_id = workspace_id;
        self.db.save_settings(&s).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn assign_entry_workspace(&self, entry_id: i64, workspace_id: i64) -> Result<(), String> {
        self.db
            .assign_entry_workspace(entry_id, workspace_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn set_entry_expiry(&self, entry_id: i64, seconds: Option<i64>) -> Result<(), String> {
        let dt = seconds.map(|s| chrono::Utc::now() + chrono::Duration::seconds(s));
        self.db
            .set_entry_expiry(entry_id, dt)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn get_daily_activity(&self, days: usize) -> Vec<(String, usize)> {
        self.db.get_daily_activity(days).unwrap_or_default()
    }

    pub fn save_redacted_image(&self, png_bytes: &[u8], workspace_id: i64) -> Result<i64, String> {
        let id = self
            .db
            .insert_image_entry(png_bytes, "image/png", Some("Redactor"), workspace_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    // Paste Kits
    pub fn list_paste_kits(&self, workspace_id: Option<i64>) -> Vec<PasteKit> {
        self.db.list_paste_kits(workspace_id).unwrap_or_default()
    }

    pub fn get_paste_kit_items(&self, kit_id: i64) -> Vec<PasteKitItem> {
        self.db.get_paste_kit_items(kit_id).unwrap_or_default()
    }

    pub fn create_paste_kit(
        &self,
        name: &str,
        description: &str,
        workspace_id: i64,
        tags: &[String],
    ) -> Result<i64, String> {
        let id = self
            .db
            .create_paste_kit(name, description, workspace_id, tags)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    pub fn duplicate_paste_kit(&self, kit_id: i64) -> Result<i64, String> {
        let id = self
            .db
            .duplicate_paste_kit(kit_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    pub fn delete_paste_kit(&self, kit_id: i64) -> Result<(), String> {
        self.db
            .delete_paste_kit(kit_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn add_paste_kit_item(
        &self,
        kit_id: i64,
        title: &str,
        content: &str,
        source_entry_id: Option<i64>,
    ) -> Result<i64, String> {
        let id = self
            .db
            .add_paste_kit_item(kit_id, title, content, source_entry_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    pub fn update_paste_kit_item(
        &self,
        item_id: i64,
        title: &str,
        content: &str,
    ) -> Result<(), String> {
        self.db
            .update_paste_kit_item(item_id, title, content)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn move_paste_kit_item(
        &self,
        kit_id: i64,
        item_id: i64,
        move_up: bool,
    ) -> Result<(), String> {
        self.db
            .move_paste_kit_item(kit_id, item_id, move_up)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn delete_paste_kit_item(&self, item_id: i64) -> Result<(), String> {
        self.db
            .delete_paste_kit_item(item_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    // Version History & Diff
    pub fn list_version_groups(&self, workspace_id: Option<i64>) -> Vec<VersionGroup> {
        self.db
            .list_version_groups(workspace_id)
            .unwrap_or_default()
    }

    pub fn group_entries_into_version(
        &self,
        entry_ids: &[i64],
        title: &str,
        workspace_id: i64,
    ) -> Result<i64, String> {
        let id = self
            .db
            .group_entries_into_version(entry_ids, title, workspace_id)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    pub fn ungroup_entry(&self, entry_id: i64) -> Result<(), String> {
        self.db.ungroup_entry(entry_id).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn delete_version_group(&self, group_id: i64, delete_entries: bool) -> Result<(), String> {
        self.db
            .delete_version_group(group_id, delete_entries)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn find_similar_entries(&self, entry_id: i64) -> Vec<(ClipboardEntry, f32)> {
        let Some(target) = self.get_entry(entry_id) else {
            return Vec::new();
        };
        let Some(target_text) = target.text_content.as_deref() else {
            return Vec::new();
        };
        let candidates = self
            .db
            .find_recent_text_candidates(entry_id, target.workspace_id, 30)
            .unwrap_or_default();
        let mut matched: Vec<(ClipboardEntry, f32)> = candidates
            .into_iter()
            .filter_map(|c| {
                let txt = c.text_content.as_deref()?;
                let score = text_similarity_score(target_text, txt);
                if score >= 0.40 {
                    Some((c, score))
                } else {
                    None
                }
            })
            .collect();
        matched.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        matched
    }

    pub fn import_bundle(&self, src: &Path) -> Result<ImportSummary, String> {
        let res = import_from_file(&self.db, src)?;
        self.bump_revision();
        Ok(res)
    }

    pub fn backup_database(&self, dest: &Path) -> Result<(), String> {
        self.db.backup_database(dest).map_err(|e| e.to_string())
    }

    pub fn restore_database(&self, src: &Path) -> Result<(), String> {
        self.db.restore_database(src).map_err(|e| e.to_string())?;
        self.thumb_cache.lock().unwrap().clear();
        self.bump_revision();
        Ok(())
    }

    pub fn get_settings(&self) -> UserSettings {
        self.db.get_settings().unwrap_or_default()
    }

    pub fn check_for_updates_automatically(&self) -> Result<(), String> {
        let settings = self.db.get_settings().map_err(|e| e.to_string())?;
        if !update::automatic_check_is_due(
            settings.automatic_update_checks_enabled,
            settings.update_last_checked_at.as_deref(),
            Utc::now(),
        ) {
            return Ok(());
        }

        let generation = self.update_check_generation.load(Ordering::Acquire);
        self.perform_update_check(true, Some(generation))
    }

    pub fn check_for_updates_manually(&self) -> Result<(), String> {
        self.perform_update_check(false, None)
    }

    fn perform_update_check(&self, automatic: bool, generation: Option<u64>) -> Result<(), String> {
        if self
            .update_check_in_progress
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return if automatic {
                Ok(())
            } else {
                Err("An update check is already in progress".to_string())
            };
        }

        let result = self.perform_update_check_inner(automatic, generation);
        self.update_check_in_progress
            .store(false, Ordering::Release);
        result
    }

    fn perform_update_check_inner(
        &self,
        automatic: bool,
        generation: Option<u64>,
    ) -> Result<(), String> {
        {
            let _guard = self
                .update_state_lock
                .lock()
                .map_err(|_| "Update state lock is unavailable".to_string())?;
            if generation.is_some_and(|expected| {
                self.update_check_generation.load(Ordering::Acquire) != expected
            }) {
                return Ok(());
            }
            let settings = self.db.get_settings().map_err(|e| e.to_string())?;
            if automatic
                && !update::automatic_check_is_due(
                    settings.automatic_update_checks_enabled,
                    settings.update_last_checked_at.as_deref(),
                    Utc::now(),
                )
            {
                return Ok(());
            }
            if automatic && !settings.automatic_update_checks_enabled {
                return Ok(());
            }
        }
        self.bump_revision();

        let release = update::fetch_latest_release()?;
        let installed_version = env!("CARGO_PKG_VERSION");
        let newer = update::is_newer_version(installed_version, &release.version)?;
        let should_notify = {
            let _guard = self
                .update_state_lock
                .lock()
                .map_err(|_| "Update state lock is unavailable".to_string())?;
            if generation.is_some_and(|expected| {
                self.update_check_generation.load(Ordering::Acquire) != expected
            }) {
                return Ok(());
            }

            let settings = self.db.get_settings().map_err(|e| e.to_string())?;
            if automatic && !settings.automatic_update_checks_enabled {
                return Ok(());
            }
            let should_notify = automatic
                && newer
                && settings.show_notifications
                && settings.update_notified_version.as_deref() != Some(release.version.as_str());
            let notified_version = if should_notify {
                Some(release.version.as_str())
            } else {
                settings.update_notified_version.as_deref()
            };
            let checked_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
            self.db
                .save_update_cache(
                    &checked_at,
                    &release.version,
                    &release.title,
                    &release.notes,
                    &release.published_at,
                    notified_version,
                    release.rpm_asset.as_ref().map(|asset| asset.name.as_str()),
                    release.deb_asset.as_ref().map(|asset| asset.name.as_str()),
                    release
                        .checksums_asset
                        .as_ref()
                        .map(|asset| asset.name.as_str()),
                    release
                        .checksums_signature_asset
                        .as_ref()
                        .map(|asset| asset.name.as_str()),
                )
                .map_err(|e| e.to_string())?;
            should_notify
        };
        self.bump_revision();

        if should_notify {
            notifications::send_notification(
                &format!("ClipCraft v{} is available", release.version),
                &format!("Installed v{installed_version}. {}", release.title),
            );
        }
        Ok(())
    }

    pub fn save_settings(&self, settings: &UserSettings) -> Result<(), String> {
        {
            let _guard = self
                .update_state_lock
                .lock()
                .map_err(|_| "Update state lock is unavailable".to_string())?;
            let current = self.db.get_settings().map_err(|e| e.to_string())?;
            if current.automatic_update_checks_enabled != settings.automatic_update_checks_enabled {
                self.update_check_generation.fetch_add(1, Ordering::AcqRel);
            }
            self.db.save_settings(settings).map_err(|e| e.to_string())?;
        }
        let _ = autostart::set_autostart(settings.launch_on_startup, settings.start_minimized);
        let _ = shortcuts::register_all_gnome_shortcuts(settings);
        let _ = self.db.cleanup_retention(
            settings.retention_days,
            settings.max_history_items,
            settings.max_image_storage_mb,
        );
        self.bump_revision();
        Ok(())
    }

    pub fn list_exclusions(&self) -> Vec<AppExclusion> {
        self.db.list_exclusions().unwrap_or_default()
    }

    pub fn add_exclusion(&self, app_name: &str) -> Result<(), String> {
        self.db.add_exclusion(app_name).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn remove_exclusion(&self, id: i64) -> Result<(), String> {
        self.db.remove_exclusion(id).map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn get_stats(&self) -> HistoryStats {
        self.db.get_stats().unwrap_or(HistoryStats {
            total_entries: 0,
            text_count: 0,
            url_count: 0,
            file_count: 0,
            pinned_count: 0,
            favorite_count: 0,
            image_count: 0,
            image_storage_bytes: 0,
            recent_24h_count: 0,
        })
    }
}
