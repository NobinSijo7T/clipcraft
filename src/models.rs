use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContentType {
    Text,
    Url,
    Image,
    File,
}

impl ContentType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ContentType::Text => "text",
            ContentType::Url => "url",
            ContentType::Image => "image",
            ContentType::File => "file",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "url" => ContentType::Url,
            "image" => ContentType::Image,
            "file" => ContentType::File,
            _ => ContentType::Text,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ContentType::Text => "Text",
            ContentType::Url => "Link",
            ContentType::Image => "Image",
            ContentType::File => "File",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageMetadata {
    pub id: i64,
    pub sha256_hash: String,
    pub original_path: String,
    pub thumbnail_path: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_size: u64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snippet {
    pub id: i64,
    pub name: String,
    pub content: String,
    pub workspace_id: i64,
    pub abbreviation: String,
    pub folder_id: Option<i64>,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub is_default: bool,
    pub is_temporary: bool,
    pub is_archived: bool,
    pub retention_days: Option<u32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceDeleteAction {
    MoveToDefault,
    ArchiveWorkspace,
    DeleteEntries,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasteKit {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub workspace_id: i64,
    pub tags: Vec<String>,
    pub item_count: usize,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasteKitItem {
    pub id: i64,
    pub kit_id: i64,
    pub position: i64,
    pub title: String,
    pub content: String,
    pub source_entry_id: Option<i64>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionGroup {
    pub id: i64,
    pub title: String,
    pub workspace_id: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionGroupSummary {
    pub group: VersionGroup,
    pub version_count: usize,
    pub latest_updated_at: Option<DateTime<Utc>>,
    pub latest_preview: String,
    pub latest_entry_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionCandidate {
    pub entry: ClipboardEntry,
    pub similarity_score: f32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiscoveredVersionCluster {
    pub anchor: ClipboardEntry,
    pub suggested_title: String,
    pub candidates: Vec<VersionCandidate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub id: i64,
    pub content_type: ContentType,
    pub text_content: Option<String>,
    pub preview_text: String,
    pub content_hash: String,
    pub category_id: Option<i64>,
    pub workspace_id: i64,
    pub folder_id: Option<i64>,
    pub version_group_id: Option<i64>,
    pub tags: Vec<Tag>,
    pub source_app: Option<String>,
    pub is_pinned: bool,
    pub is_favorite: bool,
    pub access_count: u64,
    pub is_sensitive: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub byte_size: u64,
    pub mime_type: String,
    pub image: Option<ImageMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppExclusion {
    pub id: i64,
    pub app_name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}

impl ThemeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::System => "system",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "dark" => ThemeMode::Dark,
            "system" | "auto" => ThemeMode::System,
            _ => ThemeMode::Light,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    Grid,
    List,
}

impl ViewMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ViewMode::Grid => "grid",
            ViewMode::List => "list",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "list" => ViewMode::List,
            _ => ViewMode::Grid,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccentColor {
    Blue,
    Yellow,
    Green,
    Peach,
}

impl AccentColor {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccentColor::Blue => "blue",
            AccentColor::Yellow => "yellow",
            AccentColor::Green => "green",
            AccentColor::Peach => "peach",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "yellow" => AccentColor::Yellow,
            "green" => AccentColor::Green,
            "peach" => AccentColor::Peach,
            _ => AccentColor::Blue,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutDensity {
    Comfortable,
    Compact,
}

impl LayoutDensity {
    pub fn as_str(&self) -> &'static str {
        match self {
            LayoutDensity::Comfortable => "comfortable",
            LayoutDensity::Compact => "compact",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "compact" => LayoutDensity::Compact,
            _ => LayoutDensity::Comfortable,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardSize {
    Small,
    Medium,
    Large,
}

impl CardSize {
    pub fn as_str(&self) -> &'static str {
        match self {
            CardSize::Small => "small",
            CardSize::Medium => "medium",
            CardSize::Large => "large",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "small" => CardSize::Small,
            "large" => CardSize::Large,
            _ => CardSize::Medium,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SensitiveHandling {
    Ignore,
    Warn,
    Allow,
}

impl SensitiveHandling {
    pub fn as_str(&self) -> &'static str {
        match self {
            SensitiveHandling::Ignore => "ignore",
            SensitiveHandling::Warn => "warn",
            SensitiveHandling::Allow => "allow",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "warn" => SensitiveHandling::Warn,
            "allow" => SensitiveHandling::Allow,
            _ => SensitiveHandling::Ignore,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DuplicateHandling {
    UpdateTimestamp,
    Ignore,
    KeepBoth,
}

impl DuplicateHandling {
    pub fn as_str(&self) -> &'static str {
        match self {
            DuplicateHandling::UpdateTimestamp => "update",
            DuplicateHandling::Ignore => "ignore",
            DuplicateHandling::KeepBoth => "keep",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "ignore" => DuplicateHandling::Ignore,
            "keep" => DuplicateHandling::KeepBoth,
            _ => DuplicateHandling::UpdateTimestamp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortOrder {
    Newest,
    Oldest,
    MostUsed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateFilter {
    All,
    Today,
    Last7Days,
    Last30Days,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchQuery {
    pub text: String,
    pub content_type: Option<ContentType>,
    pub date_filter: DateFilter,
    pub sort_order: SortOrder,
    pub workspace_id: Option<i64>,
    pub folder_id: Option<i64>,
    pub tag_id: Option<i64>,
    pub version_group_id: Option<i64>,
    pub only_pinned: bool,
    pub only_favorites: bool,
    pub limit: usize,
    pub offset: usize,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            text: String::new(),
            content_type: None,
            date_filter: DateFilter::All,
            sort_order: SortOrder::Newest,
            workspace_id: None,
            folder_id: None,
            tag_id: None,
            version_group_id: None,
            only_pinned: false,
            only_favorites: false,
            limit: 25,
            offset: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserSettings {
    pub theme: ThemeMode,
    pub accent_color: AccentColor,
    pub layout_density: LayoutDensity,
    pub card_size: CardSize,
    pub view_mode: ViewMode,
    pub private_mode: bool,
    pub monitoring_paused: bool,
    pub sensitive_handling: SensitiveHandling,
    pub duplicate_handling: DuplicateHandling,
    pub retention_days: u32,       // 0 = forever
    pub max_image_storage_mb: u64, // e.g. 500 MB
    pub max_history_items: usize,  // e.g. 1000
    pub global_shortcut: String,   // Open main app
    pub popup_shortcut: String,    // Open quick popup
    pub private_shortcut: String,  // Toggle private mode
    pub pause_shortcut: String,    // Pause/resume monitoring
    pub launch_on_startup: bool,
    pub start_minimized: bool,
    pub run_in_background: bool,
    pub show_notifications: bool,
    pub automatic_update_checks_enabled: bool,
    pub poll_interval_ms: u64,
    pub active_workspace_id: i64,
    pub palette_shortcut: String,
    pub paste_guard_enabled: bool,
    pub onboarding_completed: bool,
    pub version_how_it_works_dismissed: bool,
    pub update_last_checked_at: Option<String>,
    pub update_latest_version: Option<String>,
    pub update_latest_title: Option<String>,
    pub update_latest_notes: Option<String>,
    pub update_latest_published_at: Option<String>,
    pub update_notified_version: Option<String>,
    pub update_dismissed_version: Option<String>,
    pub update_rpm_asset_name: Option<String>,
    pub update_deb_asset_name: Option<String>,
    pub update_checksums_asset_name: Option<String>,
    pub update_checksums_signature_asset_name: Option<String>,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Light,
            accent_color: AccentColor::Blue,
            layout_density: LayoutDensity::Comfortable,
            card_size: CardSize::Medium,
            view_mode: ViewMode::Grid,
            private_mode: false,
            monitoring_paused: false,
            sensitive_handling: SensitiveHandling::Ignore,
            duplicate_handling: DuplicateHandling::UpdateTimestamp,
            retention_days: 30,
            max_image_storage_mb: 500,
            max_history_items: 1000,
            global_shortcut: "<Control><Shift>v".to_string(),
            popup_shortcut: "<Control><Alt>v".to_string(),
            private_shortcut: "<Control><Shift>p".to_string(),
            pause_shortcut: "<Control><Shift>m".to_string(),
            launch_on_startup: false,
            start_minimized: false,
            run_in_background: true,
            show_notifications: false,
            automatic_update_checks_enabled: false,
            poll_interval_ms: 500,
            active_workspace_id: 1,
            palette_shortcut: "<Control><Alt>k".to_string(),
            paste_guard_enabled: true,
            onboarding_completed: false,
            version_how_it_works_dismissed: false,
            update_last_checked_at: None,
            update_latest_version: None,
            update_latest_title: None,
            update_latest_notes: None,
            update_latest_published_at: None,
            update_notified_version: None,
            update_dismissed_version: None,
            update_rpm_asset_name: None,
            update_deb_asset_name: None,
            update_checksums_asset_name: None,
            update_checksums_signature_asset_name: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryStats {
    pub total_entries: usize,
    pub text_count: usize,
    pub url_count: usize,
    pub file_count: usize,
    pub pinned_count: usize,
    pub favorite_count: usize,
    pub image_count: usize,
    pub image_storage_bytes: u64,
    pub recent_24h_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatsRange {
    Last7Days,
    Last14Days,
    Last30Days,
    AllTime,
}

impl StatsRange {
    pub fn days(&self) -> Option<i64> {
        match self {
            StatsRange::Last7Days => Some(7),
            StatsRange::Last14Days => Some(14),
            StatsRange::Last30Days => Some(30),
            StatsRange::AllTime => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            StatsRange::Last7Days => "Last 7 days",
            StatsRange::Last14Days => "Last 14 days",
            StatsRange::Last30Days => "Last 30 days",
            StatsRange::AllTime => "All history",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyActivityPoint {
    pub date_iso: String,
    pub label: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentTypeSlice {
    pub content_type: ContentType,
    pub label: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceAppStat {
    pub app_name: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StorageBreakdown {
    pub images_bytes: u64,
    pub file_refs_bytes: u64,
    pub text_links_bytes: u64,
    pub database_file_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatisticsDashboardData {
    pub range: StatsRange,
    pub filtered_total: usize,
    pub distinct_active_days: usize,
    pub daily_activity: Vec<DailyActivityPoint>,
    pub content_breakdown: Vec<ContentTypeSlice>,
    pub hourly_activity: [usize; 24],
    pub weekday_activity: [usize; 7],
    pub top_source_apps: Vec<SourceAppStat>,
    pub unattributed_app_count: usize,
    pub storage: StorageBreakdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleConditionKind {
    Contains,
    Regex,
    UrlDomain,
    MinLength,
    ContentType,
}

impl RuleConditionKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            RuleConditionKind::Contains => "contains",
            RuleConditionKind::Regex => "regex",
            RuleConditionKind::UrlDomain => "url_domain",
            RuleConditionKind::MinLength => "min_length",
            RuleConditionKind::ContentType => "content_type",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "regex" => RuleConditionKind::Regex,
            "url_domain" => RuleConditionKind::UrlDomain,
            "min_length" => RuleConditionKind::MinLength,
            "content_type" => RuleConditionKind::ContentType,
            _ => RuleConditionKind::Contains,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            RuleConditionKind::Contains => "contains",
            RuleConditionKind::Regex => "matches regex",
            RuleConditionKind::UrlDomain => "domain is",
            RuleConditionKind::MinLength => "length >=",
            RuleConditionKind::ContentType => "type is",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleActionKind {
    Pin,
    AddTag,
    AssignWorkspace,
    MarkSensitive,
    TrimWhitespace,
    StripUrlTracking,
    Ignore,
}

impl RuleActionKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            RuleActionKind::Pin => "pin",
            RuleActionKind::AddTag => "add_tag",
            RuleActionKind::AssignWorkspace => "assign_workspace",
            RuleActionKind::MarkSensitive => "mark_sensitive",
            RuleActionKind::TrimWhitespace => "trim_whitespace",
            RuleActionKind::StripUrlTracking => "strip_tracking",
            RuleActionKind::Ignore => "ignore",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "add_tag" => RuleActionKind::AddTag,
            "assign_workspace" => RuleActionKind::AssignWorkspace,
            "mark_sensitive" => RuleActionKind::MarkSensitive,
            "trim_whitespace" => RuleActionKind::TrimWhitespace,
            "strip_tracking" => RuleActionKind::StripUrlTracking,
            "ignore" => RuleActionKind::Ignore,
            _ => RuleActionKind::Pin,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            RuleActionKind::Pin => "Pin clip",
            RuleActionKind::AddTag => "Add tag",
            RuleActionKind::AssignWorkspace => "Move to workspace",
            RuleActionKind::MarkSensitive => "Mark sensitive",
            RuleActionKind::TrimWhitespace => "Trim whitespace",
            RuleActionKind::StripUrlTracking => "Strip tracking params",
            RuleActionKind::Ignore => "Ignore clip",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationRule {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
    pub priority: i32,
    pub workspace_id: Option<i64>,
    pub condition_kind: RuleConditionKind,
    pub condition_value: String,
    pub action_kind: RuleActionKind,
    pub action_value: String,
    pub created_at: DateTime<Utc>,
}
