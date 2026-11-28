use crate::models::{
    AccentColor, AppExclusion, CardSize, ClipboardEntry, ContentType, DateFilter,
    DuplicateHandling, Folder, HistoryStats, ImageMetadata, LayoutDensity, SearchQuery,
    SensitiveHandling, Snippet, SortOrder, Tag, ThemeMode, UserSettings, ViewMode,
};
use crate::storage::image_store::{ImageStore, ImageStoreError};
use crate::storage::migrations::{run_migrations, MigrationError};
use chrono::{DateTime, Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Migration error: {0}")]
    Migration(#[from] MigrationError),
    #[error("Image store error: {0}")]
    Image(#[from] ImageStoreError),
    #[error("Lock poisoned")]
    LockPoisoned,
    #[error("Storage error: {0}")]
    Custom(String),
}

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
    image_store: ImageStore,
}

impl Database {
    pub fn open(db_path: &Path, image_store: ImageStore) -> Result<Self, StorageError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let conn = Connection::open(db_path)?;
        run_migrations(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            image_store,
        })
    }

    pub fn image_store(&self) -> &ImageStore {
        &self.image_store
    }

    pub fn hash_text(text: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(text.as_bytes());
        hex::encode(hasher.finalize())
    }

    fn parse_dt(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now())
    }

    fn map_entry(row: &Row) -> rusqlite::Result<ClipboardEntry> {
        let content_type_str: String = row.get("content_type")?;
        let created_str: String = row.get("created_at")?;
        let updated_str: String = row.get("updated_at")?;
        let image_id: Option<i64> = row.get("img_id")?;

        let image = if let Some(img_id) = image_id {
            let img_created: String = row.get("img_created_at")?;
            Some(ImageMetadata {
                id: img_id,
                sha256_hash: row.get("img_hash")?,
                original_path: row.get("img_original_path")?,
                thumbnail_path: row.get("img_thumbnail_path")?,
                mime_type: row.get("img_mime_type")?,
                width: row.get::<_, i64>("img_width")? as u32,
                height: row.get::<_, i64>("img_height")? as u32,
                byte_size: row.get::<_, i64>("img_byte_size")? as u64,
                created_at: Self::parse_dt(&img_created),
            })
        } else {
            None
        };

        Ok(ClipboardEntry {
            id: row.get("id")?,
            content_type: ContentType::from_str(&content_type_str),
            text_content: row.get("text_content")?,
            preview_text: row.get("preview_text")?,
            content_hash: row.get("content_hash")?,
            category_id: row.get("category_id")?,
            folder_id: row.get("folder_id")?,
            tags: Vec::new(),
            source_app: row.get("source_app")?,
            is_pinned: row.get::<_, i64>("is_pinned")? != 0,
            is_favorite: row.get::<_, i64>("is_favorite")? != 0,
            access_count: row.get::<_, i64>("access_count").unwrap_or(0) as u64,
            is_sensitive: row.get::<_, i64>("is_sensitive").unwrap_or(0) != 0,
            created_at: Self::parse_dt(&created_str),
            updated_at: Self::parse_dt(&updated_str),
            byte_size: row.get::<_, i64>("byte_size")? as u64,
            mime_type: row.get("mime_type")?,
            image,
        })
    }

    pub fn insert_text_entry(
        &self,
        content_type: ContentType,
        text: &str,
        mime_type: &str,
        source_app: Option<&str>,
    ) -> Result<i64, StorageError> {
        self.insert_text_entry_with_options(
            content_type,
            text,
            mime_type,
            source_app,
            DuplicateHandling::UpdateTimestamp,
            false,
        )?
        .ok_or_else(|| StorageError::Custom("Duplicate entry ignored".to_string()))
    }

    pub fn insert_text_entry_with_options(
        &self,
        content_type: ContentType,
        text: &str,
        mime_type: &str,
        source_app: Option<&str>,
        duplicate_handling: DuplicateHandling,
        is_sensitive: bool,
    ) -> Result<Option<i64>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let hash = Self::hash_text(text);
        let now = Utc::now().to_rfc3339();
        let preview = Self::make_preview(text, 240);
        let byte_size = text.len() as i64;

        if duplicate_handling != DuplicateHandling::KeepBoth {
            // Verify both hash AND exact text_content to prevent hash collision bugs
            let existing_id: Option<i64> = conn
                .query_row(
                    "SELECT id FROM clipboard_entries
                     WHERE content_hash = ?1 AND content_type = ?2 AND text_content = ?3
                     LIMIT 1",
                    params![hash, content_type.as_str(), text],
                    |r| r.get(0),
                )
                .optional()?;

            if let Some(id) = existing_id {
                if duplicate_handling == DuplicateHandling::Ignore {
                    return Ok(None);
                }
                conn.execute(
                    "UPDATE clipboard_entries
                     SET updated_at = ?1, source_app = COALESCE(?2, source_app)
                     WHERE id = ?3",
                    params![now, source_app, id],
                )?;
                return Ok(Some(id));
            }
        }

        let category_id: Option<i64> = match content_type {
            ContentType::Url => Some(2),
            ContentType::Image => Some(3),
            ContentType::File => Some(4),
            ContentType::Text => Some(1),
        };

        conn.execute(
            "INSERT INTO clipboard_entries (
                content_type, text_content, preview_text, content_hash, category_id,
                source_app, is_pinned, is_favorite, is_sensitive, created_at, updated_at, byte_size, mime_type
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, ?7, ?8, ?8, ?9, ?10)",
            params![
                content_type.as_str(),
                text,
                preview,
                hash,
                category_id,
                source_app,
                if is_sensitive { 1 } else { 0 },
                now,
                byte_size,
                mime_type
            ],
        )?;

        Ok(Some(conn.last_insert_rowid()))
    }

    pub fn insert_image_entry(
        &self,
        raw_bytes: &[u8],
        mime_hint: &str,
        source_app: Option<&str>,
    ) -> Result<i64, StorageError> {
        let saved = self.image_store.save_image(raw_bytes, mime_hint)?;
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();

        let existing_img_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM image_assets WHERE sha256_hash = ?1 LIMIT 1",
                params![saved.sha256_hash],
                |r| r.get(0),
            )
            .optional()?;

        let image_id = if let Some(id) = existing_img_id {
            id
        } else {
            conn.execute(
                "INSERT INTO image_assets (
                    sha256_hash, original_path, thumbnail_path, mime_type,
                    width, height, byte_size, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    saved.sha256_hash,
                    saved.original_path.to_string_lossy().to_string(),
                    saved.thumbnail_path.to_string_lossy().to_string(),
                    saved.mime_type,
                    saved.width as i64,
                    saved.height as i64,
                    saved.byte_size as i64,
                    now
                ],
            )?;
            conn.last_insert_rowid()
        };

        let existing_entry_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM clipboard_entries WHERE image_id = ?1 LIMIT 1",
                params![image_id],
                |r| r.get(0),
            )
            .optional()?;

        if let Some(id) = existing_entry_id {
            conn.execute(
                "UPDATE clipboard_entries SET updated_at = ?1, source_app = COALESCE(?2, source_app) WHERE id = ?3",
                params![now, source_app, id],
            )?;
            return Ok(id);
        }

        let preview = format!(
            "Image {}x{} ({})",
            saved.width,
            saved.height,
            saved.mime_type.replace("image/", "").to_uppercase()
        );

        conn.execute(
            "INSERT INTO clipboard_entries (
                content_type, text_content, preview_text, content_hash, category_id,
                source_app, is_pinned, is_favorite, created_at, updated_at, byte_size, mime_type, image_id
            ) VALUES ('image', NULL, ?1, ?2, 3, ?3, 0, 0, ?4, ?4, ?5, ?6, ?7)",
            params![
                preview,
                saved.sha256_hash,
                source_app,
                now,
                saved.byte_size as i64,
                saved.mime_type,
                image_id
            ],
        )?;

        Ok(conn.last_insert_rowid())
    }

    pub fn query_entries(&self, query: &SearchQuery) -> Result<Vec<ClipboardEntry>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;

        let mut sql = String::from(
            "SELECT e.id, e.content_type,
                    CASE WHEN length(e.text_content) <= 4096 THEN e.text_content ELSE NULL END AS text_content,
                    e.preview_text, e.content_hash,
                    e.category_id, e.folder_id, e.source_app, e.is_pinned, e.is_favorite,
                    e.access_count, e.is_sensitive, e.created_at, e.updated_at, e.byte_size, e.mime_type,
                    i.id AS img_id, i.sha256_hash AS img_hash,
                    i.original_path AS img_original_path, i.thumbnail_path AS img_thumbnail_path,
                    i.mime_type AS img_mime_type, i.width AS img_width, i.height AS img_height,
                    i.byte_size AS img_byte_size, i.created_at AS img_created_at
             FROM clipboard_entries e
             LEFT JOIN image_assets i ON e.image_id = i.id",
        );

        let mut conditions: Vec<String> = Vec::new();
        let mut bind_values: Vec<rusqlite::types::Value> = Vec::new();

        let trimmed = query.text.trim();
        if !trimmed.is_empty() {
            sql.push_str(" INNER JOIN clipboard_fts fts ON fts.rowid = e.id");
            let fts_expr = Self::build_fts_query(trimmed);
            conditions.push("clipboard_fts MATCH ?".to_string());
            bind_values.push(rusqlite::types::Value::Text(fts_expr));
        }

        if let Some(tag_id) = query.tag_id {
            sql.push_str(" INNER JOIN entry_tags et ON et.entry_id = e.id");
            conditions.push("et.tag_id = ?".to_string());
            bind_values.push(rusqlite::types::Value::Integer(tag_id));
        }

        if let Some(ct) = query.content_type {
            conditions.push("e.content_type = ?".to_string());
            bind_values.push(rusqlite::types::Value::Text(ct.as_str().to_string()));
        }

        if let Some(folder_id) = query.folder_id {
            conditions.push("e.folder_id = ?".to_string());
            bind_values.push(rusqlite::types::Value::Integer(folder_id));
        }

        if query.only_pinned {
            conditions.push("e.is_pinned = 1".to_string());
        }

        if query.only_favorites {
            conditions.push("e.is_favorite = 1".to_string());
        }

        let cutoff = match query.date_filter {
            DateFilter::All => None,
            DateFilter::Today => Some(Utc::now() - Duration::hours(24)),
            DateFilter::Last7Days => Some(Utc::now() - Duration::days(7)),
            DateFilter::Last30Days => Some(Utc::now() - Duration::days(30)),
        };

        if let Some(dt) = cutoff {
            conditions.push("e.updated_at >= ?".to_string());
            bind_values.push(rusqlite::types::Value::Text(dt.to_rfc3339()));
        }

        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }

        let order_clause = match query.sort_order {
            SortOrder::Newest => " ORDER BY e.updated_at DESC, e.id DESC",
            SortOrder::Oldest => " ORDER BY e.updated_at ASC, e.id ASC",
            SortOrder::MostUsed => " ORDER BY e.access_count DESC, e.updated_at DESC",
        };
        sql.push_str(order_clause);
        sql.push_str(" LIMIT ? OFFSET ?");
        bind_values.push(rusqlite::types::Value::Integer(query.limit as i64));
        bind_values.push(rusqlite::types::Value::Integer(query.offset as i64));

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind_values), Self::map_entry)?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        if !results.is_empty() {
            Self::populate_tags_for_entries(&conn, &mut results)?;
        }

        Ok(results)
    }

    fn populate_tags_for_entries(
        conn: &Connection,
        entries: &mut [ClipboardEntry],
    ) -> Result<(), StorageError> {
        let mut stmt = conn.prepare(
            "SELECT et.entry_id, t.id, t.name, t.color
             FROM entry_tags et
             JOIN tags t ON t.id = et.tag_id",
        )?;
        let mut map: HashMap<i64, Vec<Tag>> = HashMap::new();
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                Tag {
                    id: r.get(1)?,
                    name: r.get(2)?,
                    color: r.get(3)?,
                },
            ))
        })?;
        for row in rows {
            let (eid, tag) = row?;
            map.entry(eid).or_default().push(tag);
        }
        for entry in entries.iter_mut() {
            if let Some(tags) = map.remove(&entry.id) {
                entry.tags = tags;
            }
        }
        Ok(())
    }

    pub fn get_entry(&self, id: i64) -> Result<Option<ClipboardEntry>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let sql = "SELECT e.id, e.content_type, e.text_content, e.preview_text, e.content_hash,
                          e.category_id, e.folder_id, e.source_app, e.is_pinned, e.is_favorite,
                          e.access_count, e.is_sensitive, e.created_at, e.updated_at, e.byte_size, e.mime_type,
                          i.id AS img_id, i.sha256_hash AS img_hash,
                          i.original_path AS img_original_path, i.thumbnail_path AS img_thumbnail_path,
                          i.mime_type AS img_mime_type, i.width AS img_width, i.height AS img_height,
                          i.byte_size AS img_byte_size, i.created_at AS img_created_at
                   FROM clipboard_entries e
                   LEFT JOIN image_assets i ON e.image_id = i.id
                   WHERE e.id = ?1";
        let mut entry = conn
            .query_row(sql, params![id], Self::map_entry)
            .optional()?;
        if let Some(ref mut e) = entry {
            let mut slice = std::slice::from_mut(e);
            Self::populate_tags_for_entries(&conn, &mut slice)?;
        }
        Ok(entry)
    }

    pub fn increment_access_count(&self, id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "UPDATE clipboard_entries SET access_count = access_count + 1 WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    pub fn update_entry_text(&self, id: i64, new_text: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let hash = Self::hash_text(new_text);
        let preview = Self::make_preview(new_text, 240);
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE clipboard_entries
             SET text_content = ?1, preview_text = ?2, content_hash = ?3, byte_size = ?4, updated_at = ?5
             WHERE id = ?6",
            params![new_text, preview, hash, new_text.len() as i64, now, id],
        )?;
        Ok(())
    }

    pub fn set_pinned(&self, id: i64, pinned: bool) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let val = if pinned { 1 } else { 0 };
        conn.execute(
            "UPDATE clipboard_entries SET is_pinned = ?1 WHERE id = ?2",
            params![val, id],
        )?;
        if pinned {
            conn.execute(
                "INSERT OR REPLACE INTO pinned_entries (entry_id, pinned_at) VALUES (?1, ?2)",
                params![id, Utc::now().to_rfc3339()],
            )?;
        } else {
            conn.execute(
                "DELETE FROM pinned_entries WHERE entry_id = ?1",
                params![id],
            )?;
        }
        Ok(())
    }

    pub fn toggle_pin(&self, id: i64) -> Result<bool, StorageError> {
        let current: bool = {
            let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
            conn.query_row(
                "SELECT is_pinned FROM clipboard_entries WHERE id = ?1",
                params![id],
                |r| r.get::<_, i64>(0),
            )? != 0
        };
        let next = !current;
        self.set_pinned(id, next)?;
        Ok(next)
    }

    pub fn set_favorite(&self, id: i64, fav: bool) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let val = if fav { 1 } else { 0 };
        conn.execute(
            "UPDATE clipboard_entries SET is_favorite = ?1 WHERE id = ?2",
            params![val, id],
        )?;
        if fav {
            conn.execute(
                "INSERT OR REPLACE INTO favorites (entry_id, favorited_at) VALUES (?1, ?2)",
                params![id, Utc::now().to_rfc3339()],
            )?;
        } else {
            conn.execute("DELETE FROM favorites WHERE entry_id = ?1", params![id])?;
        }
        Ok(())
    }

    pub fn toggle_favorite(&self, id: i64) -> Result<bool, StorageError> {
        let current: bool = {
            let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
            conn.query_row(
                "SELECT is_favorite FROM clipboard_entries WHERE id = ?1",
                params![id],
                |r| r.get::<_, i64>(0),
            )? != 0
        };
        let next = !current;
        self.set_favorite(id, next)?;
        Ok(next)
    }

    pub fn delete_entry(&self, id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let image_info: Option<(i64, String, String)> = conn
            .query_row(
                "SELECT i.id, i.original_path, i.thumbnail_path
                 FROM clipboard_entries e
                 JOIN image_assets i ON e.image_id = i.id
                 WHERE e.id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        conn.execute("DELETE FROM clipboard_entries WHERE id = ?1", params![id])?;

        if let Some((img_id, orig, thumb)) = image_info {
            let ref_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM clipboard_entries WHERE image_id = ?1",
                params![img_id],
                |r| r.get(0),
            )?;
            if ref_count == 0 {
                conn.execute("DELETE FROM image_assets WHERE id = ?1", params![img_id])?;
                self.image_store.delete_files(&orig, &thumb);
            }
        }
        Ok(())
    }

    pub fn clear_history(&self, keep_pinned: bool) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        if keep_pinned {
            conn.execute("DELETE FROM clipboard_entries WHERE is_pinned = 0", [])?;
        } else {
            conn.execute("DELETE FROM clipboard_entries", [])?;
        }
        Self::prune_orphan_images(&conn, &self.image_store)?;
        Ok(())
    }

    pub fn clear_images(&self, keep_pinned: bool) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        if keep_pinned {
            conn.execute(
                "DELETE FROM clipboard_entries WHERE content_type = 'image' AND is_pinned = 0",
                [],
            )?;
        } else {
            conn.execute(
                "DELETE FROM clipboard_entries WHERE content_type = 'image'",
                [],
            )?;
        }
        Self::prune_orphan_images(&conn, &self.image_store)?;
        Ok(())
    }

    /// Batched cleanup to avoid CPU/disk spikes on large histories.
    pub fn cleanup_retention(
        &self,
        retention_days: u32,
        max_history_items: usize,
        max_image_storage_mb: u64,
    ) -> Result<usize, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut deleted = 0usize;

        if retention_days > 0 {
            let cutoff = (Utc::now() - Duration::days(retention_days as i64)).to_rfc3339();
            deleted += conn.execute(
                "DELETE FROM clipboard_entries WHERE id IN (
                    SELECT id FROM clipboard_entries
                    WHERE is_pinned = 0 AND is_favorite = 0 AND updated_at < ?1
                    LIMIT 250
                )",
                params![cutoff],
            )?;
        }

        if max_history_items > 0 {
            deleted += conn.execute(
                "DELETE FROM clipboard_entries WHERE id IN (
                    SELECT id FROM clipboard_entries
                    WHERE is_pinned = 0 AND is_favorite = 0
                    ORDER BY updated_at DESC
                    LIMIT 250 OFFSET ?1
                )",
                params![max_history_items as i64],
            )?;
        }

        let max_bytes = max_image_storage_mb * 1024 * 1024;
        if max_bytes > 0 {
            for _ in 0..50 {
                let total_bytes: i64 = conn.query_row(
                    "SELECT COALESCE(SUM(byte_size), 0) FROM image_assets",
                    [],
                    |r| r.get(0),
                )?;
                if (total_bytes as u64) <= max_bytes {
                    break;
                }
                let oldest_entry: Option<i64> = conn
                    .query_row(
                        "SELECT id FROM clipboard_entries
                         WHERE content_type = 'image' AND is_pinned = 0 AND is_favorite = 0
                         ORDER BY updated_at ASC LIMIT 1",
                        [],
                        |r| r.get(0),
                    )
                    .optional()?;
                match oldest_entry {
                    Some(eid) => {
                        deleted += conn
                            .execute("DELETE FROM clipboard_entries WHERE id = ?1", params![eid])?;
                        Self::prune_orphan_images(&conn, &self.image_store)?;
                    }
                    None => break,
                }
            }
        }

        Self::prune_orphan_images(&conn, &self.image_store)?;
        let _ = conn.execute_batch("PRAGMA shrink_memory;");
        Ok(deleted)
    }

    fn prune_orphan_images(conn: &Connection, store: &ImageStore) -> Result<(), StorageError> {
        let mut stmt = conn.prepare(
            "SELECT id, original_path, thumbnail_path FROM image_assets
             WHERE id NOT IN (SELECT DISTINCT image_id FROM clipboard_entries WHERE image_id IS NOT NULL)",
        )?;
        let orphans: Vec<(i64, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<Vec<_>, _>>()?;

        for (id, orig, thumb) in orphans {
            conn.execute("DELETE FROM image_assets WHERE id = ?1", params![id])?;
            store.delete_files(&orig, &thumb);
        }
        Ok(())
    }

    // Folders
    pub fn list_folders(&self) -> Result<Vec<Folder>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt =
            conn.prepare("SELECT id, name, color, created_at FROM folders ORDER BY name ASC")?;
        let rows = stmt.query_map([], |r| {
            let dt: String = r.get(3)?;
            Ok(Folder {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                created_at: Self::parse_dt(&dt),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub fn create_folder(&self, name: &str, color: &str) -> Result<i64, StorageError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Custom("Folder name cannot be empty".into()));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO folders (name, color, created_at) VALUES (?1, ?2, ?3)",
            params![trimmed, color, Utc::now().to_rfc3339()],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn rename_folder(&self, id: i64, new_name: &str) -> Result<(), StorageError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "UPDATE folders SET name = ?1 WHERE id = ?2",
            params![trimmed, id],
        )?;
        Ok(())
    }

    pub fn delete_folder(&self, id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        // Foreign key ON DELETE SET NULL keeps clipboard entries intact
        conn.execute("DELETE FROM folders WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn assign_entry_folder(
        &self,
        entry_id: i64,
        folder_id: Option<i64>,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "UPDATE clipboard_entries SET folder_id = ?1 WHERE id = ?2",
            params![folder_id, entry_id],
        )?;
        Ok(())
    }

    // Tags
    pub fn list_tags(&self) -> Result<Vec<Tag>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt = conn.prepare("SELECT id, name, color FROM tags ORDER BY name ASC")?;
        let rows = stmt.query_map([], |r| {
            Ok(Tag {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub fn create_tag(&self, name: &str, color: &str) -> Result<i64, StorageError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Custom("Tag name cannot be empty".into()));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "INSERT OR IGNORE INTO tags (name, color) VALUES (?1, ?2)",
            params![trimmed, color],
        )?;
        let id: i64 = conn.query_row(
            "SELECT id FROM tags WHERE name = ?1",
            params![trimmed],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    pub fn rename_tag(&self, id: i64, new_name: &str) -> Result<(), StorageError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "UPDATE tags SET name = ?1 WHERE id = ?2",
            params![trimmed, id],
        )?;
        Ok(())
    }

    pub fn delete_tag(&self, id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute("DELETE FROM tags WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn add_tag_to_entry(&self, entry_id: i64, tag_id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "INSERT OR IGNORE INTO entry_tags (entry_id, tag_id) VALUES (?1, ?2)",
            params![entry_id, tag_id],
        )?;
        Ok(())
    }

    pub fn remove_tag_from_entry(&self, entry_id: i64, tag_id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "DELETE FROM entry_tags WHERE entry_id = ?1 AND tag_id = ?2",
            params![entry_id, tag_id],
        )?;
        Ok(())
    }

    // Snippets
    pub fn list_snippets(&self, folder_id: Option<i64>) -> Result<Vec<Snippet>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let (sql, bind): (&str, Vec<rusqlite::types::Value>) = match folder_id {
            Some(fid) => (
                "SELECT id, name, content, folder_id, tags_csv, created_at, updated_at
                 FROM snippets WHERE folder_id = ?1 ORDER BY updated_at DESC",
                vec![rusqlite::types::Value::Integer(fid)],
            ),
            None => (
                "SELECT id, name, content, folder_id, tags_csv, created_at, updated_at
                 FROM snippets ORDER BY updated_at DESC",
                Vec::new(),
            ),
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind), |r| {
            let tags_csv: String = r.get(4)?;
            let created_s: String = r.get(5)?;
            let updated_s: String = r.get(6)?;
            Ok(Snippet {
                id: r.get(0)?,
                name: r.get(1)?,
                content: r.get(2)?,
                folder_id: r.get(3)?,
                tags: tags_csv
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect(),
                created_at: Self::parse_dt(&created_s),
                updated_at: Self::parse_dt(&updated_s),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub fn create_snippet(
        &self,
        name: &str,
        content: &str,
        folder_id: Option<i64>,
        tags: &[String],
    ) -> Result<i64, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        let tags_csv = tags.join(", ");
        conn.execute(
            "INSERT INTO snippets (name, content, folder_id, tags_csv, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![name.trim(), content, folder_id, tags_csv, now],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_snippet(
        &self,
        id: i64,
        name: &str,
        content: &str,
        folder_id: Option<i64>,
        tags: &[String],
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        let tags_csv = tags.join(", ");
        conn.execute(
            "UPDATE snippets SET name = ?1, content = ?2, folder_id = ?3, tags_csv = ?4, updated_at = ?5 WHERE id = ?6",
            params![name.trim(), content, folder_id, tags_csv, now, id],
        )?;
        Ok(())
    }

    pub fn delete_snippet(&self, id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute("DELETE FROM snippets WHERE id = ?1", params![id])?;
        Ok(())
    }

    // Safe SQLite Backup & Restore
    pub fn backup_database(&self, dest_path: &Path) -> Result<(), StorageError> {
        if dest_path.exists() {
            return Err(StorageError::Custom(format!(
                "Backup file already exists: {}",
                dest_path.display()
            )));
        }
        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut dst = Connection::open(dest_path)?;
        let backup = rusqlite::backup::Backup::new(&conn, &mut dst)?;
        backup.run_to_completion(100, std::time::Duration::from_millis(5), None)?;
        Ok(())
    }

    pub fn restore_database(&self, src_path: &Path) -> Result<(), StorageError> {
        if !src_path.exists() {
            return Err(StorageError::Custom("Backup file does not exist".into()));
        }
        let src = Connection::open(src_path)?;
        // Validate that it contains clipboard_entries table
        let valid: i64 = src.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='clipboard_entries'",
            [],
            |r| r.get(0),
        )?;
        if valid == 0 {
            return Err(StorageError::Custom(
                "Invalid ClipCraft backup database".into(),
            ));
        }

        let mut conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        {
            let backup = rusqlite::backup::Backup::new(&src, &mut conn)?;
            backup.run_to_completion(100, std::time::Duration::from_millis(5), None)?;
        }
        run_migrations(&conn)?;
        Ok(())
    }

    pub fn get_settings(&self) -> Result<UserSettings, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut settings = UserSettings::default();
        let mut stmt = conn.prepare("SELECT key, value FROM user_settings")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;

        for row in rows {
            let (k, v) = row?;
            match k.as_str() {
                "theme" => settings.theme = ThemeMode::from_str(&v),
                "accent_color" => settings.accent_color = AccentColor::from_str(&v),
                "layout_density" => settings.layout_density = LayoutDensity::from_str(&v),
                "card_size" => settings.card_size = CardSize::from_str(&v),
                "view_mode" => settings.view_mode = ViewMode::from_str(&v),
                "private_mode" => settings.private_mode = v == "true",
                "monitoring_paused" => settings.monitoring_paused = v == "true",
                "detect_sensitive" => {
                    if v == "false" {
                        settings.sensitive_handling = SensitiveHandling::Allow;
                    }
                }
                "sensitive_handling" => {
                    settings.sensitive_handling = SensitiveHandling::from_str(&v)
                }
                "duplicate_handling" => {
                    settings.duplicate_handling = DuplicateHandling::from_str(&v)
                }
                "retention_days" => {
                    if let Ok(n) = v.parse() {
                        settings.retention_days = n;
                    }
                }
                "max_image_storage_mb" => {
                    if let Ok(n) = v.parse() {
                        settings.max_image_storage_mb = n;
                    }
                }
                "max_history_items" => {
                    if let Ok(n) = v.parse() {
                        settings.max_history_items = n;
                    }
                }
                "global_shortcut" => settings.global_shortcut = v,
                "popup_shortcut" => settings.popup_shortcut = v,
                "private_shortcut" => settings.private_shortcut = v,
                "pause_shortcut" => settings.pause_shortcut = v,
                "launch_on_startup" => settings.launch_on_startup = v == "true",
                "start_minimized" => settings.start_minimized = v == "true",
                "run_in_background" => settings.run_in_background = v == "true",
                "show_notifications" => settings.show_notifications = v == "true",
                "poll_interval_ms" => {
                    if let Ok(n) = v.parse() {
                        settings.poll_interval_ms = n;
                    }
                }
                _ => {}
            }
        }
        Ok(settings)
    }

    pub fn save_settings(&self, s: &UserSettings) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        let pairs = [
            ("theme", s.theme.as_str().to_string()),
            ("accent_color", s.accent_color.as_str().to_string()),
            ("layout_density", s.layout_density.as_str().to_string()),
            ("card_size", s.card_size.as_str().to_string()),
            ("view_mode", s.view_mode.as_str().to_string()),
            ("private_mode", s.private_mode.to_string()),
            ("monitoring_paused", s.monitoring_paused.to_string()),
            (
                "sensitive_handling",
                s.sensitive_handling.as_str().to_string(),
            ),
            (
                "duplicate_handling",
                s.duplicate_handling.as_str().to_string(),
            ),
            ("retention_days", s.retention_days.to_string()),
            ("max_image_storage_mb", s.max_image_storage_mb.to_string()),
            ("max_history_items", s.max_history_items.to_string()),
            ("global_shortcut", s.global_shortcut.clone()),
            ("popup_shortcut", s.popup_shortcut.clone()),
            ("private_shortcut", s.private_shortcut.clone()),
            ("pause_shortcut", s.pause_shortcut.clone()),
            ("launch_on_startup", s.launch_on_startup.to_string()),
            ("start_minimized", s.start_minimized.to_string()),
            ("run_in_background", s.run_in_background.to_string()),
            ("show_notifications", s.show_notifications.to_string()),
            ("poll_interval_ms", s.poll_interval_ms.to_string()),
        ];

        for (k, v) in pairs {
            conn.execute(
                "INSERT OR REPLACE INTO user_settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
                params![k, v, now],
            )?;
        }
        Ok(())
    }

    pub fn list_exclusions(&self) -> Result<Vec<AppExclusion>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt = conn
            .prepare("SELECT id, app_name, created_at FROM app_exclusions ORDER BY app_name ASC")?;
        let rows = stmt.query_map([], |r| {
            let created_str: String = r.get(2)?;
            Ok(AppExclusion {
                id: r.get(0)?,
                app_name: r.get(1)?,
                created_at: Self::parse_dt(&created_str),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub fn add_exclusion(&self, app_name: &str) -> Result<(), StorageError> {
        let trimmed = app_name.trim().to_lowercase();
        if trimmed.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "INSERT OR IGNORE INTO app_exclusions (app_name, created_at) VALUES (?1, ?2)",
            params![trimmed, Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn remove_exclusion(&self, id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute("DELETE FROM app_exclusions WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_stats(&self) -> Result<HistoryStats, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let cutoff_24h = (Utc::now() - Duration::hours(24)).to_rfc3339();
        let (total, text_c, url_c, file_c, pinned, fav, img_c, recent_24h): (
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
        ) = conn.query_row(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN content_type = 'text' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN content_type = 'url' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN content_type = 'file' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN is_pinned = 1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN is_favorite = 1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN content_type = 'image' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN updated_at >= ?1 THEN 1 ELSE 0 END), 0)
             FROM clipboard_entries",
            params![cutoff_24h],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )?;

        let image_storage_bytes: i64 = conn.query_row(
            "SELECT COALESCE(SUM(byte_size), 0) FROM image_assets",
            [],
            |r| r.get(0),
        )?;

        Ok(HistoryStats {
            total_entries: total as usize,
            text_count: text_c as usize,
            url_count: url_c as usize,
            file_count: file_c as usize,
            pinned_count: pinned as usize,
            favorite_count: fav as usize,
            image_count: img_c as usize,
            image_storage_bytes: image_storage_bytes as u64,
            recent_24h_count: recent_24h as usize,
        })
    }

    fn make_preview(text: &str, max_chars: usize) -> String {
        let normalized: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if normalized.chars().count() <= max_chars {
            normalized
        } else {
            let truncated: String = normalized.chars().take(max_chars).collect();
            format!("{}…", truncated)
        }
    }

    fn build_fts_query(raw: &str) -> String {
        let tokens: Vec<String> = raw
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(|t| {
                let escaped = t.replace('"', "\"\"");
                format!("\"{}\"*", escaped)
            })
            .collect();
        if tokens.is_empty() {
            "\"\"".to_string()
        } else {
            tokens.join(" AND ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db() -> (Database, std::path::PathBuf) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("clipcraft_test_{}", nanos));
        let store = ImageStore::new(&dir).unwrap();
        let db = Database::open(&dir.join("clipcraft.db"), store).unwrap();
        (db, dir)
    }

    #[test]
    fn test_insert_search_pin_favorite_delete() {
        let (db, dir) = temp_db();

        let id1 = db
            .insert_text_entry(
                ContentType::Text,
                "Hello Rust clipboard world",
                "text/plain",
                Some("terminal"),
            )
            .unwrap();
        let id2 = db
            .insert_text_entry(
                ContentType::Url,
                "https://fedoraproject.org",
                "text/plain",
                Some("firefox"),
            )
            .unwrap();

        let all = db.query_entries(&SearchQuery::default()).unwrap();
        assert_eq!(all.len(), 2);

        let fts = db
            .query_entries(&SearchQuery {
                text: "fedora".to_string(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(fts.len(), 1);
        assert_eq!(fts[0].id, id2);

        assert!(db.toggle_pin(id1).unwrap());
        assert!(db.toggle_favorite(id2).unwrap());

        let pinned = db
            .query_entries(&SearchQuery {
                only_pinned: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(pinned.len(), 1);
        assert_eq!(pinned[0].id, id1);

        db.delete_entry(id1).unwrap();
        let remaining = db.query_entries(&SearchQuery::default()).unwrap();
        assert_eq!(remaining.len(), 1);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_image_dedup_and_cleanup() {
        let (db, dir) = temp_db();
        let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([169, 197, 255, 255]));
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        let bytes = buf.into_inner();

        let e1 = db
            .insert_image_entry(&bytes, "image/png", Some("gnome-screenshot"))
            .unwrap();
        let e2 = db
            .insert_image_entry(&bytes, "image/png", Some("flameshot"))
            .unwrap();
        assert_eq!(e1, e2);

        let entry = db.get_entry(e1).unwrap().unwrap();
        let meta = entry.image.unwrap();
        assert_eq!(meta.width, 16);
        assert_eq!(meta.height, 16);
        assert!(std::path::Path::new(&meta.original_path).exists());
        assert!(std::path::Path::new(&meta.thumbnail_path).exists());

        db.clear_images(false).unwrap();
        assert!(db.get_entry(e1).unwrap().is_none());
        assert!(!std::path::Path::new(&meta.original_path).exists());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_folders_tags_snippets_and_duplicate_modes() {
        let (db, dir) = temp_db();
        let fid = db.create_folder("Work", "#A9C5FF").unwrap();
        let tid = db.create_tag("important", "#A6DDB5").unwrap();
        let eid = db
            .insert_text_entry(ContentType::Text, "Clip inside folder", "text/plain", None)
            .unwrap();
        db.assign_entry_folder(eid, Some(fid)).unwrap();
        db.add_tag_to_entry(eid, tid).unwrap();

        let by_folder = db
            .query_entries(&SearchQuery {
                folder_id: Some(fid),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(by_folder.len(), 1);
        assert_eq!(by_folder[0].tags.len(), 1);

        // Deleting folder must NOT delete clipboard entry
        db.delete_folder(fid).unwrap();
        let still_exists = db.get_entry(eid).unwrap();
        assert!(still_exists.is_some());
        assert!(still_exists.unwrap().folder_id.is_none());

        // Duplicate ignore vs keep
        let dup_ignored = db
            .insert_text_entry_with_options(
                ContentType::Text,
                "Clip inside folder",
                "text/plain",
                None,
                DuplicateHandling::Ignore,
                false,
            )
            .unwrap();
        assert!(dup_ignored.is_none());

        let sid = db
            .create_snippet("Greeting", "Hello team!", None, &["email".to_string()])
            .unwrap();
        assert_eq!(db.list_snippets(None).unwrap().len(), 1);
        db.delete_snippet(sid).unwrap();
        assert_eq!(db.list_snippets(None).unwrap().len(), 0);

        let _ = std::fs::remove_dir_all(dir);
    }
}
