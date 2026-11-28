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
        PRAGMA temp_store = FILE;
        PRAGMA mmap_size = 0;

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

    Ok(())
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
