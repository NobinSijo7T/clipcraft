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
    pub folder_id: Option<i64>,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub id: i64,
    pub content_type: ContentType,
    pub text_content: Option<String>,
    pub preview_text: String,
    pub content_hash: String,
    pub category_id: Option<i64>,
    pub folder_id: Option<i64>,
    pub tags: Vec<Tag>,
    pub source_app: Option<String>,
    pub is_pinned: bool,
    pub is_favorite: bool,
    pub access_count: u64,
    pub is_sensitive: bool,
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
}

impl ThemeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "dark" => ThemeMode::Dark,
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
    pub folder_id: Option<i64>,
    pub tag_id: Option<i64>,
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
            folder_id: None,
            tag_id: None,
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
    pub poll_interval_ms: u64,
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
            poll_interval_ms: 500,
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
