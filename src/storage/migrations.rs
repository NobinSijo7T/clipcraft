use rusqlite::Connection;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MigrationError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub fn run_migrations(conn: &Connection) -> Result<(), MigrationError> {
    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA cache_size = -512;
        PRAGMA temp_store = MEMORY;
        PRAGMA mmap_size = 0;
        PRAGMA secure_delete = ON;
        PRAGMA busy_timeout = 5000;

        CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );
        ",
    )?;

    let current_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    if current_version < 1 {
        migrate_v1(conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (1, datetime('now'))",
            [],
        )?;
    }

    if current_version < 2 {
        migrate_v2(conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (2, datetime('now'))",
            [],
        )?;
    }

    if current_version < 3 {
        migrate_v3(conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (3, datetime('now'))",
            [],
        )?;
    }

    if current_version < 4 {
        migrate_v4(conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (4, datetime('now'))",
            [],
        )?;
    }

    Ok(())
}

fn migrate_v4(conn: &Connection) -> Result<(), rusqlite::Error> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS semantic_embeddings (
            entry_id INTEGER PRIMARY KEY REFERENCES clipboard_entries(id) ON DELETE CASCADE,
            content_hash TEXT NOT NULL,
            model_id TEXT NOT NULL,
            model_version TEXT NOT NULL,
            dimensions INTEGER NOT NULL CHECK(dimensions = 384),
            vector BLOB NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_semantic_model ON semantic_embeddings(model_id, model_version);
        CREATE TRIGGER IF NOT EXISTS semantic_embeddings_content_changed
        AFTER UPDATE OF content_hash ON clipboard_entries
        WHEN old.content_hash != new.content_hash BEGIN
            DELETE FROM semantic_embeddings WHERE entry_id = old.id;
        END;"
    )?;
    tx.commit()
}

fn migrate_v1(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            color TEXT NOT NULL DEFAULT '#A9C5FF',
            icon TEXT NOT NULL DEFAULT 'folder',
            created_at TEXT NOT NULL
        );

        INSERT OR IGNORE INTO categories (name, color, icon, created_at) VALUES
            ('General', '#A9C5FF', 'file-text', datetime('now')),
            ('Links', '#FFE68A', 'link', datetime('now')),
            ('Images', '#A6DDB5', 'image', datetime('now')),
            ('Files', '#F7D6C2', 'folder', datetime('now'));

        CREATE TABLE IF NOT EXISTS image_assets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            sha256_hash TEXT NOT NULL UNIQUE,
            original_path TEXT NOT NULL,
            thumbnail_path TEXT NOT NULL,
            mime_type TEXT NOT NULL,
            width INTEGER NOT NULL,
            height INTEGER NOT NULL,
            byte_size INTEGER NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_image_assets_hash ON image_assets(sha256_hash);
        CREATE INDEX IF NOT EXISTS idx_image_assets_created ON image_assets(created_at DESC);

        CREATE TABLE IF NOT EXISTS clipboard_entries (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            content_type TEXT NOT NULL CHECK(content_type IN ('text', 'url', 'image', 'file')),
            text_content TEXT,
            preview_text TEXT NOT NULL,
            content_hash TEXT NOT NULL,
            category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
            source_app TEXT,
            is_pinned INTEGER NOT NULL DEFAULT 0,
            is_favorite INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            byte_size INTEGER NOT NULL DEFAULT 0,
            mime_type TEXT NOT NULL DEFAULT 'text/plain',
            image_id INTEGER REFERENCES image_assets(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_entries_created_at ON clipboard_entries(created_at DESC);
        CREATE INDEX IF NOT EXISTS idx_entries_updated_at ON clipboard_entries(updated_at DESC);
        CREATE INDEX IF NOT EXISTS idx_entries_type ON clipboard_entries(content_type);
        CREATE INDEX IF NOT EXISTS idx_entries_hash ON clipboard_entries(content_hash);
        CREATE INDEX IF NOT EXISTS idx_entries_pinned ON clipboard_entries(is_pinned, updated_at DESC);
        CREATE INDEX IF NOT EXISTS idx_entries_favorite ON clipboard_entries(is_favorite, updated_at DESC);

        CREATE TABLE IF NOT EXISTS pinned_entries (
            entry_id INTEGER PRIMARY KEY REFERENCES clipboard_entries(id) ON DELETE CASCADE,
            pinned_at TEXT NOT NULL,
            sort_order INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS favorites (
            entry_id INTEGER PRIMARY KEY REFERENCES clipboard_entries(id) ON DELETE CASCADE,
            favorited_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS app_exclusions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            app_name TEXT NOT NULL UNIQUE,
            created_at TEXT NOT NULL
        );

        INSERT OR IGNORE INTO app_exclusions (app_name, created_at) VALUES
            ('1password', datetime('now')),
            ('bitwarden', datetime('now')),
            ('keepassxc', datetime('now')),
            ('gnome-keyring', datetime('now'));

        CREATE TABLE IF NOT EXISTS user_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE VIRTUAL TABLE IF NOT EXISTS clipboard_fts USING fts5(
            text_content,
            preview_text,
            source_app,
            content='clipboard_entries',
            content_rowid='id',
            tokenize='unicode61'
        );

        CREATE TRIGGER IF NOT EXISTS clipboard_entries_ai AFTER INSERT ON clipboard_entries BEGIN
            INSERT INTO clipboard_fts(rowid, text_content, preview_text, source_app)
            VALUES (new.id, COALESCE(new.text_content, ''), new.preview_text, COALESCE(new.source_app, ''));
        END;

        CREATE TRIGGER IF NOT EXISTS clipboard_entries_ad AFTER DELETE ON clipboard_entries BEGIN
            INSERT INTO clipboard_fts(clipboard_fts, rowid, text_content, preview_text, source_app)
            VALUES ('delete', old.id, COALESCE(old.text_content, ''), old.preview_text, COALESCE(old.source_app, ''));
        END;

        CREATE TRIGGER IF NOT EXISTS clipboard_entries_au AFTER UPDATE ON clipboard_entries BEGIN
            INSERT INTO clipboard_fts(clipboard_fts, rowid, text_content, preview_text, source_app)
            VALUES ('delete', old.id, COALESCE(old.text_content, ''), old.preview_text, COALESCE(old.source_app, ''));
            INSERT INTO clipboard_fts(rowid, text_content, preview_text, source_app)
            VALUES (new.id, COALESCE(new.text_content, ''), new.preview_text, COALESCE(new.source_app, ''));
        END;
        ",
    )
}

fn migrate_v2(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS folders (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            color TEXT NOT NULL DEFAULT '#A9C5FF',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS tags (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            color TEXT NOT NULL DEFAULT '#A6DDB5'
        );

        CREATE TABLE IF NOT EXISTS entry_tags (
            entry_id INTEGER NOT NULL REFERENCES clipboard_entries(id) ON DELETE CASCADE,
            tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
            PRIMARY KEY (entry_id, tag_id)
        );
        CREATE INDEX IF NOT EXISTS idx_entry_tags_tag ON entry_tags(tag_id);

        CREATE TABLE IF NOT EXISTS snippets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            content TEXT NOT NULL,
            folder_id INTEGER REFERENCES folders(id) ON DELETE SET NULL,
            tags_csv TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_snippets_updated ON snippets(updated_at DESC);
        ",
    )?;

    // Safely add new columns to clipboard_entries if they don't exist yet
    let has_col = |col_name: &str| -> bool {
        conn.prepare("PRAGMA table_info(clipboard_entries)")
            .and_then(|mut s| {
                let rows = s.query_map([], |r| r.get::<_, String>(1))?;
                Ok(rows.filter_map(Result::ok).any(|c| c == col_name))
            })
            .unwrap_or(false)
    };

    if !has_col("folder_id") {
        conn.execute(
            "ALTER TABLE clipboard_entries ADD COLUMN folder_id INTEGER REFERENCES folders(id) ON DELETE SET NULL",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_entries_folder ON clipboard_entries(folder_id)",
            [],
        )?;
    }

    if !has_col("access_count") {
        conn.execute(
            "ALTER TABLE clipboard_entries ADD COLUMN access_count INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_entries_access ON clipboard_entries(access_count DESC, updated_at DESC)",
            [],
        )?;
    }

    if !has_col("is_sensitive") {
        conn.execute(
            "ALTER TABLE clipboard_entries ADD COLUMN is_sensitive INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
    }

    Ok(())
}

fn migrate_v3(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS workspaces (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            color TEXT NOT NULL DEFAULT '#A9C5FF',
            is_default INTEGER NOT NULL DEFAULT 0,
            is_temporary INTEGER NOT NULL DEFAULT 0,
            is_archived INTEGER NOT NULL DEFAULT 0,
            retention_days INTEGER,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        INSERT OR IGNORE INTO workspaces (id, name, color, is_default, is_temporary, is_archived, created_at, updated_at)
        VALUES (1, 'Default', '#A9C5FF', 1, 0, 0, datetime('now'), datetime('now'));

        CREATE TABLE IF NOT EXISTS paste_kits (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            workspace_id INTEGER NOT NULL DEFAULT 1 REFERENCES workspaces(id) ON DELETE CASCADE,
            tags_csv TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_paste_kits_ws ON paste_kits(workspace_id, updated_at DESC);

        CREATE TABLE IF NOT EXISTS paste_kit_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kit_id INTEGER NOT NULL REFERENCES paste_kits(id) ON DELETE CASCADE,
            position INTEGER NOT NULL,
            title TEXT NOT NULL,
            content TEXT NOT NULL,
            source_entry_id INTEGER REFERENCES clipboard_entries(id) ON DELETE SET NULL,
            created_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_paste_kit_items_kit ON paste_kit_items(kit_id, position ASC);

        CREATE TABLE IF NOT EXISTS version_groups (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            workspace_id INTEGER NOT NULL DEFAULT 1 REFERENCES workspaces(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS automation_rules (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            enabled INTEGER NOT NULL DEFAULT 1,
            priority INTEGER NOT NULL DEFAULT 100,
            workspace_id INTEGER REFERENCES workspaces(id) ON DELETE CASCADE,
            condition_kind TEXT NOT NULL,
            condition_value TEXT NOT NULL,
            action_kind TEXT NOT NULL,
            action_value TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_rules_priority ON automation_rules(enabled, priority ASC);
        ",
    )?;

    let has_col = |table: &str, col_name: &str| -> bool {
        let pragma = format!("PRAGMA table_info({})", table);
        conn.prepare(&pragma)
            .and_then(|mut s| {
                let rows = s.query_map([], |r| r.get::<_, String>(1))?;
                Ok(rows.filter_map(Result::ok).any(|c| c == col_name))
            })
            .unwrap_or(false)
    };

    if !has_col("clipboard_entries", "workspace_id") {
        conn.execute(
            "ALTER TABLE clipboard_entries ADD COLUMN workspace_id INTEGER NOT NULL DEFAULT 1",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_entries_workspace ON clipboard_entries(workspace_id, updated_at DESC)",
            [],
        )?;
    }

    if !has_col("clipboard_entries", "version_group_id") {
        conn.execute(
            "ALTER TABLE clipboard_entries ADD COLUMN version_group_id INTEGER",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_entries_version_group ON clipboard_entries(version_group_id, created_at ASC)",
            [],
        )?;
    }

    if !has_col("clipboard_entries", "expires_at") {
        conn.execute(
            "ALTER TABLE clipboard_entries ADD COLUMN expires_at TEXT",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_entries_expires ON clipboard_entries(expires_at)",
            [],
        )?;
    }

    if !has_col("snippets", "workspace_id") {
        conn.execute(
            "ALTER TABLE snippets ADD COLUMN workspace_id INTEGER NOT NULL DEFAULT 1",
            [],
        )?;
    }

    if !has_col("snippets", "abbreviation") {
        conn.execute(
            "ALTER TABLE snippets ADD COLUMN abbreviation TEXT NOT NULL DEFAULT ''",
            [],
        )?;
    }

    if !has_col("tags", "workspace_id") {
        conn.execute(
            "ALTER TABLE tags ADD COLUMN workspace_id INTEGER NOT NULL DEFAULT 1",
            [],
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_v2_to_v3_migration_preserves_existing_data() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE schema_version (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
        )
        .unwrap();
        migrate_v1(&conn).unwrap();
        migrate_v2(&conn).unwrap();
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (2, datetime('now'))",
            [],
        )
        .unwrap();

        conn.execute(
            "INSERT INTO clipboard_entries
             (content_type, text_content, preview_text, content_hash, created_at, updated_at, byte_size, mime_type)
             VALUES ('text', 'legacy item', 'legacy item', 'hash_legacy', datetime('now'), datetime('now'), 11, 'text/plain')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO snippets (name, content, tags_csv, created_at, updated_at)
             VALUES ('Legacy', 'content', '', datetime('now'), datetime('now'))",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO tags (name) VALUES ('legacy_tag')", [])
            .unwrap();

        run_migrations(&conn).unwrap();

        let ws_id: i64 = conn
            .query_row(
                "SELECT workspace_id FROM clipboard_entries WHERE content_hash = 'hash_legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ws_id, 1);

        let snip_ws: i64 = conn
            .query_row(
                "SELECT workspace_id FROM snippets WHERE name = 'Legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(snip_ws, 1);
    }
}
