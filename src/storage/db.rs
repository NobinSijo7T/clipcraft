use crate::models::{
    AccentColor, AppExclusion, AutomationRule, CardSize, ClipboardEntry, ContentType,
    ContentTypeSlice, DailyActivityPoint, DateFilter, DuplicateHandling, Folder, HistoryStats,
    ImageMetadata, LayoutDensity, PasteKit, PasteKitItem, RuleActionKind, RuleConditionKind,
    SearchQuery, SensitiveHandling, Snippet, SortOrder, SourceAppStat, StatisticsDashboardData,
    StatsRange, StorageBreakdown, Tag, ThemeMode, UserSettings, VersionGroup, VersionGroupSummary,
    ViewMode, Workspace, WorkspaceDeleteAction,
};
use crate::storage::image_store::{ImageStore, ImageStoreError};
use crate::storage::migrations::{run_migrations, MigrationError};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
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
    db_path: PathBuf,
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
            db_path: db_path.to_path_buf(),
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

        let expires_str: Option<String> = row.get("expires_at").unwrap_or(None);

        Ok(ClipboardEntry {
            id: row.get("id")?,
            content_type: ContentType::from_str(&content_type_str),
            text_content: row.get("text_content")?,
            preview_text: row.get("preview_text")?,
            content_hash: row.get("content_hash")?,
            category_id: row.get("category_id")?,
            workspace_id: row.get::<_, i64>("workspace_id").unwrap_or(1),
            folder_id: row.get("folder_id")?,
            version_group_id: row.get("version_group_id").unwrap_or(None),
            tags: Vec::new(),
            source_app: row.get("source_app")?,
            is_pinned: row.get::<_, i64>("is_pinned")? != 0,
            is_favorite: row.get::<_, i64>("is_favorite")? != 0,
            access_count: row.get::<_, i64>("access_count").unwrap_or(0) as u64,
            is_sensitive: row.get::<_, i64>("is_sensitive").unwrap_or(0) != 0,
            expires_at: expires_str.as_deref().map(Self::parse_dt),
            created_at: Self::parse_dt(&created_str),
            updated_at: Self::parse_dt(&updated_str),
            byte_size: row.get::<_, i64>("byte_size")? as u64,
            mime_type: row.get("mime_type")?,
            image,
        })
    }

    #[cfg(test)]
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
            1,
        )?
        .ok_or_else(|| StorageError::Custom("Duplicate entry ignored".to_string()))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_text_entry_with_options(
        &self,
        content_type: ContentType,
        text: &str,
        mime_type: &str,
        source_app: Option<&str>,
        duplicate_handling: DuplicateHandling,
        is_sensitive: bool,
        workspace_id: i64,
    ) -> Result<Option<i64>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let hash = Self::hash_text(text);
        let now = Utc::now().to_rfc3339();
        let preview = Self::make_preview(text, 240);
        let byte_size = text.len() as i64;

        if duplicate_handling != DuplicateHandling::KeepBoth {
            // Verify both hash AND exact text_content within workspace to prevent hash collision bugs
            let existing_id: Option<i64> = conn
                .query_row(
                    "SELECT id FROM clipboard_entries
                     WHERE content_hash = ?1 AND content_type = ?2 AND text_content = ?3 AND workspace_id = ?4
                     LIMIT 1",
                    params![hash, content_type.as_str(), text, workspace_id],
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
                content_type, text_content, preview_text, content_hash, category_id, workspace_id,
                source_app, is_pinned, is_favorite, is_sensitive, created_at, updated_at, byte_size, mime_type
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, ?8, ?9, ?9, ?10, ?11)",
            params![
                content_type.as_str(),
                text,
                preview,
                hash,
                category_id,
                workspace_id,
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
        workspace_id: i64,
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
                "SELECT id FROM clipboard_entries WHERE image_id = ?1 AND workspace_id = ?2 LIMIT 1",
                params![image_id, workspace_id],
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
                content_type, text_content, preview_text, content_hash, category_id, workspace_id,
                source_app, is_pinned, is_favorite, created_at, updated_at, byte_size, mime_type, image_id
            ) VALUES ('image', NULL, ?1, ?2, 3, ?3, ?4, 0, 0, ?5, ?5, ?6, ?7, ?8)",
            params![
                preview,
                saved.sha256_hash,
                workspace_id,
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
                    e.category_id, e.workspace_id, e.folder_id, e.version_group_id, e.source_app, e.is_pinned, e.is_favorite,
                    e.access_count, e.is_sensitive, e.expires_at, e.created_at, e.updated_at, e.byte_size, e.mime_type,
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

        if let Some(ws_id) = query.workspace_id {
            conditions.push("e.workspace_id = ?".to_string());
            bind_values.push(rusqlite::types::Value::Integer(ws_id));
        }

        if let Some(folder_id) = query.folder_id {
            conditions.push("e.folder_id = ?".to_string());
            bind_values.push(rusqlite::types::Value::Integer(folder_id));
        }

        if let Some(vg_id) = query.version_group_id {
            conditions.push("e.version_group_id = ?".to_string());
            bind_values.push(rusqlite::types::Value::Integer(vg_id));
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

    pub fn semantic_text(&self, id: i64) -> Result<Option<(String, String)>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        Ok(conn.query_row(
            "SELECT content_hash, text_content FROM clipboard_entries
             WHERE id = ?1 AND content_type IN ('text','url') AND is_sensitive = 0 AND text_content IS NOT NULL",
            [id], |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?)
    }

    pub fn save_semantic_embedding(
        &self,
        id: i64,
        hash: &str,
        model_id: &str,
        version: &str,
        vector: &[f32],
    ) -> Result<(), StorageError> {
        if vector.len() != 384 || vector.iter().any(|v| !v.is_finite()) {
            return Err(StorageError::Custom(
                "Invalid semantic embedding dimensions or values".into(),
            ));
        }
        let mut bytes = Vec::with_capacity(384 * 4);
        for value in vector {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO semantic_embeddings(entry_id, content_hash, model_id, model_version, dimensions, vector, updated_at)
             SELECT ?1, ?2, ?3, ?4, 384, ?5, datetime('now') WHERE EXISTS (
               SELECT 1 FROM clipboard_entries e WHERE e.id=?1 AND e.content_hash=?2 AND e.is_sensitive=0 AND e.content_type IN ('text','url')
                 AND NOT EXISTS (SELECT 1 FROM app_exclusions x WHERE instr(lower(COALESCE(e.source_app,'')), lower(x.app_name)) > 0))
             ON CONFLICT(entry_id) DO UPDATE SET content_hash=excluded.content_hash, model_id=excluded.model_id,
               model_version=excluded.model_version, dimensions=excluded.dimensions, vector=excluded.vector, updated_at=excluded.updated_at",
            params![id, hash, model_id, version, bytes],
        )?;
        Ok(())
    }

    pub fn pending_semantic_ids(
        &self,
        limit: usize,
        model_id: &str,
        version: &str,
    ) -> Result<Vec<i64>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT e.id FROM clipboard_entries e LEFT JOIN semantic_embeddings s ON s.entry_id=e.id
             WHERE e.content_type IN ('text','url') AND e.is_sensitive=0 AND e.text_content IS NOT NULL
               AND NOT EXISTS (SELECT 1 FROM app_exclusions x WHERE lower(COALESCE(e.source_app,'')) LIKE '%' || lower(x.app_name) || '%')
               AND (s.entry_id IS NULL OR s.dimensions != 384 OR length(s.vector) != 1536
                    OR s.content_hash != e.content_hash OR s.model_id != ?1 OR s.model_version != ?2)
             ORDER BY e.id DESC LIMIT ?3")?;
        let rows = stmt.query_map(params![model_id, version, limit as i64], |r| r.get(0))?;
        let ids = rows.collect::<Result<Vec<i64>, _>>()?;
        Ok(ids)
    }

    pub fn semantic_vectors(
        &self,
        ids: &[i64],
        model_id: &str,
        version: &str,
    ) -> Result<Vec<(i64, Vec<f32>)>, StorageError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let placeholders = std::iter::repeat_n("?", ids.len())
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT s.entry_id, s.vector FROM semantic_embeddings s JOIN clipboard_entries e ON e.id=s.entry_id
             WHERE s.model_id=?1 AND s.model_version=?2 AND s.dimensions=384 AND s.content_hash=e.content_hash
               AND e.is_sensitive=0 AND e.content_type IN ('text','url') AND s.entry_id IN ({placeholders})");
        let mut stmt = conn.prepare(&sql)?;
        let mut values = vec![
            rusqlite::types::Value::Text(model_id.to_string()),
            rusqlite::types::Value::Text(version.to_string()),
        ];
        values.extend(ids.iter().copied().map(rusqlite::types::Value::Integer));
        let rows = stmt.query_map(rusqlite::params_from_iter(values), |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?))
        })?;
        let mut result = Vec::new();
        for row in rows {
            let (id, bytes) = row?;
            if bytes.len() != 1536 {
                continue;
            }
            let (words, remainder) = bytes.as_chunks::<4>();
            debug_assert!(remainder.is_empty());
            let vector: Vec<f32> = words.iter().map(|word| f32::from_le_bytes(*word)).collect();
            if vector.len() == 384 && vector.iter().all(|v| v.is_finite()) {
                result.push((id, vector));
            }
        }
        Ok(result)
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
                          e.category_id, e.workspace_id, e.folder_id, e.version_group_id, e.source_app, e.is_pinned, e.is_favorite,
                          e.access_count, e.is_sensitive, e.expires_at, e.created_at, e.updated_at, e.byte_size, e.mime_type,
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
            let slice = std::slice::from_mut(e);
            Self::populate_tags_for_entries(&conn, slice)?;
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

    pub fn set_sensitive(&self, id: i64, sensitive: bool) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE clipboard_entries SET is_sensitive = ?1 WHERE id = ?2",
            params![if sensitive { 1 } else { 0 }, id],
        )?;
        if sensitive {
            tx.execute("DELETE FROM semantic_embeddings WHERE entry_id=?1", [id])?;
        }
        tx.commit()?;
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

    pub fn set_entry_expiry(
        &self,
        entry_id: i64,
        expires_at: Option<DateTime<Utc>>,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let exp_str = expires_at.map(|d| d.to_rfc3339());
        conn.execute(
            "UPDATE clipboard_entries SET expires_at = ?1 WHERE id = ?2",
            params![exp_str, entry_id],
        )?;
        Ok(())
    }

    pub fn purge_expired_entries(&self) -> Result<usize, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        let deleted = conn.execute(
            "DELETE FROM clipboard_entries
             WHERE expires_at IS NOT NULL AND datetime(expires_at) <= datetime(?1)",
            params![now],
        )?;
        if deleted > 0 {
            Self::prune_orphan_images(&conn, &self.image_store)?;
        }
        Ok(deleted)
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

        let now = Utc::now().to_rfc3339();
        deleted += conn.execute(
            "DELETE FROM clipboard_entries
             WHERE expires_at IS NOT NULL AND datetime(expires_at) <= datetime(?1)",
            params![now],
        )?;

        // Enforce per-workspace custom retention policies first
        let mut ws_stmt = conn.prepare(
            "SELECT id, retention_days FROM workspaces WHERE retention_days IS NOT NULL AND retention_days > 0",
        )?;
        let custom_wss: Vec<(i64, i64)> = ws_stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(ws_stmt);

        for (ws_id, days) in custom_wss {
            let ws_cutoff = (Utc::now() - Duration::days(days)).to_rfc3339();
            deleted += conn.execute(
                "DELETE FROM clipboard_entries WHERE id IN (
                    SELECT id FROM clipboard_entries
                    WHERE workspace_id = ?1 AND is_pinned = 0 AND is_favorite = 0 AND datetime(updated_at) < datetime(?2)
                    LIMIT 250
                )",
                params![ws_id, ws_cutoff],
            )?;
        }

        if retention_days > 0 {
            // AUD-023: clamp retention_days to avoid i64 overflow (100 years max)
            let cutoff =
                (Utc::now() - Duration::days((retention_days as i64).min(36500))).to_rfc3339();
            deleted += conn.execute(
                "DELETE FROM clipboard_entries WHERE id IN (
                    SELECT e.id FROM clipboard_entries e
                    LEFT JOIN workspaces w ON w.id = e.workspace_id
                    WHERE e.is_pinned = 0 AND e.is_favorite = 0
                      AND (w.retention_days IS NULL OR w.retention_days <= 0)
                      AND datetime(e.updated_at) < datetime(?1)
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

        // AUD-023: saturating_mul to prevent u64 overflow
        let max_bytes = max_image_storage_mb
            .saturating_mul(1024)
            .saturating_mul(1024);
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
    pub fn list_snippets(
        &self,
        folder_id: Option<i64>,
        workspace_id: Option<i64>,
    ) -> Result<Vec<Snippet>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut clauses = Vec::new();
        let mut bind: Vec<rusqlite::types::Value> = Vec::new();
        if let Some(fid) = folder_id {
            bind.push(rusqlite::types::Value::Integer(fid));
            clauses.push(format!("folder_id = ?{}", bind.len()));
        }
        if let Some(wid) = workspace_id {
            bind.push(rusqlite::types::Value::Integer(wid));
            clauses.push(format!("workspace_id = ?{}", bind.len()));
        }
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", clauses.join(" AND "))
        };
        let sql = format!(
            "SELECT id, name, content, workspace_id, abbreviation, folder_id, tags_csv, created_at, updated_at
             FROM snippets{} ORDER BY updated_at DESC",
            where_sql
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind), |r| {
            let tags_csv: String = r.get(6)?;
            let created_s: String = r.get(7)?;
            let updated_s: String = r.get(8)?;
            Ok(Snippet {
                id: r.get(0)?,
                name: r.get(1)?,
                content: r.get(2)?,
                workspace_id: r.get(3)?,
                abbreviation: r.get(4)?,
                folder_id: r.get(5)?,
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
        workspace_id: i64,
        abbreviation: &str,
    ) -> Result<i64, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        let tags_csv = tags.join(", ");
        conn.execute(
            "INSERT INTO snippets (name, content, workspace_id, abbreviation, folder_id, tags_csv, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                name.trim(),
                content,
                workspace_id,
                abbreviation.trim(),
                folder_id,
                tags_csv,
                now
            ],
        )?;
        Ok(conn.last_insert_rowid())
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
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        let tags_csv = tags.join(", ");
        conn.execute(
            "UPDATE snippets SET name = ?1, content = ?2, folder_id = ?3, tags_csv = ?4, workspace_id = ?5, abbreviation = ?6, updated_at = ?7 WHERE id = ?8",
            params![
                name.trim(),
                content,
                folder_id,
                tags_csv,
                workspace_id,
                abbreviation.trim(),
                now,
                id
            ],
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
                "automatic_update_checks_enabled" => {
                    settings.automatic_update_checks_enabled = v == "true"
                }
                "poll_interval_ms" => {
                    if let Ok(n) = v.parse() {
                        settings.poll_interval_ms = n;
                    }
                }
                "active_workspace_id" => {
                    if let Ok(n) = v.parse() {
                        settings.active_workspace_id = n;
                    }
                }
                "palette_shortcut" => settings.palette_shortcut = v,
                "paste_guard_enabled" => settings.paste_guard_enabled = v == "true",
                "onboarding_completed" => settings.onboarding_completed = v == "true",
                "version_how_it_works_dismissed" => {
                    settings.version_how_it_works_dismissed = v == "true"
                }
                "update_last_checked_at" => {
                    settings.update_last_checked_at = (!v.is_empty()).then_some(v)
                }
                "update_latest_version" => {
                    settings.update_latest_version = (!v.is_empty()).then_some(v)
                }
                "update_latest_title" => {
                    settings.update_latest_title = (!v.is_empty()).then_some(v)
                }
                "update_latest_notes" => {
                    settings.update_latest_notes = (!v.is_empty()).then_some(v)
                }
                "update_latest_published_at" => {
                    settings.update_latest_published_at = (!v.is_empty()).then_some(v)
                }
                "update_notified_version" => {
                    settings.update_notified_version = (!v.is_empty()).then_some(v)
                }
                "update_dismissed_version" => {
                    settings.update_dismissed_version = (!v.is_empty()).then_some(v)
                }
                "update_rpm_asset_name" => {
                    settings.update_rpm_asset_name = (!v.is_empty()).then_some(v)
                }
                "update_deb_asset_name" => {
                    settings.update_deb_asset_name = (!v.is_empty()).then_some(v)
                }
                "update_checksums_asset_name" => {
                    settings.update_checksums_asset_name = (!v.is_empty()).then_some(v)
                }
                "update_checksums_signature_asset_name" => {
                    settings.update_checksums_signature_asset_name = (!v.is_empty()).then_some(v)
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
            (
                "automatic_update_checks_enabled",
                s.automatic_update_checks_enabled.to_string(),
            ),
            ("poll_interval_ms", s.poll_interval_ms.to_string()),
            ("active_workspace_id", s.active_workspace_id.to_string()),
            ("palette_shortcut", s.palette_shortcut.clone()),
            ("paste_guard_enabled", s.paste_guard_enabled.to_string()),
            ("onboarding_completed", s.onboarding_completed.to_string()),
            (
                "version_how_it_works_dismissed",
                s.version_how_it_works_dismissed.to_string(),
            ),
            (
                "update_last_checked_at",
                s.update_last_checked_at.clone().unwrap_or_default(),
            ),
            (
                "update_latest_version",
                s.update_latest_version.clone().unwrap_or_default(),
            ),
            (
                "update_latest_title",
                s.update_latest_title.clone().unwrap_or_default(),
            ),
            (
                "update_latest_notes",
                s.update_latest_notes.clone().unwrap_or_default(),
            ),
            (
                "update_latest_published_at",
                s.update_latest_published_at.clone().unwrap_or_default(),
            ),
            (
                "update_notified_version",
                s.update_notified_version.clone().unwrap_or_default(),
            ),
            (
                "update_dismissed_version",
                s.update_dismissed_version.clone().unwrap_or_default(),
            ),
            (
                "update_rpm_asset_name",
                s.update_rpm_asset_name.clone().unwrap_or_default(),
            ),
            (
                "update_deb_asset_name",
                s.update_deb_asset_name.clone().unwrap_or_default(),
            ),
            (
                "update_checksums_asset_name",
                s.update_checksums_asset_name.clone().unwrap_or_default(),
            ),
            (
                "update_checksums_signature_asset_name",
                s.update_checksums_signature_asset_name
                    .clone()
                    .unwrap_or_default(),
            ),
        ];

        for (k, v) in pairs {
            conn.execute(
                "INSERT OR REPLACE INTO user_settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
                params![k, v, now],
            )?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_update_cache(
        &self,
        last_checked_at: &str,
        latest_version: &str,
        latest_title: &str,
        latest_notes: &str,
        latest_published_at: &str,
        notified_version: Option<&str>,
        rpm_asset_name: Option<&str>,
        deb_asset_name: Option<&str>,
        checksums_asset_name: Option<&str>,
        checksums_signature_asset_name: Option<&str>,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        let values = [
            ("update_last_checked_at", last_checked_at),
            ("update_latest_version", latest_version),
            ("update_latest_title", latest_title),
            ("update_latest_notes", latest_notes),
            ("update_latest_published_at", latest_published_at),
            ("update_notified_version", notified_version.unwrap_or("")),
            ("update_rpm_asset_name", rpm_asset_name.unwrap_or("")),
            ("update_deb_asset_name", deb_asset_name.unwrap_or("")),
            (
                "update_checksums_asset_name",
                checksums_asset_name.unwrap_or(""),
            ),
            (
                "update_checksums_signature_asset_name",
                checksums_signature_asset_name.unwrap_or(""),
            ),
        ];

        for (key, value) in values {
            conn.execute(
                "INSERT OR REPLACE INTO user_settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
                params![key, value, now],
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
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO app_exclusions (app_name, created_at) VALUES (?1, ?2)",
            params![trimmed, Utc::now().to_rfc3339()],
        )?;
        tx.execute(
            "DELETE FROM semantic_embeddings WHERE entry_id IN (
            SELECT id FROM clipboard_entries WHERE instr(lower(COALESCE(source_app,'')), ?1) > 0
        )",
            [&trimmed],
        )?;
        tx.commit()?;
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

    // --- Workspaces ---

    pub fn list_workspaces(&self, include_archived: bool) -> Result<Vec<Workspace>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let sql = if include_archived {
            "SELECT id, name, color, is_default, is_temporary, is_archived, retention_days, created_at, updated_at
             FROM workspaces ORDER BY is_default DESC, is_archived ASC, name ASC"
        } else {
            "SELECT id, name, color, is_default, is_temporary, is_archived, retention_days, created_at, updated_at
             FROM workspaces WHERE is_archived = 0 ORDER BY is_default DESC, name ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| {
            let created_s: String = r.get(7)?;
            let updated_s: String = r.get(8)?;
            Ok(Workspace {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                is_default: r.get::<_, i64>(3)? != 0,
                is_temporary: r.get::<_, i64>(4)? != 0,
                is_archived: r.get::<_, i64>(5)? != 0,
                retention_days: r.get::<_, Option<i64>>(6)?.map(|d| d as u32),
                created_at: Self::parse_dt(&created_s),
                updated_at: Self::parse_dt(&updated_s),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub fn create_workspace(
        &self,
        name: &str,
        color: &str,
        is_temporary: bool,
        retention_days: Option<u32>,
    ) -> Result<i64, StorageError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Custom(
                "Workspace name cannot be empty".into(),
            ));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO workspaces (name, color, is_default, is_temporary, is_archived, retention_days, created_at, updated_at)
             VALUES (?1, ?2, 0, ?3, 0, ?4, ?5, ?5)",
            params![
                trimmed,
                color,
                if is_temporary { 1 } else { 0 },
                retention_days.map(|d| d as i64),
                now
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn rename_workspace(&self, id: i64, new_name: &str) -> Result<(), StorageError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Custom(
                "Workspace name cannot be empty".into(),
            ));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "UPDATE workspaces SET name = ?1, updated_at = ?2 WHERE id = ?3",
            params![trimmed, Utc::now().to_rfc3339(), id],
        )?;
        Ok(())
    }

    pub fn archive_workspace(&self, id: i64, archived: bool) -> Result<(), StorageError> {
        if id == 1 && archived {
            return Err(StorageError::Custom(
                "Cannot archive the Default workspace".into(),
            ));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "UPDATE workspaces SET is_archived = ?1, updated_at = ?2 WHERE id = ?3",
            params![if archived { 1 } else { 0 }, Utc::now().to_rfc3339(), id],
        )?;
        Ok(())
    }

    pub fn delete_workspace(
        &self,
        id: i64,
        action: WorkspaceDeleteAction,
    ) -> Result<(), StorageError> {
        if id == 1 {
            return Err(StorageError::Custom(
                "Cannot delete the Default workspace".into(),
            ));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        match action {
            WorkspaceDeleteAction::ArchiveWorkspace => {
                conn.execute(
                    "UPDATE workspaces SET is_archived = 1, updated_at = ?1 WHERE id = ?2",
                    params![Utc::now().to_rfc3339(), id],
                )?;
            }
            WorkspaceDeleteAction::MoveToDefault => {
                conn.execute(
                    "UPDATE clipboard_entries SET workspace_id = 1 WHERE workspace_id = ?1",
                    params![id],
                )?;
                conn.execute(
                    "UPDATE snippets SET workspace_id = 1 WHERE workspace_id = ?1",
                    params![id],
                )?;
                conn.execute(
                    "UPDATE tags SET workspace_id = 1 WHERE workspace_id = ?1",
                    params![id],
                )?;
                conn.execute("DELETE FROM workspaces WHERE id = ?1", params![id])?;
            }
            WorkspaceDeleteAction::DeleteEntries => {
                conn.execute(
                    "DELETE FROM clipboard_entries WHERE workspace_id = ?1",
                    params![id],
                )?;
                conn.execute("DELETE FROM snippets WHERE workspace_id = ?1", params![id])?;
                conn.execute(
                    "UPDATE tags SET workspace_id = 1 WHERE workspace_id = ?1",
                    params![id],
                )?;
                Self::prune_orphan_images(&conn, &self.image_store)?;
                conn.execute("DELETE FROM workspaces WHERE id = ?1", params![id])?;
            }
        }
        Ok(())
    }

    pub fn assign_entry_workspace(
        &self,
        entry_id: i64,
        workspace_id: i64,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "UPDATE clipboard_entries SET workspace_id = ?1 WHERE id = ?2",
            params![workspace_id, entry_id],
        )?;
        Ok(())
    }

    // --- Paste Kits ---

    pub fn list_paste_kits(
        &self,
        workspace_id: Option<i64>,
    ) -> Result<Vec<PasteKit>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let (sql, bind): (&str, Vec<rusqlite::types::Value>) = match workspace_id {
            Some(ws) => (
                "SELECT k.id, k.name, k.description, k.workspace_id, k.tags_csv, k.created_at, k.updated_at,
                        (SELECT COUNT(*) FROM paste_kit_items i WHERE i.kit_id = k.id) AS item_count
                 FROM paste_kits k WHERE k.workspace_id = ?1 ORDER BY k.updated_at DESC",
                vec![rusqlite::types::Value::Integer(ws)],
            ),
            None => (
                "SELECT k.id, k.name, k.description, k.workspace_id, k.tags_csv, k.created_at, k.updated_at,
                        (SELECT COUNT(*) FROM paste_kit_items i WHERE i.kit_id = k.id) AS item_count
                 FROM paste_kits k ORDER BY k.updated_at DESC",
                Vec::new(),
            ),
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind), |r| {
            let tags_csv: String = r.get(4)?;
            let created_s: String = r.get(5)?;
            let updated_s: String = r.get(6)?;
            Ok(PasteKit {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                workspace_id: r.get(3)?,
                tags: tags_csv
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect(),
                item_count: r.get::<_, i64>(7)? as usize,
                created_at: Self::parse_dt(&created_s),
                updated_at: Self::parse_dt(&updated_s),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub fn get_paste_kit_items(&self, kit_id: i64) -> Result<Vec<PasteKitItem>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, kit_id, position, title, content, source_entry_id, created_at
             FROM paste_kit_items WHERE kit_id = ?1 ORDER BY position ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![kit_id], |r| {
            let created_s: String = r.get(6)?;
            Ok(PasteKitItem {
                id: r.get(0)?,
                kit_id: r.get(1)?,
                position: r.get(2)?,
                title: r.get(3)?,
                content: r.get(4)?,
                source_entry_id: r.get(5)?,
                created_at: Self::parse_dt(&created_s),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub fn create_paste_kit(
        &self,
        name: &str,
        description: &str,
        workspace_id: i64,
        tags: &[String],
    ) -> Result<i64, StorageError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Custom(
                "Paste Kit name cannot be empty".into(),
            ));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO paste_kits (name, description, workspace_id, tags_csv, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![trimmed, description.trim(), workspace_id, tags.join(", "), now],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_paste_kit(
        &self,
        kit_id: i64,
        name: &str,
        description: &str,
        tags: &[String],
    ) -> Result<(), StorageError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Custom("Sequence name cannot be empty".into()));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE paste_kits
             SET name = ?1, description = ?2, tags_csv = ?3, updated_at = ?4
             WHERE id = ?5",
            params![trimmed, description.trim(), tags.join(", "), now, kit_id],
        )?;
        Ok(())
    }

    pub fn duplicate_paste_kit(&self, kit_id: i64) -> Result<i64, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let (name, desc, ws_id, tags_csv): (String, String, i64, String) = conn.query_row(
            "SELECT name, description, workspace_id, tags_csv FROM paste_kits WHERE id = ?1",
            params![kit_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO paste_kits (name, description, workspace_id, tags_csv, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![format!("{} (Copy)", name), desc, ws_id, tags_csv, now],
        )?;
        let new_kit_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO paste_kit_items (kit_id, position, title, content, source_entry_id, created_at)
             SELECT ?1, position, title, content, source_entry_id, ?2
             FROM paste_kit_items WHERE kit_id = ?3 ORDER BY position ASC",
            params![new_kit_id, now, kit_id],
        )?;
        Ok(new_kit_id)
    }

    pub fn delete_paste_kit(&self, kit_id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute("DELETE FROM paste_kits WHERE id = ?1", params![kit_id])?;
        Ok(())
    }

    pub fn add_paste_kit_item(
        &self,
        kit_id: i64,
        title: &str,
        content: &str,
        source_entry_id: Option<i64>,
    ) -> Result<i64, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let max_pos: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(position), 0) FROM paste_kit_items WHERE kit_id = ?1",
                params![kit_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO paste_kit_items (kit_id, position, title, content, source_entry_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![kit_id, max_pos + 1, title.trim(), content, source_entry_id, now],
        )?;
        let item_id = conn.last_insert_rowid();
        conn.execute(
            "UPDATE paste_kits SET updated_at = ?1 WHERE id = ?2",
            params![now, kit_id],
        )?;
        Ok(item_id)
    }

    pub fn update_paste_kit_item(
        &self,
        item_id: i64,
        title: &str,
        content: &str,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "UPDATE paste_kit_items SET title = ?1, content = ?2 WHERE id = ?3",
            params![title.trim(), content, item_id],
        )?;
        Ok(())
    }

    pub fn move_paste_kit_item(
        &self,
        kit_id: i64,
        item_id: i64,
        move_up: bool,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let cur_pos: i64 = conn.query_row(
            "SELECT position FROM paste_kit_items WHERE id = ?1 AND kit_id = ?2",
            params![item_id, kit_id],
            |r| r.get(0),
        )?;
        let neighbor: Option<(i64, i64)> = if move_up {
            conn.query_row(
                "SELECT id, position FROM paste_kit_items
                 WHERE kit_id = ?1 AND position < ?2 ORDER BY position DESC LIMIT 1",
                params![kit_id, cur_pos],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
        } else {
            conn.query_row(
                "SELECT id, position FROM paste_kit_items
                 WHERE kit_id = ?1 AND position > ?2 ORDER BY position ASC LIMIT 1",
                params![kit_id, cur_pos],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
        };

        if let Some((other_id, other_pos)) = neighbor {
            conn.execute(
                "UPDATE paste_kit_items SET position = ?1 WHERE id = ?2",
                params![other_pos, item_id],
            )?;
            conn.execute(
                "UPDATE paste_kit_items SET position = ?1 WHERE id = ?2",
                params![cur_pos, other_id],
            )?;
        }
        Ok(())
    }

    pub fn delete_paste_kit_item(&self, item_id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "DELETE FROM paste_kit_items WHERE id = ?1",
            params![item_id],
        )?;
        Ok(())
    }

    // --- Version Groups & History ---

    /// Lists version groups with version counts, latest timestamp, and latest preview,
    /// sorted by most recently updated.
    pub fn list_version_group_summaries(
        &self,
        workspace_id: Option<i64>,
    ) -> Result<Vec<VersionGroupSummary>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let (sql, bind): (&str, Vec<rusqlite::types::Value>) = match workspace_id {
            Some(ws) => (
                "SELECT vg.id, vg.title, vg.workspace_id, vg.created_at,
                        COUNT(e.id) AS ver_count,
                        MAX(e.updated_at) AS latest_ts,
                        (SELECT e2.preview_text FROM clipboard_entries e2
                         WHERE e2.version_group_id = vg.id
                         ORDER BY e2.updated_at DESC, e2.id DESC LIMIT 1) AS latest_preview,
                        (SELECT e3.id FROM clipboard_entries e3
                         WHERE e3.version_group_id = vg.id
                         ORDER BY e3.updated_at DESC, e3.id DESC LIMIT 1) AS latest_entry_id
                 FROM version_groups vg
                 LEFT JOIN clipboard_entries e ON e.version_group_id = vg.id
                 WHERE vg.workspace_id = ?1
                 GROUP BY vg.id
                 ORDER BY COALESCE(MAX(e.updated_at), vg.created_at) DESC, vg.id DESC",
                vec![rusqlite::types::Value::Integer(ws)],
            ),
            None => (
                "SELECT vg.id, vg.title, vg.workspace_id, vg.created_at,
                        COUNT(e.id) AS ver_count,
                        MAX(e.updated_at) AS latest_ts,
                        (SELECT e2.preview_text FROM clipboard_entries e2
                         WHERE e2.version_group_id = vg.id
                         ORDER BY e2.updated_at DESC, e2.id DESC LIMIT 1) AS latest_preview,
                        (SELECT e3.id FROM clipboard_entries e3
                         WHERE e3.version_group_id = vg.id
                         ORDER BY e3.updated_at DESC, e3.id DESC LIMIT 1) AS latest_entry_id
                 FROM version_groups vg
                 LEFT JOIN clipboard_entries e ON e.version_group_id = vg.id
                 GROUP BY vg.id
                 ORDER BY COALESCE(MAX(e.updated_at), vg.created_at) DESC, vg.id DESC",
                Vec::new(),
            ),
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind), |r| {
            let created_s: String = r.get(3)?;
            let ver_count: i64 = r.get(4)?;
            let latest_ts_s: Option<String> = r.get(5)?;
            let latest_preview: Option<String> = r.get(6)?;
            let latest_entry_id: Option<i64> = r.get(7)?;
            Ok(VersionGroupSummary {
                group: VersionGroup {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    workspace_id: r.get(2)?,
                    created_at: Self::parse_dt(&created_s),
                },
                version_count: ver_count.max(0) as usize,
                latest_updated_at: latest_ts_s.map(|s| Self::parse_dt(&s)),
                latest_preview: latest_preview.unwrap_or_default(),
                latest_entry_id,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub fn rename_version_group(&self, group_id: i64, new_title: &str) -> Result<(), StorageError> {
        let trimmed = new_title.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Custom(
                "Group name cannot be empty".to_string(),
            ));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let updated = conn.execute(
            "UPDATE version_groups SET title = ?1 WHERE id = ?2",
            params![trimmed, group_id],
        )?;
        if updated == 0 {
            return Err(StorageError::Custom("Version group not found".to_string()));
        }
        Ok(())
    }

    pub fn add_entries_to_version_group(
        &self,
        group_id: i64,
        entry_ids: &[i64],
    ) -> Result<(), StorageError> {
        if entry_ids.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        for &eid in entry_ids {
            conn.execute(
                "UPDATE clipboard_entries SET version_group_id = ?1 WHERE id = ?2",
                params![group_id, eid],
            )?;
        }
        Ok(())
    }

    pub fn group_entries_into_version(
        &self,
        entry_ids: &[i64],
        title: &str,
        workspace_id: i64,
    ) -> Result<i64, StorageError> {
        if entry_ids.is_empty() {
            return Err(StorageError::Custom("No entries to group".into()));
        }
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut existing_gid: Option<i64> = None;
        for &eid in entry_ids {
            if let Ok(Some(gid)) = conn.query_row(
                "SELECT version_group_id FROM clipboard_entries WHERE id = ?1",
                params![eid],
                |r| r.get::<_, Option<i64>>(0),
            ) {
                existing_gid = Some(gid);
                break;
            }
        }

        let group_id = match existing_gid {
            Some(gid) => gid,
            None => {
                let clean_title = if title.trim().is_empty() {
                    "Version History"
                } else {
                    title.trim()
                };
                conn.execute(
                    "INSERT INTO version_groups (title, workspace_id, created_at) VALUES (?1, ?2, ?3)",
                    params![clean_title, workspace_id, Utc::now().to_rfc3339()],
                )?;
                conn.last_insert_rowid()
            }
        };

        for &eid in entry_ids {
            conn.execute(
                "UPDATE clipboard_entries SET version_group_id = ?1 WHERE id = ?2",
                params![group_id, eid],
            )?;
        }
        Ok(group_id)
    }

    pub fn ungroup_entry(&self, entry_id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let prev_gid: Option<i64> = conn
            .query_row(
                "SELECT version_group_id FROM clipboard_entries WHERE id = ?1",
                params![entry_id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();

        conn.execute(
            "UPDATE clipboard_entries SET version_group_id = NULL WHERE id = ?1",
            params![entry_id],
        )?;

        if let Some(gid) = prev_gid {
            let remaining: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM clipboard_entries WHERE version_group_id = ?1",
                    params![gid],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if remaining == 0 {
                conn.execute("DELETE FROM version_groups WHERE id = ?1", params![gid])?;
            }
        }
        Ok(())
    }

    pub fn delete_version_group(
        &self,
        group_id: i64,
        delete_entries: bool,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        if delete_entries {
            conn.execute(
                "DELETE FROM clipboard_entries WHERE version_group_id = ?1",
                params![group_id],
            )?;
            Self::prune_orphan_images(&conn, &self.image_store)?;
        } else {
            conn.execute(
                "UPDATE clipboard_entries SET version_group_id = NULL WHERE version_group_id = ?1",
                params![group_id],
            )?;
        }
        conn.execute(
            "DELETE FROM version_groups WHERE id = ?1",
            params![group_id],
        )?;
        Ok(())
    }

    /// Bounded on-demand search of recent non-sensitive text entries in the same workspace.
    pub fn find_recent_text_candidates(
        &self,
        exclude_id: i64,
        workspace_id: i64,
        limit: usize,
    ) -> Result<Vec<ClipboardEntry>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT e.id, e.content_type, e.text_content, e.preview_text, e.content_hash,
                    e.category_id, e.workspace_id, e.folder_id, e.version_group_id, e.source_app, e.is_pinned, e.is_favorite,
                    e.access_count, e.is_sensitive, e.expires_at, e.created_at, e.updated_at, e.byte_size, e.mime_type,
                    NULL AS img_id, NULL AS img_hash, NULL AS img_original_path, NULL AS img_thumbnail_path,
                    NULL AS img_mime_type, NULL AS img_width, NULL AS img_height, NULL AS img_byte_size, NULL AS img_created_at
             FROM clipboard_entries e
             WHERE e.id != ?1
               AND e.workspace_id = ?2
               AND e.content_type = 'text'
               AND e.is_sensitive = 0
               AND e.text_content IS NOT NULL
               AND length(trim(e.text_content)) > 0
               AND length(e.text_content) <= 16384
             ORDER BY e.updated_at DESC LIMIT ?3",
        )?;
        let rows = stmt.query_map(
            params![exclude_id, workspace_id, limit as i64],
            Self::map_entry,
        )?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    /// Bounded pool of recent non-sensitive text entries in a workspace for on-demand discovery.
    pub fn find_version_discovery_pool(
        &self,
        workspace_id: i64,
        limit: usize,
    ) -> Result<Vec<ClipboardEntry>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT e.id, e.content_type, e.text_content, e.preview_text, e.content_hash,
                    e.category_id, e.workspace_id, e.folder_id, e.version_group_id, e.source_app, e.is_pinned, e.is_favorite,
                    e.access_count, e.is_sensitive, e.expires_at, e.created_at, e.updated_at, e.byte_size, e.mime_type,
                    NULL AS img_id, NULL AS img_hash, NULL AS img_original_path, NULL AS img_thumbnail_path,
                    NULL AS img_mime_type, NULL AS img_width, NULL AS img_height, NULL AS img_byte_size, NULL AS img_created_at
             FROM clipboard_entries e
             WHERE e.workspace_id = ?1
               AND e.content_type = 'text'
               AND e.is_sensitive = 0
               AND e.text_content IS NOT NULL
               AND length(trim(e.text_content)) > 0
               AND length(e.text_content) <= 16384
             ORDER BY e.updated_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![workspace_id, limit as i64], Self::map_entry)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    // Automation Rules
    pub fn list_automation_rules(&self) -> Result<Vec<AutomationRule>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, name, enabled, priority, workspace_id, condition_kind, condition_value, action_kind, action_value, created_at
             FROM automation_rules ORDER BY priority ASC, id ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let ck: String = r.get(5)?;
            let ak: String = r.get(7)?;
            let created_s: String = r.get(9)?;
            Ok(AutomationRule {
                id: r.get(0)?,
                name: r.get(1)?,
                enabled: r.get::<_, i64>(2)? != 0,
                priority: r.get(3)?,
                workspace_id: r.get(4)?,
                condition_kind: RuleConditionKind::from_str(&ck),
                condition_value: r.get(6)?,
                action_kind: RuleActionKind::from_str(&ak),
                action_value: r.get(8)?,
                created_at: Self::parse_dt(&created_s),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_automation_rule(
        &self,
        name: &str,
        priority: i32,
        workspace_id: Option<i64>,
        condition_kind: RuleConditionKind,
        condition_value: &str,
        action_kind: RuleActionKind,
        action_value: &str,
    ) -> Result<i64, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO automation_rules (name, enabled, priority, workspace_id, condition_kind, condition_value, action_kind, action_value, created_at)
             VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                name.trim(),
                priority,
                workspace_id,
                condition_kind.as_str(),
                condition_value.trim(),
                action_kind.as_str(),
                action_value.trim(),
                now
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn toggle_automation_rule(&self, id: i64, enabled: bool) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "UPDATE automation_rules SET enabled = ?1 WHERE id = ?2",
            params![if enabled { 1 } else { 0 }, id],
        )?;
        Ok(())
    }

    pub fn delete_automation_rule(&self, id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute("DELETE FROM automation_rules WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn reset_default_automation_rules(
        &self,
        defaults: &[AutomationRule],
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute("DELETE FROM automation_rules", [])?;
        let now = Utc::now().to_rfc3339();
        for r in defaults {
            conn.execute(
                "INSERT INTO automation_rules (name, enabled, priority, workspace_id, condition_kind, condition_value, action_kind, action_value, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    r.name,
                    if r.enabled { 1 } else { 0 },
                    r.priority,
                    r.workspace_id,
                    r.condition_kind.as_str(),
                    r.condition_value,
                    r.action_kind.as_str(),
                    r.action_value,
                    now
                ],
            )?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn get_daily_activity(&self, days: usize) -> Result<Vec<(String, usize)>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let cutoff = (Utc::now() - Duration::days(days as i64)).to_rfc3339();
        let mut stmt = conn.prepare(
            "SELECT substr(updated_at, 1, 10) AS day, COUNT(*)
             FROM clipboard_entries
             WHERE datetime(updated_at) >= datetime(?1)
             GROUP BY day
             ORDER BY day DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![cutoff, days as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    fn measure_database_bytes(&self) -> u64 {
        let main_bytes = std::fs::metadata(&self.db_path)
            .map(|m| m.len())
            .unwrap_or(0);
        let wal_path = PathBuf::from(format!("{}-wal", self.db_path.display()));
        let wal_bytes = std::fs::metadata(wal_path).map(|m| m.len()).unwrap_or(0);
        main_bytes.saturating_add(wal_bytes)
    }

    /// Aggregates dashboard analytics directly in SQLite using local timezone conversion
    /// without loading raw clipboard history entries into memory.
    pub fn get_statistics_dashboard(
        &self,
        range: StatsRange,
    ) -> Result<StatisticsDashboardData, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let today_local = Local::now().date_naive();

        let cutoff_rfc = range.days().map(|d| {
            let start_date = today_local - Duration::days(d - 1);
            start_date
                .and_hms_opt(0, 0, 0)
                .and_then(|ndt| ndt.and_local_timezone(Local).earliest())
                .map(|dt| dt.with_timezone(&Utc).to_rfc3339())
                .unwrap_or_else(|| (Utc::now() - Duration::days(d)).to_rfc3339())
        });

        let where_clause = if cutoff_rfc.is_some() {
            "WHERE datetime(updated_at) >= datetime(?1)"
        } else {
            ""
        };

        // 1. Daily activity in local timezone
        let daily_sql = format!(
            "SELECT date(datetime(updated_at, 'localtime')) AS day, COUNT(*)
             FROM clipboard_entries
             {where_clause}
             GROUP BY day
             ORDER BY day ASC"
        );
        let mut day_counts_map: HashMap<String, usize> = HashMap::new();
        let mut raw_days: Vec<(String, usize)> = Vec::new();
        {
            let mut stmt = conn.prepare(&daily_sql)?;
            let mut rows = if let Some(ref c) = cutoff_rfc {
                stmt.query(params![c])?
            } else {
                stmt.query([])?
            };
            while let Some(r) = rows.next()? {
                let d: Option<String> = r.get(0)?;
                let cnt: i64 = r.get(1)?;
                if let Some(day_s) = d {
                    let c_usize = cnt.max(0) as usize;
                    day_counts_map.insert(day_s.clone(), c_usize);
                    raw_days.push((day_s, c_usize));
                }
            }
        }
        let distinct_active_days = raw_days.len();

        let mut daily_activity: Vec<DailyActivityPoint> = Vec::new();
        if let Some(days) = range.days() {
            let start_date = today_local - Duration::days(days - 1);
            for offset in 0..days {
                let d = start_date + Duration::days(offset);
                let iso = d.format("%Y-%m-%d").to_string();
                let label = d.format("%b %d").to_string();
                let count = *day_counts_map.get(&iso).unwrap_or(&0);
                daily_activity.push(DailyActivityPoint {
                    date_iso: iso,
                    label,
                    count,
                });
            }
        } else if !raw_days.is_empty() {
            let first_d = NaiveDate::parse_from_str(&raw_days[0].0, "%Y-%m-%d").ok();
            let last_d = raw_days
                .last()
                .and_then(|(s, _)| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
            if let (Some(fd), Some(ld)) = (first_d, last_d) {
                let end_d = ld.max(today_local);
                let span_days = (end_d - fd).num_days().max(0) + 1;
                if span_days <= 60 {
                    for offset in 0..span_days {
                        let d = fd + Duration::days(offset);
                        let iso = d.format("%Y-%m-%d").to_string();
                        let label = d.format("%b %d").to_string();
                        let count = *day_counts_map.get(&iso).unwrap_or(&0);
                        daily_activity.push(DailyActivityPoint {
                            date_iso: iso,
                            label,
                            count,
                        });
                    }
                } else {
                    // Bucket by week for very wide multi-month histories to keep SVG rendering bounded
                    let mut week_map: HashMap<NaiveDate, usize> = HashMap::new();
                    for (iso, cnt) in &raw_days {
                        if let Ok(d) = NaiveDate::parse_from_str(iso, "%Y-%m-%d") {
                            let days_from_mon = d.weekday().num_days_from_monday() as i64;
                            let wk_start = d - Duration::days(days_from_mon);
                            *week_map.entry(wk_start).or_insert(0) += *cnt;
                        }
                    }
                    let mut weeks: Vec<(NaiveDate, usize)> = week_map.into_iter().collect();
                    weeks.sort_by_key(|(d, _)| *d);
                    for (d, count) in weeks {
                        daily_activity.push(DailyActivityPoint {
                            date_iso: d.format("%Y-%m-%d").to_string(),
                            label: d.format("%b %d").to_string(),
                            count,
                        });
                    }
                }
            }
        }

        // 2. Mutually exclusive content type breakdown over selected range
        let content_sql = format!(
            "SELECT content_type, COUNT(*)
             FROM clipboard_entries
             {where_clause}
             GROUP BY content_type"
        );
        let mut ct_counts: HashMap<String, usize> = HashMap::new();
        let mut filtered_total: usize = 0;
        {
            let mut stmt = conn.prepare(&content_sql)?;
            let mut rows = if let Some(ref c) = cutoff_rfc {
                stmt.query(params![c])?
            } else {
                stmt.query([])?
            };
            while let Some(r) = rows.next()? {
                let ct: String = r.get(0)?;
                let cnt = (r.get::<_, i64>(1)?).max(0) as usize;
                filtered_total += cnt;
                ct_counts.insert(ct, cnt);
            }
        }

        let content_breakdown = vec![
            ContentTypeSlice {
                content_type: ContentType::Text,
                label: "Text".to_string(),
                count: *ct_counts.get("text").unwrap_or(&0),
            },
            ContentTypeSlice {
                content_type: ContentType::Url,
                label: "Links".to_string(),
                count: *ct_counts.get("url").unwrap_or(&0),
            },
            ContentTypeSlice {
                content_type: ContentType::Image,
                label: "Images".to_string(),
                count: *ct_counts.get("image").unwrap_or(&0),
            },
            ContentTypeSlice {
                content_type: ContentType::File,
                label: "Files".to_string(),
                count: *ct_counts.get("file").unwrap_or(&0),
            },
        ];

        // 3. Hourly activity (local hour 0..23)
        let hourly_sql = format!(
            "SELECT CAST(strftime('%H', datetime(updated_at, 'localtime')) AS INTEGER) AS hr, COUNT(*)
             FROM clipboard_entries
             {where_clause}
             GROUP BY hr"
        );
        let mut hourly_activity = [0usize; 24];
        {
            let mut stmt = conn.prepare(&hourly_sql)?;
            let mut rows = if let Some(ref c) = cutoff_rfc {
                stmt.query(params![c])?
            } else {
                stmt.query([])?
            };
            while let Some(r) = rows.next()? {
                let hr: Option<i64> = r.get(0)?;
                let cnt = (r.get::<_, i64>(1)?).max(0) as usize;
                if let Some(h) = hr {
                    if (0..24).contains(&h) {
                        hourly_activity[h as usize] = cnt;
                    }
                }
            }
        }

        // 4. Weekday activity (Mon=0 .. Sun=6 in local time)
        let weekday_sql = format!(
            "SELECT ((CAST(strftime('%w', datetime(updated_at, 'localtime')) AS INTEGER) + 6) % 7) AS wd, COUNT(*)
             FROM clipboard_entries
             {where_clause}
             GROUP BY wd"
        );
        let mut weekday_activity = [0usize; 7];
        {
            let mut stmt = conn.prepare(&weekday_sql)?;
            let mut rows = if let Some(ref c) = cutoff_rfc {
                stmt.query(params![c])?
            } else {
                stmt.query([])?
            };
            while let Some(r) = rows.next()? {
                let wd: Option<i64> = r.get(0)?;
                let cnt = (r.get::<_, i64>(1)?).max(0) as usize;
                if let Some(w) = wd {
                    if (0..7).contains(&w) {
                        weekday_activity[w as usize] = cnt;
                    }
                }
            }
        }

        // 5. Top source apps (real recorded metadata only, never fabricated)
        let apps_where = if cutoff_rfc.is_some() {
            "WHERE datetime(updated_at) >= datetime(?1) AND source_app IS NOT NULL AND trim(source_app) != ''"
        } else {
            "WHERE source_app IS NOT NULL AND trim(source_app) != ''"
        };
        let apps_sql = format!(
            "SELECT source_app, COUNT(*) AS cnt
             FROM clipboard_entries
             {apps_where}
             GROUP BY source_app
             ORDER BY cnt DESC, source_app ASC
             LIMIT 8"
        );
        let mut top_source_apps = Vec::new();
        {
            let mut stmt = conn.prepare(&apps_sql)?;
            let mut rows = if let Some(ref c) = cutoff_rfc {
                stmt.query(params![c])?
            } else {
                stmt.query([])?
            };
            while let Some(r) = rows.next()? {
                top_source_apps.push(SourceAppStat {
                    app_name: r.get(0)?,
                    count: (r.get::<_, i64>(1)?).max(0) as usize,
                });
            }
        }

        let unattr_where = if cutoff_rfc.is_some() {
            "WHERE datetime(updated_at) >= datetime(?1) AND (source_app IS NULL OR trim(source_app) = '')"
        } else {
            "WHERE source_app IS NULL OR trim(source_app) = ''"
        };
        let unattr_sql = format!("SELECT COUNT(*) FROM clipboard_entries {unattr_where}");
        let unattributed_app_count: usize = if let Some(ref c) = cutoff_rfc {
            conn.query_row(&unattr_sql, params![c], |r| r.get::<_, i64>(0))?
        } else {
            conn.query_row(&unattr_sql, [], |r| r.get::<_, i64>(0))?
        }
        .max(0) as usize;

        // 6. Real measurable storage values
        let images_bytes: u64 = conn
            .query_row(
                "SELECT COALESCE(SUM(byte_size), 0) FROM image_assets",
                [],
                |r| r.get::<_, i64>(0),
            )?
            .max(0) as u64;
        let file_refs_bytes: u64 = conn
            .query_row(
                "SELECT COALESCE(SUM(byte_size), 0) FROM clipboard_entries WHERE content_type = 'file'",
                [],
                |r| r.get::<_, i64>(0),
            )?
            .max(0) as u64;
        let text_links_bytes: u64 = conn
            .query_row(
                "SELECT COALESCE(SUM(byte_size), 0) FROM clipboard_entries WHERE content_type IN ('text', 'url')",
                [],
                |r| r.get::<_, i64>(0),
            )?
            .max(0) as u64;
        let database_file_bytes = self.measure_database_bytes();

        Ok(StatisticsDashboardData {
            range,
            filtered_total,
            distinct_active_days,
            daily_activity,
            content_breakdown,
            hourly_activity,
            weekday_activity,
            top_source_apps,
            unattributed_app_count,
            storage: StorageBreakdown {
                images_bytes,
                file_refs_bytes,
                text_links_bytes,
                database_file_bytes,
            },
        })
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
    fn semantic_embedding_persists_and_is_invalidated_on_text_change_or_delete() {
        let (db, dir) = temp_db();
        let id = db
            .insert_text_entry(
                ContentType::Text,
                "before edit",
                "text/plain",
                Some("notes"),
            )
            .unwrap();
        let (hash, _) = db.semantic_text(id).unwrap().unwrap();
        let mut vector = vec![0.0; 384];
        vector[0] = 1.0;
        db.save_semantic_embedding(id, &hash, "test-model", "v1", &vector)
            .unwrap();
        assert_eq!(
            db.semantic_vectors(&[id], "test-model", "v1").unwrap()[0].1,
            vector
        );

        db.set_sensitive(id, true).unwrap();
        assert!(db
            .semantic_vectors(&[id], "test-model", "v1")
            .unwrap()
            .is_empty());
        db.set_sensitive(id, false).unwrap();
        let (hash, _) = db.semantic_text(id).unwrap().unwrap();
        db.save_semantic_embedding(id, &hash, "test-model", "v1", &vector)
            .unwrap();
        db.add_exclusion("notes").unwrap();
        assert!(db
            .semantic_vectors(&[id], "test-model", "v1")
            .unwrap()
            .is_empty());

        db.update_entry_text(id, "after edit").unwrap();
        assert!(db
            .semantic_vectors(&[id], "test-model", "v1")
            .unwrap()
            .is_empty());
        let (hash, _) = db.semantic_text(id).unwrap().unwrap();
        db.save_semantic_embedding(id, &hash, "test-model", "v1", &vector)
            .unwrap();
        db.delete_entry(id).unwrap();
        assert!(db
            .semantic_vectors(&[id], "test-model", "v1")
            .unwrap()
            .is_empty());
        let _ = std::fs::remove_dir_all(dir);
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
            .insert_image_entry(&bytes, "image/png", Some("gnome-screenshot"), 1)
            .unwrap();
        let e2 = db
            .insert_image_entry(&bytes, "image/png", Some("flameshot"), 1)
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
                1,
            )
            .unwrap();
        assert!(dup_ignored.is_none());

        let sid = db
            .create_snippet(
                "Greeting",
                "Hello team!",
                None,
                &["email".to_string()],
                1,
                ";hi",
            )
            .unwrap();
        let snips = db.list_snippets(None, Some(1)).unwrap();
        assert_eq!(snips.len(), 1);
        assert_eq!(snips[0].abbreviation, ";hi");
        db.delete_snippet(sid).unwrap();
        assert_eq!(db.list_snippets(None, Some(1)).unwrap().len(), 0);

        let rid = db
            .create_automation_rule(
                "Pin SQL",
                10,
                None,
                RuleConditionKind::Contains,
                "SELECT",
                RuleActionKind::Pin,
                "",
            )
            .unwrap();
        assert_eq!(db.list_automation_rules().unwrap().len(), 1);
        db.toggle_automation_rule(rid, false).unwrap();
        assert!(!db.list_automation_rules().unwrap()[0].enabled);
        db.delete_automation_rule(rid).unwrap();
        assert!(db.list_automation_rules().unwrap().is_empty());

        let exp_id = db
            .insert_text_entry(ContentType::Text, "Temporary secret", "text/plain", None)
            .unwrap();
        db.set_entry_expiry(exp_id, Some(Utc::now() - Duration::seconds(5)))
            .unwrap();
        assert_eq!(db.purge_expired_entries().unwrap(), 1);
        assert!(db.get_entry(exp_id).unwrap().is_none());

        let daily = db.get_daily_activity(7).unwrap();
        assert!(!daily.is_empty());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_scale_search_latency() {
        let (db, dir) = temp_db();
        {
            let conn = db.conn.lock().unwrap();
            conn.execute_batch("BEGIN IMMEDIATE;").unwrap();
            let now = Utc::now().to_rfc3339();
            let mut stmt = conn
                .prepare(
                    "INSERT INTO clipboard_entries
                     (content_type, text_content, preview_text, content_hash, workspace_id, created_at, updated_at, byte_size, mime_type)
                     VALUES ('text', ?1, ?2, ?3, 1, ?4, ?4, 48, 'text/plain')",
                )
                .unwrap();
            for i in 0..10_000 {
                let txt = format!(
                    "Benchmark entry #{} rust clipcraft query token_{}",
                    i,
                    i % 17
                );
                let hash = format!("bench_hash_{}", i);
                stmt.execute(params![txt, txt, hash, now]).unwrap();
            }
            drop(stmt);
            conn.execute_batch("COMMIT;").unwrap();
        }

        let start = std::time::Instant::now();
        let results = db
            .query_entries(&SearchQuery {
                text: "token_5".to_string(),
                workspace_id: Some(1),
                limit: 25,
                ..Default::default()
            })
            .unwrap();
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert!(!results.is_empty());
        assert!(
            elapsed_ms < 250.0,
            "FTS5 10k search too slow: {:.2}ms",
            elapsed_ms
        );
        println!("BENCH_10K_FTS5_MS={:.2}", elapsed_ms);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_workspaces_paste_kits_and_version_groups() {
        let (db, dir) = temp_db();
        let dev_ws = db
            .create_workspace("Development", "#A9C5FF", false, Some(90))
            .unwrap();
        let ws_list = db.list_workspaces(false).unwrap();
        assert!(ws_list
            .iter()
            .any(|w| w.id == dev_ws && w.name == "Development"));

        let e1 = db
            .insert_text_entry_with_options(
                ContentType::Text,
                "Install dependencies",
                "text/plain",
                None,
                DuplicateHandling::UpdateTimestamp,
                false,
                dev_ws,
            )
            .unwrap()
            .unwrap();
        let e2 = db
            .insert_text_entry_with_options(
                ContentType::Text,
                "Install dependencies using DNF",
                "text/plain",
                None,
                DuplicateHandling::UpdateTimestamp,
                false,
                dev_ws,
            )
            .unwrap()
            .unwrap();

        let dev_entries = db
            .query_entries(&SearchQuery {
                workspace_id: Some(dev_ws),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(dev_entries.len(), 2);

        let default_entries = db
            .query_entries(&SearchQuery {
                workspace_id: Some(1),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(default_entries.len(), 0);

        // Version grouping
        let gid = db
            .group_entries_into_version(&[e1, e2], "Install docs", dev_ws)
            .unwrap();
        let grouped = db
            .query_entries(&SearchQuery {
                version_group_id: Some(gid),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(grouped.len(), 2);

        // Paste Kit ordering + duplication
        let kit_id = db
            .create_paste_kit("Job Application", "Bio and links", dev_ws, &["work".into()])
            .unwrap();
        let k1 = db
            .add_paste_kit_item(kit_id, "Intro", "Hi, I am...", Some(e1))
            .unwrap();
        let k2 = db
            .add_paste_kit_item(kit_id, "GitHub", "https://github.com/...", None)
            .unwrap();
        db.move_paste_kit_item(kit_id, k2, true).unwrap();
        let items = db.get_paste_kit_items(kit_id).unwrap();
        assert_eq!(items[0].id, k2);
        assert_eq!(items[1].id, k1);

        db.update_paste_kit(
            kit_id,
            "Job Application v2",
            "Updated sequence details",
            &["work".into(), "forms".into()],
        )
        .unwrap();
        let kits_after = db.list_paste_kits(Some(dev_ws)).unwrap();
        assert_eq!(kits_after[0].name, "Job Application v2");
        assert_eq!(kits_after[0].description, "Updated sequence details");
        assert_eq!(kits_after[0].tags, vec!["work", "forms"]);

        let dup_kit = db.duplicate_paste_kit(kit_id).unwrap();
        assert_eq!(db.get_paste_kit_items(dup_kit).unwrap().len(), 2);

        // Delete workspace moves entries to Default
        db.delete_workspace(dev_ws, WorkspaceDeleteAction::MoveToDefault)
            .unwrap();
        let moved = db
            .query_entries(&SearchQuery {
                workspace_id: Some(1),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(moved.len(), 2);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_onboarding_and_system_theme_settings_roundtrip() {
        let (db, dir) = temp_db();
        let mut settings = db.get_settings().unwrap();
        assert!(!settings.onboarding_completed);
        assert!(!settings.automatic_update_checks_enabled);
        assert_eq!(settings.theme, ThemeMode::Light);

        settings.onboarding_completed = true;
        settings.theme = ThemeMode::System;
        settings.automatic_update_checks_enabled = true;
        db.save_settings(&settings).unwrap();

        let reloaded = db.get_settings().unwrap();
        assert!(reloaded.onboarding_completed);
        assert!(reloaded.automatic_update_checks_enabled);
        assert_eq!(reloaded.theme, ThemeMode::System);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_update_cache_roundtrip_does_not_change_preference() {
        let (db, dir) = temp_db();
        let mut settings = db.get_settings().unwrap();
        settings.automatic_update_checks_enabled = false;
        db.save_settings(&settings).unwrap();

        db.save_update_cache(
            "2026-11-29T10:00:00+00:00",
            "1.2.3",
            "ClipCraft 1.2.3",
            "Release notes",
            "2026-11-28T10:00:00Z",
            Some("1.2.3"),
            Some("clipcraft-1.2.3-1.x86_64.rpm"),
            Some("clipcraft_1.2.3_amd64.deb"),
            Some("SHA256SUMS"),
            Some("SHA256SUMS.asc"),
        )
        .unwrap();

        let reloaded = db.get_settings().unwrap();
        assert!(!reloaded.automatic_update_checks_enabled);
        assert_eq!(
            reloaded.update_last_checked_at.as_deref(),
            Some("2026-11-29T10:00:00+00:00")
        );
        assert_eq!(reloaded.update_latest_version.as_deref(), Some("1.2.3"));
        assert_eq!(
            reloaded.update_latest_notes.as_deref(),
            Some("Release notes")
        );

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_statistics_dashboard_empty_database() {
        let (db, dir) = temp_db();

        let d7 = db.get_statistics_dashboard(StatsRange::Last7Days).unwrap();
        assert_eq!(d7.filtered_total, 0);
        assert_eq!(d7.distinct_active_days, 0);
        assert_eq!(d7.daily_activity.len(), 7);
        assert!(d7.daily_activity.iter().all(|p| p.count == 0));
        assert!(d7.content_breakdown.iter().all(|s| s.count == 0));
        assert_eq!(d7.hourly_activity, [0usize; 24]);
        assert_eq!(d7.weekday_activity, [0usize; 7]);
        assert!(d7.top_source_apps.is_empty());
        assert_eq!(d7.unattributed_app_count, 0);
        assert_eq!(d7.storage.images_bytes, 0);
        assert!(d7.storage.database_file_bytes > 0);

        let all = db.get_statistics_dashboard(StatsRange::AllTime).unwrap();
        assert_eq!(all.filtered_total, 0);
        assert!(all.daily_activity.is_empty());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_statistics_dashboard_accuracy_ranges_local_tz_and_no_double_counting() {
        let (db, dir) = temp_db();
        let now_local = Local::now();

        let id_text = db
            .insert_text_entry_with_options(
                ContentType::Text,
                "alpha text body",
                "text/plain",
                Some("Firefox"),
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap();
        let id_url = db
            .insert_text_entry_with_options(
                ContentType::Url,
                "https://example.org/docs",
                "text/plain",
                Some("Firefox"),
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap();
        let id_file = db
            .insert_text_entry_with_options(
                ContentType::File,
                "/home/user/report.pdf",
                "text/uri-list",
                Some("Files"),
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap();
        let id_old_unattributed = db
            .insert_text_entry_with_options(
                ContentType::Text,
                "archived snippet 20 days old",
                "text/plain",
                None,
                DuplicateHandling::KeepBoth,
                false,
                1,
            )
            .unwrap();
        // Add a snippet in `snippets` table to prove it is NOT double-counted as clipboard text
        db.create_snippet("Signature", "Regards", None, &[], 1, "sig")
            .unwrap();

        let t_today = (now_local.date_naive().and_hms_opt(10, 15, 0).unwrap())
            .and_local_timezone(Local)
            .earliest()
            .unwrap();
        let t_3d = ((now_local.date_naive() - Duration::days(3))
            .and_hms_opt(14, 30, 0)
            .unwrap())
        .and_local_timezone(Local)
        .earliest()
        .unwrap();
        let t_10d = ((now_local.date_naive() - Duration::days(10))
            .and_hms_opt(21, 5, 0)
            .unwrap())
        .and_local_timezone(Local)
        .earliest()
        .unwrap();
        let t_20d = ((now_local.date_naive() - Duration::days(20))
            .and_hms_opt(8, 0, 0)
            .unwrap())
        .and_local_timezone(Local)
        .earliest()
        .unwrap();

        {
            let conn = db.conn.lock().unwrap();
            for (id, dt) in [
                (id_text, t_today),
                (id_url, t_3d),
                (id_file, t_10d),
                (id_old_unattributed, t_20d),
            ] {
                conn.execute(
                    "UPDATE clipboard_entries SET updated_at = ?1, created_at = ?1 WHERE id = ?2",
                    params![dt.with_timezone(&Utc).to_rfc3339(), id],
                )
                .unwrap();
            }
        }

        let d7 = db.get_statistics_dashboard(StatsRange::Last7Days).unwrap();
        assert_eq!(d7.filtered_total, 2);
        assert_eq!(d7.distinct_active_days, 2);
        assert_eq!(d7.daily_activity.len(), 7);
        assert_eq!(d7.daily_activity.iter().map(|p| p.count).sum::<usize>(), 2);
        assert_eq!(d7.hourly_activity[10], 1);
        assert_eq!(d7.hourly_activity[14], 1);
        assert_eq!(d7.hourly_activity.iter().sum::<usize>(), 2);
        assert_eq!(
            d7.weekday_activity[t_today.date_naive().weekday().num_days_from_monday() as usize],
            1
        );
        assert_eq!(
            d7.weekday_activity[t_3d.date_naive().weekday().num_days_from_monday() as usize],
            1
        );

        let d14 = db.get_statistics_dashboard(StatsRange::Last14Days).unwrap();
        assert_eq!(d14.filtered_total, 3);
        assert_eq!(d14.distinct_active_days, 3);

        let d30 = db.get_statistics_dashboard(StatsRange::Last30Days).unwrap();
        assert_eq!(d30.filtered_total, 4);
        assert_eq!(d30.distinct_active_days, 4);
        assert_eq!(d30.unattributed_app_count, 1);
        assert_eq!(d30.top_source_apps[0].app_name, "Firefox");
        assert_eq!(d30.top_source_apps[0].count, 2);
        assert_eq!(d30.top_source_apps[1].app_name, "Files");
        assert_eq!(d30.top_source_apps[1].count, 1);

        let ct_sum: usize = d30.content_breakdown.iter().map(|s| s.count).sum();
        assert_eq!(ct_sum, 4);
        assert_eq!(d30.content_breakdown[0].count, 2); // Text
        assert_eq!(d30.content_breakdown[1].count, 1); // Links
        assert_eq!(d30.content_breakdown[2].count, 0); // Images
        assert_eq!(d30.content_breakdown[3].count, 1); // Files

        assert!(d30.storage.text_links_bytes > 0);
        assert!(d30.storage.file_refs_bytes > 0);
        assert!(d30.storage.database_file_bytes > 0);

        let _ = std::fs::remove_dir_all(dir);
    }
}
