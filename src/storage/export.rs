use crate::models::{ContentType, DuplicateHandling, Folder, SearchQuery, Snippet, Tag};
use crate::storage::db::{Database, StorageError};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportBundle {
    pub format_version: u32,
    pub exported_at: DateTime<Utc>,
    pub folders: Vec<Folder>,
    pub tags: Vec<Tag>,
    pub snippets: Vec<Snippet>,
    pub entries: Vec<ExportEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportEntry {
    pub content_type: ContentType,
    pub text_content: Option<String>,
    pub content_hash: String,
    pub folder_name: Option<String>,
    pub tag_names: Vec<String>,
    pub source_app: Option<String>,
    pub is_pinned: bool,
    pub is_favorite: bool,
    pub access_count: u64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub mime_type: String,
    pub image_base64: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ExportSummary {
    pub entries_exported: usize,
    pub snippets_exported: usize,
    pub images_exported: usize,
}

#[derive(Debug, Clone, Default)]
pub struct ImportSummary {
    pub entries_imported: usize,
    pub duplicates_skipped: usize,
    pub snippets_imported: usize,
}

pub fn export_to_file(
    db: &Database,
    dest_path: &Path,
    include_images: bool,
    allow_overwrite: bool,
    workspace_id: Option<i64>,
) -> Result<ExportSummary, String> {
    if dest_path.exists() && !allow_overwrite {
        return Err(format!(
            "Refusing to overwrite existing file: {}",
            dest_path.display()
        ));
    }

    let folders = db.list_folders().map_err(|e| e.to_string())?;
    let tags = db.list_tags().map_err(|e| e.to_string())?;
    let snippets = db
        .list_snippets(None, workspace_id)
        .map_err(|e| e.to_string())?;

    let folder_map: HashMap<i64, String> = folders.iter().map(|f| (f.id, f.name.clone())).collect();

    let mut all_entries = Vec::new();
    let mut offset = 0usize;
    let page_size = 200usize;
    loop {
        let page = db
            .query_entries(&SearchQuery {
                workspace_id,
                limit: page_size,
                offset,
                ..Default::default()
            })
            .map_err(|e| e.to_string())?;
        if page.is_empty() {
            break;
        }
        offset += page.len();
        all_entries.extend(page);
    }

    let mut summary = ExportSummary {
        entries_exported: all_entries.len(),
        snippets_exported: snippets.len(),
        images_exported: 0,
    };

    let mut export_entries = Vec::with_capacity(all_entries.len());
    for entry in all_entries {
        let image_base64 = if include_images {
            if let Some(img) = &entry.image {
                if let Ok(bytes) = db.image_store().read_original(&img.original_path) {
                    summary.images_exported += 1;
                    Some(STANDARD.encode(bytes))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        export_entries.push(ExportEntry {
            content_type: entry.content_type,
            text_content: entry.text_content,
            content_hash: entry.content_hash,
            folder_name: entry
                .folder_id
                .and_then(|fid| folder_map.get(&fid).cloned()),
            tag_names: entry.tags.into_iter().map(|t| t.name).collect(),
            source_app: entry.source_app,
            is_pinned: entry.is_pinned,
            is_favorite: entry.is_favorite,
            access_count: entry.access_count,
            created_at: entry.created_at,
            updated_at: entry.updated_at,
            mime_type: entry.mime_type,
            image_base64,
        });
    }

    let bundle = ExportBundle {
        format_version: 2,
        exported_at: Utc::now(),
        folders,
        tags,
        snippets,
        entries: export_entries,
    };

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let tmp_path = dest_path.with_extension("tmp");
    let json = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?;
    fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, dest_path).map_err(|e| e.to_string())?;

    Ok(summary)
}

pub fn import_from_file(db: &Database, src_path: &Path) -> Result<ImportSummary, String> {
    let raw = fs::read_to_string(src_path).map_err(|e| format!("Failed to read file: {}", e))?;
    let bundle: ExportBundle =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid export format: {}", e))?;

    if bundle.format_version == 0 || bundle.format_version > 2 {
        return Err(format!(
            "Unsupported export format version: {}",
            bundle.format_version
        ));
    }

    let mut folder_id_by_name: HashMap<String, i64> = db
        .list_folders()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|f| (f.name.to_lowercase(), f.id))
        .collect();

    for f in &bundle.folders {
        let key = f.name.to_lowercase();
        if let std::collections::hash_map::Entry::Vacant(e) = folder_id_by_name.entry(key) {
            if let Ok(id) = db.create_folder(&f.name, &f.color) {
                e.insert(id);
            }
        }
    }

    let mut tag_id_by_name: HashMap<String, i64> = db
        .list_tags()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|t| (t.name.to_lowercase(), t.id))
        .collect();

    for t in &bundle.tags {
        let key = t.name.to_lowercase();
        if let std::collections::hash_map::Entry::Vacant(e) = tag_id_by_name.entry(key) {
            if let Ok(id) = db.create_tag(&t.name, &t.color) {
                e.insert(id);
            }
        }
    }

    let mut summary = ImportSummary::default();

    for s in &bundle.snippets {
        let ws = if s.workspace_id > 0 {
            s.workspace_id
        } else {
            1
        };
        if db
            .create_snippet(
                &s.name,
                &s.content,
                s.folder_id,
                &s.tags,
                ws,
                &s.abbreviation,
            )
            .is_ok()
        {
            summary.snippets_imported += 1;
        }
    }

    for item in bundle.entries {
        let entry_id_res: Result<Option<i64>, StorageError> = if item.content_type
            == ContentType::Image
        {
            if let Some(b64) = &item.image_base64 {
                if let Ok(bytes) = STANDARD.decode(b64) {
                    db.insert_image_entry(&bytes, &item.mime_type, item.source_app.as_deref(), 1)
                        .map(Some)
                } else {
                    Ok(None)
                }
            } else {
                Ok(None)
            }
        } else if let Some(text) = &item.text_content {
            db.insert_text_entry_with_options(
                item.content_type,
                text,
                &item.mime_type,
                item.source_app.as_deref(),
                DuplicateHandling::Ignore,
                false,
                1,
            )
        } else {
            Ok(None)
        };

        match entry_id_res {
            Ok(Some(eid)) => {
                summary.entries_imported += 1;
                if let Some(fname) = &item.folder_name {
                    if let Some(&fid) = folder_id_by_name.get(&fname.to_lowercase()) {
                        let _ = db.assign_entry_folder(eid, Some(fid));
                    }
                }
                for tname in &item.tag_names {
                    let tid = if let Some(&id) = tag_id_by_name.get(&tname.to_lowercase()) {
                        Some(id)
                    } else if let Ok(id) = db.create_tag(tname, "#A6DDB5") {
                        tag_id_by_name.insert(tname.to_lowercase(), id);
                        Some(id)
                    } else {
                        None
                    };
                    if let Some(id) = tid {
                        let _ = db.add_tag_to_entry(eid, id);
                    }
                }
                if item.is_pinned {
                    let _ = db.set_pinned(eid, true);
                }
                if item.is_favorite {
                    let _ = db.set_favorite(eid, true);
                }
            }
            Ok(None) => {
                summary.duplicates_skipped += 1;
            }
            Err(_) => {}
        }
    }

    Ok(summary)
}
