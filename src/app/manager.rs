use crate::app::privacy::{
    detect_active_app, evaluate_text_sensitivity, is_app_excluded, SensitiveAction,
};
use crate::clipboard::{create_adapter, ClipboardAdapter, ClipboardPayload};
use crate::models::{
    AppExclusion, ClipboardEntry, ContentType, Folder, HistoryStats, SearchQuery, Snippet, Tag,
    UserSettings,
};
use crate::storage::export::{export_to_file, import_from_file, ExportSummary, ImportSummary};
use crate::storage::{Database, ImageStore};
use crate::system::{autostart, notifications, shortcuts};
use base64::{engine::general_purpose::STANDARD, Engine as _};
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
    revision: Arc<AtomicU64>,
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
            revision: Arc::new(AtomicU64::new(1)),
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

    pub fn data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    pub fn monitor_status(&self) -> MonitorStatus {
        self.monitor_status.lock().unwrap().clone()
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
                if cleanup_counter % 120 == 0 {
                    let _ = svc.db.cleanup_retention(
                        settings.retention_days,
                        settings.max_history_items,
                        settings.max_image_storage_mb,
                    );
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
                .insert_image_entry(&bytes, &mime, Some("Wayland/GTK"))
                .is_ok()
            {
                *self.last_hash.lock().unwrap() = Some(hash);
                self.bump_revision();
            }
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
        let is_sensitive = match evaluate_text_sensitivity(&text, settings.sensitive_handling) {
            SensitiveAction::Skip => {
                *self.last_hash.lock().unwrap() = Some(hash);
                return;
            }
            SensitiveAction::StoreFlagged => true,
            SensitiveAction::StoreNormal => false,
        };
        let ct = payload.detected_type();
        if matches!(
            self.db.insert_text_entry_with_options(
                ct,
                &text,
                "text/plain;charset=utf-8",
                Some("Wayland/GTK"),
                settings.duplicate_handling,
                is_sensitive,
            ),
            Ok(Some(_))
        ) {
            *self.last_hash.lock().unwrap() = Some(hash);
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
                let is_sensitive =
                    match evaluate_text_sensitivity(text, settings.sensitive_handling) {
                        SensitiveAction::Skip => {
                            *self.last_hash.lock().unwrap() = Some(hash);
                            return false;
                        }
                        SensitiveAction::StoreFlagged => true,
                        SensitiveAction::StoreNormal => false,
                    };
                let ct = payload.detected_type();
                matches!(
                    self.db.insert_text_entry_with_options(
                        ct,
                        text,
                        mime,
                        active_app.as_deref(),
                        settings.duplicate_handling,
                        is_sensitive,
                    ),
                    Ok(Some(_))
                )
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
                    ),
                    Ok(Some(_))
                )
            }
            ClipboardPayload::Image { bytes, mime } => {
                match self
                    .db
                    .insert_image_entry(bytes, mime, active_app.as_deref())
                {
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
        *self.suppress_next_hash.lock().unwrap() = Some(hash);
        self.adapter.write(&payload).map_err(|e| e.to_string())?;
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
        *self.suppress_next_hash.lock().unwrap() = Some(hash);
        self.adapter.write(&payload).map_err(|e| e.to_string())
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

    pub fn rename_folder(&self, id: i64, new_name: &str) -> Result<(), String> {
        self.db
            .rename_folder(id, new_name)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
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
    pub fn list_snippets(&self, folder_id: Option<i64>) -> Vec<Snippet> {
        self.db.list_snippets(folder_id).unwrap_or_default()
    }

    pub fn create_snippet(
        &self,
        name: &str,
        content: &str,
        folder_id: Option<i64>,
        tags: &[String],
    ) -> Result<i64, String> {
        let id = self
            .db
            .create_snippet(name, content, folder_id, tags)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(id)
    }

    pub fn update_snippet(
        &self,
        id: i64,
        name: &str,
        content: &str,
        folder_id: Option<i64>,
        tags: &[String],
    ) -> Result<(), String> {
        self.db
            .update_snippet(id, name, content, folder_id, tags)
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
    ) -> Result<ExportSummary, String> {
        export_to_file(&self.db, dest, include_images, false)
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

    pub fn save_settings(&self, settings: &UserSettings) -> Result<(), String> {
        self.db.save_settings(settings).map_err(|e| e.to_string())?;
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
