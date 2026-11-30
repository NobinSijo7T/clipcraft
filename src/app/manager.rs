use crate::app::diff::{assess_version_similarity, discover_clusters_from_entries};
use crate::app::privacy::{
    detect_active_app, evaluate_text_sensitivity, is_app_excluded, SensitiveAction,
};
use crate::app::rules::{default_automation_rules, evaluate_rules, RuleMatchOutcome};
use crate::clipboard::detector::detect_text_type;
use crate::clipboard::{create_adapter, ClipboardAdapter, ClipboardPayload};
use crate::models::{
    AppExclusion, AutomationRule, ClipboardEntry, ContentType, DiscoveredVersionCluster,
    DuplicateHandling, Folder, HistoryStats, PasteKit, PasteKitItem, RuleActionKind,
    RuleConditionKind, SearchQuery, Snippet, StatisticsDashboardData, StatsRange, Tag,
    UserSettings, VersionCandidate, VersionGroupSummary, Workspace, WorkspaceDeleteAction,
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
use tokio::sync::Notify;
use tracing::{info, warn};

const MAX_THUMB_CACHE_ENTRIES: usize = 20;
// MiniLM cosine scores below this are too weak to present as a meaning match.
// Keyword matches are handled separately so exact lexical search still works.
const MIN_SMART_SEARCH_COSINE: f32 = 0.42;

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
    stats_cache: Arc<Mutex<Option<(u64, StatsRange, StatisticsDashboardData)>>>,
    monitor_status: Arc<Mutex<MonitorStatus>>,
    last_rule_match: Arc<Mutex<Option<String>>>,
    revision: Arc<AtomicU64>,
    revision_notify: Arc<Notify>,
    update_check_generation: Arc<AtomicU64>,
    update_check_in_progress: Arc<AtomicBool>,
    semantic_indexing: Arc<AtomicBool>,
    semantic_enabled: Arc<AtomicBool>,
    semantic_error: Arc<Mutex<Option<String>>>,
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
            stats_cache: Arc::new(Mutex::new(None)),
            monitor_status: Arc::new(Mutex::new(MonitorStatus::Active)),
            last_rule_match: Arc::new(Mutex::new(None)),
            revision: Arc::new(AtomicU64::new(1)),
            revision_notify: Arc::new(Notify::new()),
            update_check_generation: Arc::new(AtomicU64::new(0)),
            update_check_in_progress: Arc::new(AtomicBool::new(false)),
            semantic_indexing: Arc::new(AtomicBool::new(false)),
            semantic_enabled: Arc::new(AtomicBool::new(false)),
            semantic_error: Arc::new(Mutex::new(None)),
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

    #[cfg(test)]
    pub fn new_for_test(
        db: Database,
        data_dir: PathBuf,
        adapter: Box<dyn ClipboardAdapter>,
    ) -> Self {
        Self {
            db,
            adapter: Arc::new(adapter),
            last_hash: Arc::new(Mutex::new(None)),
            last_gtk_pixel_hash: Arc::new(Mutex::new(None)),
            suppress_next_hash: Arc::new(Mutex::new(None)),
            thumb_cache: Arc::new(Mutex::new(HashMap::with_capacity(MAX_THUMB_CACHE_ENTRIES))),
            stats_cache: Arc::new(Mutex::new(None)),
            monitor_status: Arc::new(Mutex::new(MonitorStatus::Active)),
            last_rule_match: Arc::new(Mutex::new(None)),
            revision: Arc::new(AtomicU64::new(1)),
            revision_notify: Arc::new(Notify::new()),
            update_check_generation: Arc::new(AtomicU64::new(0)),
            update_check_in_progress: Arc::new(AtomicBool::new(false)),
            semantic_indexing: Arc::new(AtomicBool::new(false)),
            semantic_enabled: Arc::new(AtomicBool::new(false)),
            semantic_error: Arc::new(Mutex::new(None)),
            update_state_lock: Arc::new(Mutex::new(())),
            running: Arc::new(AtomicBool::new(true)),
            data_dir,
        }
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

    pub fn revision_notifier(&self) -> Arc<Notify> {
        self.revision_notify.clone()
    }

    fn bump_revision(&self) {
        self.revision.fetch_add(1, Ordering::Relaxed);
        self.revision_notify.notify_waiters();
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

                // Adaptive backoff: responsive when active, deep idle sleep to cut subprocess/SQLite CPU when idle
                let max_idle_ms = if gtk::is_initialized() { 6000 } else { 5000 };
                let delay = if idle_streak > 20 {
                    max_idle_ms
                } else if idle_streak > 10 {
                    (base_poll * 5).min(3500)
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
            if self.ingest_image_with_rules(&bytes, &mime, Some("Wayland/GTK"), &settings, &hash) {
                self.bump_revision();
            }
        }
    }

    fn evaluate_automation_rules(
        &self,
        text: &str,
        content_type: ContentType,
        workspace_id: i64,
    ) -> Option<RuleMatchOutcome> {
        let rules = match self.db.list_automation_rules() {
            Ok(rules) => rules,
            Err(error) => {
                warn!("Could not load clipboard automation rules: {error}");
                return None;
            }
        };
        Some(evaluate_rules(&rules, text, content_type, workspace_id))
    }

    fn record_rule_match(&self, outcome: &RuleMatchOutcome) {
        if !outcome.matched_reasons.is_empty() {
            *self.last_rule_match.lock().unwrap() = Some(outcome.matched_reasons.join("; "));
        }
    }

    fn apply_rule_actions(&self, entry_id: i64, outcome: &RuleMatchOutcome) {
        if outcome.mark_pinned {
            if let Err(error) = self.db.set_pinned(entry_id, true) {
                warn!("Could not pin clip from automation rule: {error}");
            }
        }
        if outcome.mark_sensitive {
            if let Err(error) = self.db.set_sensitive(entry_id, true) {
                warn!("Could not mark clip sensitive from automation rule: {error}");
            }
        }
        for tag_name in &outcome.add_tags {
            match self.db.create_tag(tag_name, "#A6DDB5") {
                Ok(tag_id) => {
                    if let Err(error) = self.db.add_tag_to_entry(entry_id, tag_id) {
                        warn!("Could not tag clip from automation rule: {error}");
                    }
                }
                Err(error) => warn!("Could not create automation-rule tag: {error}"),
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
        let Some(outcome) =
            self.evaluate_automation_rules(raw_text, ct, settings.active_workspace_id)
        else {
            return false;
        };
        if outcome.should_ignore {
            *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
            self.record_rule_match(&outcome);
            self.bump_revision();
            return false;
        }

        let is_sensitive = outcome.mark_sensitive
            || match evaluate_text_sensitivity(&outcome.text, settings.sensitive_handling) {
                SensitiveAction::Skip => {
                    *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
                    self.record_rule_match(&outcome);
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
            self.apply_rule_actions(entry_id, &outcome);
            self.record_rule_match(&outcome);
            *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
            true
        } else {
            false
        }
    }

    fn ingest_files_with_rules(
        &self,
        raw_uris: &str,
        mime: &str,
        source_app: Option<&str>,
        settings: &UserSettings,
        raw_hash: &str,
    ) -> bool {
        let Some(outcome) = self.evaluate_automation_rules(
            raw_uris,
            ContentType::File,
            settings.active_workspace_id,
        ) else {
            return false;
        };
        if outcome.should_ignore {
            *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
            self.record_rule_match(&outcome);
            self.bump_revision();
            return false;
        }

        let is_sensitive = outcome.mark_sensitive
            || match evaluate_text_sensitivity(&outcome.text, settings.sensitive_handling) {
                SensitiveAction::Skip => {
                    *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
                    self.record_rule_match(&outcome);
                    return false;
                }
                SensitiveAction::StoreFlagged => true,
                SensitiveAction::StoreNormal => false,
            };
        let workspace_id = outcome
            .assign_workspace_id
            .unwrap_or(settings.active_workspace_id);
        match self.db.insert_text_entry_with_options(
            ContentType::File,
            &outcome.text,
            mime,
            source_app,
            settings.duplicate_handling,
            is_sensitive,
            workspace_id,
        ) {
            Ok(Some(entry_id)) => {
                self.apply_rule_actions(entry_id, &outcome);
                self.record_rule_match(&outcome);
                *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
                true
            }
            Ok(None) => false,
            Err(error) => {
                warn!("Could not store clipboard file list: {error}");
                false
            }
        }
    }

    fn ingest_image_with_rules(
        &self,
        bytes: &[u8],
        mime: &str,
        source_app: Option<&str>,
        settings: &UserSettings,
        raw_hash: &str,
    ) -> bool {
        let Some(outcome) =
            self.evaluate_automation_rules("", ContentType::Image, settings.active_workspace_id)
        else {
            return false;
        };
        if outcome.should_ignore {
            *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
            self.record_rule_match(&outcome);
            self.bump_revision();
            return false;
        }

        let workspace_id = outcome
            .assign_workspace_id
            .unwrap_or(settings.active_workspace_id);
        match self
            .db
            .insert_image_entry(bytes, mime, source_app, workspace_id)
        {
            Ok(entry_id) => {
                self.apply_rule_actions(entry_id, &outcome);
                self.record_rule_match(&outcome);
                *self.last_hash.lock().unwrap() = Some(raw_hash.to_string());
                true
            }
            Err(error) => {
                warn!("Failed to store clipboard image: {error}");
                false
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
                self.ingest_files_with_rules(uris, mime, active_app.as_deref(), settings, &hash)
            }
            ClipboardPayload::Image { bytes, mime } => {
                self.ingest_image_with_rules(bytes, mime, active_app.as_deref(), settings, &hash)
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

    fn start_semantic_indexing(&self) {
        if self
            .semantic_indexing
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let service = self.clone();
        let worker = thread::Builder::new()
            .name("clipcraft-semantic-indexer".into())
            .spawn(move || {
                let result = (|| -> Result<(), String> {
                    if !service.semantic_enabled.load(Ordering::Acquire)
                        || service.get_settings().private_mode
                    {
                        return Ok(());
                    }
                    let ids = service
                        .db
                        .pending_semantic_ids(
                            1,
                            crate::semantic::MODEL_ID,
                            crate::semantic::MODEL_VERSION,
                        )
                        .map_err(|e| e.to_string())?;
                    if ids.is_empty() {
                        return Ok(());
                    }
                    for id in ids {
                        if !service.semantic_enabled.load(Ordering::Acquire) {
                            break;
                        }
                        let Some((hash, text)) =
                            service.db.semantic_text(id).map_err(|e| e.to_string())?
                        else {
                            continue;
                        };
                        let vector = crate::semantic::embed(&text)?;
                        service
                            .db
                            .save_semantic_embedding(
                                id,
                                &hash,
                                crate::semantic::MODEL_ID,
                                crate::semantic::MODEL_VERSION,
                                &vector,
                            )
                            .map_err(|e| e.to_string())?;
                    }
                    // At most one clip is admitted by each explicit search.
                    Ok(())
                })();
                if let Err(error) = &result {
                    warn!("Semantic background indexing stopped: {error}");
                }
                *service.semantic_error.lock().unwrap() = result.err();
                service.semantic_indexing.store(false, Ordering::Release);
            });
        if let Err(error) = worker {
            self.semantic_indexing.store(false, Ordering::Release);
            *self.semantic_error.lock().unwrap() =
                Some(format!("Could not start semantic indexing: {error}"));
        }
    }

    /// Run local keyword + embedding retrieval. Call from a blocking worker, never from a render.
    pub fn query_hybrid(
        &self,
        query: &SearchQuery,
        limit: usize,
    ) -> Result<Vec<ClipboardEntry>, String> {
        if query.text.trim().is_empty() {
            return Ok(self.query_entries(query).into_iter().take(limit).collect());
        }
        let keyword = self.query_entries(query);
        let settings = self.get_settings();
        if settings.private_mode {
            return Ok(keyword.into_iter().take(limit).collect());
        }
        let exclusions = self.list_exclusions();
        let query_vector = crate::semantic::embed(&query.text)?;
        self.start_semantic_indexing();

        let mut pool_query = query.clone();
        pool_query.text.clear();
        pool_query.limit = 1000;
        pool_query.offset = 0;
        let eligible: Vec<ClipboardEntry> = self
            .query_entries(&pool_query)
            .into_iter()
            .filter(|e| {
                !e.is_sensitive && matches!(e.content_type, ContentType::Text | ContentType::Url)
            })
            .filter(|e| !is_app_excluded(e.source_app.as_deref(), &exclusions))
            .collect();
        let eligible_ids: std::collections::HashSet<i64> = eligible.iter().map(|e| e.id).collect();
        let candidate_ids: Vec<i64> = eligible.iter().map(|e| e.id).collect();

        let mut semantic_ranked: Vec<(i64, f32)> = self
            .db
            .semantic_vectors(
                &candidate_ids,
                crate::semantic::MODEL_ID,
                crate::semantic::MODEL_VERSION,
            )
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|(id, _)| eligible_ids.contains(id))
            .map(|(id, vector)| (id, crate::semantic::cosine(&query_vector, &vector)))
            .filter(|(_, score)| score.is_finite() && *score >= MIN_SMART_SEARCH_COSINE)
            .collect();
        semantic_ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let semantic_ids: Vec<i64> = semantic_ranked
            .into_iter()
            .take(200)
            .map(|(id, _)| id)
            .collect();
        let keyword_ids: Vec<i64> = keyword
            .iter()
            .filter(|e| eligible_ids.contains(&e.id))
            .map(|e| e.id)
            .collect();
        let ranked_ids = crate::semantic::rrf(&keyword_ids, &semantic_ids, limit);
        let mut by_id: HashMap<i64, ClipboardEntry> = eligible
            .into_iter()
            .map(|entry| (entry.id, entry))
            .collect();
        // Keyword results can include eligible entries outside the bounded candidate pool.
        for entry in keyword {
            by_id.entry(entry.id).or_insert(entry);
        }
        Ok(ranked_ids
            .into_iter()
            .filter_map(|id| by_id.remove(&id))
            .collect())
    }

    pub fn set_semantic_search_enabled(&self, enabled: bool) {
        self.semantic_enabled.store(enabled, Ordering::Release);
        if enabled {
            *self.semantic_error.lock().unwrap() = None;
        }
    }

    pub fn semantic_error(&self) -> Option<String> {
        self.semantic_error
            .lock()
            .ok()
            .and_then(|error| error.clone())
    }

    pub fn get_entry(&self, id: i64) -> Option<ClipboardEntry> {
        self.db.get_entry(id).ok().flatten()
    }

    pub fn restore_to_clipboard(&self, id: i64) -> Result<(), String> {
        let payload = self.clipboard_payload_for_entry(id)?;

        let hash = payload.content_hash();
        *self.last_hash.lock().unwrap() = Some(hash.clone());
        *self.suppress_next_hash.lock().unwrap() = Some(hash);

        if gtk::is_initialized() {
            Self::write_payload_gtk(payload);
        } else {
            self.adapter.write(&payload).map_err(|e| e.to_string())?;
        }
        self.record_clipboard_restore(id);

        Ok(())
    }

    pub fn restore_to_clipboard_with_callback(
        &self,
        id: i64,
        on_complete: impl FnOnce(Result<(), String>) + Send + 'static,
    ) {
        let payload = match self.clipboard_payload_for_entry(id) {
            Ok(payload) => payload,
            Err(error) => {
                on_complete(Err(error));
                return;
            }
        };

        let hash = payload.content_hash();
        *self.last_hash.lock().unwrap() = Some(hash.clone());
        *self.suppress_next_hash.lock().unwrap() = Some(hash);

        if gtk::is_initialized() {
            let service = self.clone();
            Self::write_payload_gtk_with_callback(payload, move |result| {
                if result.is_ok() {
                    service.record_clipboard_restore(id);
                }
                on_complete(result);
            });
        } else {
            let result = self.adapter.write(&payload).map_err(|e| e.to_string());
            if result.is_ok() {
                self.record_clipboard_restore(id);
            }
            on_complete(result);
        }
    }

    fn clipboard_payload_for_entry(&self, id: i64) -> Result<ClipboardPayload, String> {
        let entry = self
            .db
            .get_entry(id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Entry not found".to_string())?;

        if let Some(img) = &entry.image {
            let bytes = self
                .db
                .image_store()
                .read_original(&img.original_path)
                .map_err(|e| e.to_string())?;
            Ok(ClipboardPayload::Image {
                bytes,
                mime: img.mime_type.clone(),
            })
        } else if entry.content_type == ContentType::File {
            Ok(ClipboardPayload::Files {
                uris: entry.text_content.clone().unwrap_or_default(),
                mime: entry.mime_type.clone(),
            })
        } else {
            Ok(ClipboardPayload::Text {
                text: entry.text_content.clone().unwrap_or_default(),
                mime: entry.mime_type.clone(),
            })
        }
    }

    fn record_clipboard_restore(&self, id: i64) {
        let _ = self.db.increment_access_count(id);
        self.bump_revision();

        let settings = self.get_settings();
        if settings.show_notifications {
            notifications::send_notification("ClipCraft", "Copied entry to clipboard");
        }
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
        Self::write_payload_gtk_with_callback(payload, |result| {
            if let Err(error) = result {
                warn!("Failed to set clipboard payload: {error}");
            }
        });
    }

    fn write_payload_gtk_with_callback(
        payload: ClipboardPayload,
        on_complete: impl FnOnce(Result<(), String>) + Send + 'static,
    ) {
        gtk::glib::idle_add_once(move || {
            let result = Self::set_payload_gtk(payload);
            on_complete(result);
        });
    }

    fn set_payload_gtk(payload: ClipboardPayload) -> Result<(), String> {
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
                    return Err("Failed to set file URIs on the GTK clipboard".to_string());
                }
                cb.store();
            }
            ClipboardPayload::Image { bytes, .. } => {
                let pixbuf = gdk::gdk_pixbuf::Pixbuf::from_read(std::io::Cursor::new(bytes))
                    .map_err(|error| error.to_string())?;
                cb.set_image(&pixbuf);
                cb.store();
            }
        }
        Ok(())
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

    pub fn get_statistics_dashboard(
        &self,
        range: StatsRange,
    ) -> Result<StatisticsDashboardData, String> {
        let rev = self.revision();
        {
            let guard = self.stats_cache.lock().unwrap();
            if let Some((cached_rev, cached_range, ref data)) = *guard {
                if cached_rev == rev && cached_range == range {
                    return Ok(data.clone());
                }
            }
        }
        let data = self
            .db
            .get_statistics_dashboard(range)
            .map_err(|e| e.to_string())?;
        *self.stats_cache.lock().unwrap() = Some((rev, range, data.clone()));
        Ok(data)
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

    pub fn update_paste_kit(
        &self,
        kit_id: i64,
        name: &str,
        description: &str,
        tags: &[String],
    ) -> Result<(), String> {
        self.db
            .update_paste_kit(kit_id, name, description, tags)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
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

    // Version History
    pub fn list_version_group_summaries(
        &self,
        workspace_id: Option<i64>,
    ) -> Vec<VersionGroupSummary> {
        self.db
            .list_version_group_summaries(workspace_id)
            .unwrap_or_default()
    }

    pub fn rename_version_group(&self, group_id: i64, title: &str) -> Result<(), String> {
        self.db
            .rename_version_group(group_id, title)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
    }

    pub fn add_entries_to_version_group(
        &self,
        group_id: i64,
        entry_ids: &[i64],
    ) -> Result<(), String> {
        self.db
            .add_entries_to_version_group(group_id, entry_ids)
            .map_err(|e| e.to_string())?;
        self.bump_revision();
        Ok(())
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

    /// Finds candidate previous/related versions for a single text clipboard entry,
    /// respecting sensitive flags and excluded applications.
    pub fn find_previous_versions_for_entry(
        &self,
        entry_id: i64,
    ) -> Result<(ClipboardEntry, Vec<VersionCandidate>), String> {
        let target = self
            .get_entry(entry_id)
            .ok_or_else(|| "Selected clipboard item was not found".to_string())?;

        if target.content_type != ContentType::Text {
            return Err("Version History only supports text clipboard items".to_string());
        }
        if target.is_sensitive {
            return Err("Sensitive items cannot be scanned for Version History".to_string());
        }
        let target_text = target
            .text_content
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| "Selected clipboard item is empty".to_string())?;

        let exclusions = self.db.list_exclusions().unwrap_or_default();
        if is_app_excluded(target.source_app.as_deref(), &exclusions) {
            return Err(
                "Items from excluded applications are hidden from Version History".to_string(),
            );
        }

        let candidates = self
            .db
            .find_recent_text_candidates(entry_id, target.workspace_id, 100)
            .map_err(|e| e.to_string())?;

        let mut matched: Vec<VersionCandidate> = candidates
            .into_iter()
            .filter(|c| !c.is_sensitive)
            .filter(|c| !is_app_excluded(c.source_app.as_deref(), &exclusions))
            .filter(|c| match (target.version_group_id, c.version_group_id) {
                (Some(g1), Some(g2)) => g1 != g2,
                _ => true,
            })
            .filter_map(|c| {
                let txt = c.text_content.as_deref()?;
                let (score, reason) = assess_version_similarity(target_text, txt)?;
                Some(VersionCandidate {
                    entry: c,
                    similarity_score: score,
                    reason: reason.to_string(),
                })
            })
            .collect();

        matched.sort_by(|a, b| {
            b.similarity_score
                .partial_cmp(&a.similarity_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        matched.truncate(25);
        Ok((target, matched))
    }

    /// Scans recent eligible text entries in the given workspace to propose related version clusters.
    pub fn discover_version_clusters(
        &self,
        workspace_id: i64,
        cancel: &AtomicBool,
    ) -> Result<Vec<DiscoveredVersionCluster>, String> {
        let exclusions = self.db.list_exclusions().unwrap_or_default();
        let pool = self
            .db
            .find_version_discovery_pool(workspace_id, 120)
            .map_err(|e| e.to_string())?;

        let filtered: Vec<ClipboardEntry> = pool
            .into_iter()
            .filter(|e| !e.is_sensitive)
            .filter(|e| !is_app_excluded(e.source_app.as_deref(), &exclusions))
            .collect();

        Ok(discover_clusters_from_entries(filtered, cancel))
    }

    /// Safely restores a historical version to the system clipboard and records it as a new
    /// clipboard history event without modifying or deleting any existing versions.
    pub fn restore_version_entry(&self, id: i64) -> Result<i64, String> {
        let entry = self
            .db
            .get_entry(id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Selected version could not be found".to_string())?;

        let text = entry
            .text_content
            .as_deref()
            .filter(|t| !t.is_empty())
            .ok_or_else(|| "Selected version has no text content to restore".to_string())?;

        let payload = ClipboardPayload::Text {
            text: text.to_string(),
            mime: entry.mime_type.clone(),
        };

        let hash = payload.content_hash();
        *self.last_hash.lock().unwrap() = Some(hash.clone());
        *self.suppress_next_hash.lock().unwrap() = Some(hash);

        if gtk::is_initialized() {
            Self::write_payload_gtk(payload);
        } else {
            self.adapter.write(&payload).map_err(|e| e.to_string())?;
        }

        let new_id = self
            .db
            .insert_text_entry_with_options(
                entry.content_type,
                text,
                &entry.mime_type,
                Some("ClipCraft Restore"),
                DuplicateHandling::KeepBoth,
                entry.is_sensitive,
                entry.workspace_id,
            )
            .map_err(|e| e.to_string())?
            .unwrap_or(id);

        let _ = self.db.increment_access_count(id);
        self.bump_revision();

        let settings = self.get_settings();
        if settings.show_notifications {
            notifications::send_notification("ClipCraft", "Restored version to clipboard");
        }
        Ok(new_id)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::ClipboardError;
    use crate::models::DuplicateHandling;
    use crate::storage::ImageStore;
    use std::time::Instant;

    struct MockAdapter {
        written: Arc<Mutex<Vec<String>>>,
        fail_write: bool,
    }

    impl ClipboardAdapter for MockAdapter {
        fn backend_name(&self) -> &'static str {
            "Mock"
        }

        fn read(&self) -> Result<Option<ClipboardPayload>, ClipboardError> {
            Ok(None)
        }

        fn write(&self, payload: &ClipboardPayload) -> Result<(), ClipboardError> {
            if self.fail_write {
                return Err(ClipboardError::Unavailable("Mock failure".to_string()));
            }
            if let ClipboardPayload::Text { text, .. } = payload {
                self.written.lock().unwrap().push(text.clone());
            }
            Ok(())
        }
    }

    fn test_service(fail_write: bool) -> (AppService, Arc<Mutex<Vec<String>>>, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "clipcraft_mgr_test_{}_{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = ImageStore::new(&dir).unwrap();
        let db = Database::open(&dir.join("test.db"), store).unwrap();
        let written = Arc::new(Mutex::new(Vec::new()));
        let adapter = Box::new(MockAdapter {
            written: written.clone(),
            fail_write,
        });
        let svc = AppService::new_for_test(db, dir.clone(), adapter);
        (svc, written, dir)
    }

    #[test]
    fn restore_to_clipboard_with_callback_writes_requested_entry() {
        let (svc, written, dir) = test_service(false);
        svc.db
            .insert_text_entry_with_options(
                ContentType::Text,
                "first entry",
                "text/plain",
                None,
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap();
        let requested_id = svc
            .db
            .insert_text_entry_with_options(
                ContentType::Text,
                "selected entry",
                "text/plain",
                None,
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap()
            .unwrap();

        let (sender, receiver) = std::sync::mpsc::channel();
        svc.restore_to_clipboard_with_callback(requested_id, move |result| {
            sender.send(result).unwrap();
        });

        receiver.recv().unwrap().unwrap();
        assert_eq!(
            written.lock().unwrap().last().map(String::as_str),
            Some("selected entry")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn test_automation_rules_apply_to_file_and_image_payloads() {
        let (svc, _written, dir) = test_service(false);
        let settings = svc.get_settings();

        svc.create_rule(
            "Ignore file clips",
            1,
            None,
            RuleConditionKind::ContentType,
            "file",
            RuleActionKind::Ignore,
            "",
        )
        .unwrap();
        let uris = "file:///tmp/private-document.txt";
        let file_hash = ClipboardPayload::Files {
            uris: uris.to_string(),
            mime: "text/uri-list".to_string(),
        }
        .content_hash();
        assert!(!svc.ingest_files_with_rules(
            uris,
            "text/uri-list",
            Some("Editor"),
            &settings,
            &file_hash,
        ));
        assert!(svc
            .query_entries(&SearchQuery {
                content_type: Some(ContentType::File),
                ..Default::default()
            })
            .is_empty());

        svc.db
            .reset_default_automation_rules(&[
                AutomationRule {
                    id: 0,
                    name: "Pin images".to_string(),
                    enabled: true,
                    priority: 1,
                    workspace_id: None,
                    condition_kind: RuleConditionKind::ContentType,
                    condition_value: "image".to_string(),
                    action_kind: RuleActionKind::Pin,
                    action_value: String::new(),
                    created_at: Utc::now(),
                },
                AutomationRule {
                    id: 0,
                    name: "Mark images sensitive".to_string(),
                    enabled: true,
                    priority: 2,
                    workspace_id: None,
                    condition_kind: RuleConditionKind::ContentType,
                    condition_value: "image".to_string(),
                    action_kind: RuleActionKind::MarkSensitive,
                    action_value: String::new(),
                    created_at: Utc::now(),
                },
                AutomationRule {
                    id: 0,
                    name: "Tag images".to_string(),
                    enabled: true,
                    priority: 3,
                    workspace_id: None,
                    condition_kind: RuleConditionKind::ContentType,
                    condition_value: "image".to_string(),
                    action_kind: RuleActionKind::AddTag,
                    action_value: "image-rule".to_string(),
                    created_at: Utc::now(),
                },
            ])
            .unwrap();

        let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]));
        let mut encoded_image = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut encoded_image, image::ImageFormat::Png)
            .unwrap();
        let bytes = encoded_image.into_inner();
        let image_hash = ClipboardPayload::Image {
            bytes: bytes.clone(),
            mime: "image/png".to_string(),
        }
        .content_hash();

        assert!(svc.ingest_image_with_rules(
            &bytes,
            "image/png",
            Some("Screenshot"),
            &settings,
            &image_hash,
        ));
        let image_entry = svc
            .query_entries(&SearchQuery {
                content_type: Some(ContentType::Image),
                ..Default::default()
            })
            .into_iter()
            .next()
            .expect("rule-processed image should be stored");
        assert!(image_entry.is_pinned);
        assert!(image_entry.is_sensitive);
        assert!(image_entry.tags.iter().any(|tag| tag.name == "image-rule"));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hybrid_search_finds_a_paraphrase_without_replacing_fts() {
        if !crate::semantic::available() {
            return;
        }
        let (svc, _written, dir) = test_service(false);
        svc.set_semantic_search_enabled(true);
        svc.db
            .insert_text_entry(
                ContentType::Text,
                "Restart the computer after installing updates",
                "text/plain",
                Some("notes"),
            )
            .unwrap();
        let query = SearchQuery {
            text: "reboot the machine".into(),
            workspace_id: Some(1),
            ..Default::default()
        };
        // The first request queues the legacy library for background indexing.
        let _ = svc.query_hybrid(&query, 10).unwrap();
        for _ in 0..100 {
            if !svc
                .db
                .pending_semantic_ids(1, crate::semantic::MODEL_ID, crate::semantic::MODEL_VERSION)
                .unwrap()
                .is_empty()
            {
                std::thread::sleep(Duration::from_millis(25));
            } else {
                break;
            }
        }
        let results = svc.query_hybrid(&query, 10).unwrap();
        assert_eq!(
            results
                .first()
                .and_then(|entry| entry.text_content.as_deref()),
            Some("Restart the computer after installing updates")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn test_reset_defaults_applies_tracking_rule_to_new_clip() {
        let (svc, _written, dir) = test_service(false);
        svc.reset_default_rules().unwrap();

        let url = "https://example.com/docs?utm_source=news&id=42";
        svc.ingest_gtk_text(url.to_string());

        let entries = svc.query_entries(&SearchQuery {
            content_type: Some(ContentType::Url),
            ..Default::default()
        });
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].text_content.as_deref(),
            Some("https://example.com/docs?id=42")
        );
        assert!(svc
            .last_rule_match()
            .is_some_and(|reason| reason.contains("Strip UTM & Tracking Params")));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_custom_automation_rule_pins_new_matching_clip() {
        let (svc, _written, dir) = test_service(false);
        svc.create_rule(
            "Pin matching notes",
            10,
            None,
            RuleConditionKind::Contains,
            "automate-me",
            RuleActionKind::Pin,
            "",
        )
        .unwrap();

        svc.ingest_gtk_text("Please automate-me this clipboard note".to_string());

        let entries = svc.query_entries(&SearchQuery {
            text: "automate-me".to_string(),
            ..Default::default()
        });
        assert_eq!(entries.len(), 1);
        assert!(entries[0].is_pinned);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_version_discovery_group_lifecycle_and_safe_restore() {
        let (svc, written, dir) = test_service(false);

        let e1 = svc
            .db
            .insert_text_entry_with_options(
                ContentType::Text,
                "Project Proposal: build local clipboard history manager in Rust",
                "text/plain",
                Some("Notes"),
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap()
            .unwrap();
        let e2 = svc
            .db
            .insert_text_entry_with_options(
                ContentType::Text,
                "Project Proposal: build local clipboard history manager in Rust with version compare",
                "text/plain",
                Some("Notes"),
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap()
            .unwrap();
        let unrelated = svc
            .db
            .insert_text_entry_with_options(
                ContentType::Text,
                "Grocery shopping list: apples, oat milk, coffee beans",
                "text/plain",
                Some("Notes"),
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap()
            .unwrap();

        // Missing entry returns error
        assert!(svc.find_previous_versions_for_entry(999_999).is_err());

        // Discovery from entry finds e1 and excludes unrelated
        let (_anchor, candidates) = svc.find_previous_versions_for_entry(e2).unwrap();
        assert!(candidates.iter().any(|c| c.entry.id == e1));
        assert!(!candidates.iter().any(|c| c.entry.id == unrelated));

        // Workspace cluster discovery finds the cluster without auto-grouping
        let cancel = AtomicBool::new(false);
        let clusters = svc.discover_version_clusters(1, &cancel).unwrap();
        assert_eq!(clusters.len(), 1);
        assert!(svc.list_version_group_summaries(Some(1)).is_empty());

        // Confirm group creation, rename, restore older version, remove individual, ungroup all
        let gid = svc
            .group_entries_into_version(&[e1, e2], "Initial Draft", 1)
            .unwrap();
        svc.rename_version_group(gid, "Project Proposal").unwrap();
        let summaries = svc.list_version_group_summaries(Some(1));
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].group.title, "Project Proposal");
        assert_eq!(summaries[0].version_count, 2);

        // Restore older version (e1): writes to clipboard, records new event, preserves e1 & e2
        let restored_id = svc.restore_version_entry(e1).unwrap();
        assert_ne!(restored_id, e1);
        assert_eq!(
            written.lock().unwrap().last().map(String::as_str),
            Some("Project Proposal: build local clipboard history manager in Rust")
        );
        assert!(svc.get_entry(e1).is_some());
        assert!(svc.get_entry(e2).is_some());

        // Remove individual version keeps original clip in library
        svc.ungroup_entry(e1).unwrap();
        assert!(svc.get_entry(e1).is_some());
        assert_eq!(
            svc.list_version_group_summaries(Some(1))[0].version_count,
            1
        );

        // Ungroup all preserves remaining clip in library
        svc.delete_version_group(gid, false).unwrap();
        assert!(svc.list_version_group_summaries(Some(1)).is_empty());
        assert!(svc.get_entry(e2).is_some());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_version_privacy_exclusions_and_restore_failure() {
        let (svc, _written, dir) = test_service(true);

        svc.add_exclusion("KeePassXC").unwrap();
        let excluded_id = svc
            .db
            .insert_text_entry_with_options(
                ContentType::Text,
                "Project Proposal: confidential draft from excluded app",
                "text/plain",
                Some("KeePassXC"),
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap()
            .unwrap();
        let normal_id = svc
            .db
            .insert_text_entry_with_options(
                ContentType::Text,
                "Project Proposal: confidential draft from normal editor",
                "text/plain",
                Some("Editor"),
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap()
            .unwrap();
        let sensitive_id = svc
            .db
            .insert_text_entry_with_options(
                ContentType::Text,
                "Project Proposal: api_key=secret_token_value_123456",
                "text/plain",
                Some("Editor"),
                DuplicateHandling::KeepBoth,
                true,
                1,
            )
            .unwrap()
            .unwrap();

        // Excluded app and sensitive entries are rejected as anchors and excluded from discovery
        assert!(svc.find_previous_versions_for_entry(excluded_id).is_err());
        assert!(svc.find_previous_versions_for_entry(sensitive_id).is_err());

        let (_anchor, candidates) = svc.find_previous_versions_for_entry(normal_id).unwrap();
        assert!(!candidates.iter().any(|c| c.entry.id == excluded_id));
        assert!(!candidates.iter().any(|c| c.entry.id == sensitive_id));

        // Private mode blocks ingestion into history
        let mut settings = svc.get_settings();
        settings.private_mode = true;
        svc.save_settings(&settings).unwrap();
        svc.ingest_gtk_text("Private mode clipboard note should not be saved".to_string());
        let all = svc.query_entries(&SearchQuery {
            text: "Private mode clipboard note".to_string(),
            ..Default::default()
        });
        assert!(all.is_empty());

        // Failed clipboard write returns Err cleanly without crashing
        assert!(svc.restore_version_entry(normal_id).is_err());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_version_discovery_large_history_bounded_performance() {
        let (svc, _written, dir) = test_service(false);

        for i in 0..400 {
            let text = format!(
                "Unique log entry number {} with distinct payload token_{}",
                i, i
            );
            svc.db
                .insert_text_entry_with_options(
                    ContentType::Text,
                    &text,
                    "text/plain",
                    Some("Terminal"),
                    DuplicateHandling::KeepBoth,
                    false,
                    1,
                )
                .unwrap();
        }

        let start = Instant::now();
        let cancel = AtomicBool::new(false);
        let clusters = svc.discover_version_clusters(1, &cancel).unwrap();
        let elapsed = start.elapsed();

        assert!(elapsed.as_millis() < 1500, "Discovery took {:?}", elapsed);
        assert!(clusters.len() <= 12);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_statistics_dashboard_cache_and_invalidation() {
        let (svc, _written, dir) = test_service(false);

        let initial = svc
            .get_statistics_dashboard(StatsRange::Last14Days)
            .unwrap();
        assert_eq!(initial.filtered_total, 0);

        svc.ingest_gtk_text("First stats test clip".to_string());
        let updated = svc
            .get_statistics_dashboard(StatsRange::Last14Days)
            .unwrap();
        assert_eq!(updated.filtered_total, 1);

        // Second call hits cache with identical result
        let cached = svc
            .get_statistics_dashboard(StatsRange::Last14Days)
            .unwrap();
        assert_eq!(cached, updated);

        // Different range bypasses range mismatch and returns matching range
        let d7 = svc.get_statistics_dashboard(StatsRange::Last7Days).unwrap();
        assert_eq!(d7.range, StatsRange::Last7Days);
        assert_eq!(d7.filtered_total, 1);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_statistics_dashboard_large_history_performance() {
        let (svc, _written, dir) = test_service(false);

        for i in 0..1000 {
            let text = format!("Stats benchmark clipboard entry #{}", i);
            svc.db
                .insert_text_entry_with_options(
                    ContentType::Text,
                    &text,
                    "text/plain",
                    Some("Terminal"),
                    DuplicateHandling::KeepBoth,
                    false,
                    1,
                )
                .unwrap();
        }
        svc.bump_revision();

        let start = Instant::now();
        let dash = svc
            .get_statistics_dashboard(StatsRange::Last30Days)
            .unwrap();
        let elapsed = start.elapsed();

        assert_eq!(dash.filtered_total, 1000);
        assert_eq!(dash.top_source_apps[0].app_name, "Terminal");
        assert_eq!(dash.top_source_apps[0].count, 1000);
        assert!(elapsed.as_millis() < 250, "Stats query took {:?}", elapsed);

        let _ = std::fs::remove_dir_all(dir);
    }
}
