use image::ImageFormat;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImageStoreError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Image decode/encode error: {0}")]
    Image(#[from] image::ImageError),
    #[error("Unsupported image format: {0}")]
    UnsupportedFormat(String),
}

pub struct SavedImageFiles {
    pub sha256_hash: String,
    pub original_path: PathBuf,
    pub thumbnail_path: PathBuf,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_size: u64,
}

#[derive(Clone, Debug)]
pub struct ImageStore {
    originals_dir: PathBuf,
    thumbnails_dir: PathBuf,
}

impl ImageStore {
    pub fn new(base_data_dir: &Path) -> Result<Self, ImageStoreError> {
        let originals_dir = base_data_dir.join("images").join("originals");
        let thumbnails_dir = base_data_dir.join("images").join("thumbnails");
        fs::create_dir_all(&originals_dir)?;
        fs::create_dir_all(&thumbnails_dir)?;
        Ok(Self {
            originals_dir,
            thumbnails_dir,
        })
    }

    pub fn compute_sha256(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex::encode(hasher.finalize())
    }

    pub fn format_from_mime(mime: &str) -> Option<(ImageFormat, &'static str, &'static str)> {
        let base = mime.split(';').next().unwrap_or(mime).trim().to_lowercase();
        match base.as_str() {
            "image/png" | "image/x-png" => Some((ImageFormat::Png, "png", "image/png")),
            "image/jpeg" | "image/jpg" => Some((ImageFormat::Jpeg, "jpg", "image/jpeg")),
            "image/webp" => Some((ImageFormat::WebP, "webp", "image/webp")),
            "image/bmp" | "image/x-bmp" | "image/x-ms-bmp" => {
                Some((ImageFormat::Bmp, "bmp", "image/bmp"))
            }
            "image/gif" => Some((ImageFormat::Gif, "gif", "image/gif")),
            _ => None,
        }
    }

    pub fn save_image(
        &self,
        raw_bytes: &[u8],
        mime_hint: &str,
    ) -> Result<SavedImageFiles, ImageStoreError> {
        let guessed = image::guess_format(raw_bytes).ok();
        let (format, ext, canonical_mime) = Self::format_from_mime(mime_hint)
            .or(match guessed {
                Some(ImageFormat::Png) => Some((ImageFormat::Png, "png", "image/png")),
                Some(ImageFormat::Jpeg) => Some((ImageFormat::Jpeg, "jpg", "image/jpeg")),
                Some(ImageFormat::WebP) => Some((ImageFormat::WebP, "webp", "image/webp")),
                Some(ImageFormat::Bmp) => Some((ImageFormat::Bmp, "bmp", "image/bmp")),
                Some(ImageFormat::Gif) => Some((ImageFormat::Gif, "gif", "image/gif")),
                _ => None,
            })
            .ok_or_else(|| ImageStoreError::UnsupportedFormat(mime_hint.to_string()))?;

        let img = image::load_from_memory_with_format(raw_bytes, format)
            .or_else(|_| image::load_from_memory(raw_bytes))?;

        let width = img.width();
        let height = img.height();
        let rgba = img.to_rgba8();
        let mut hasher = Sha256::new();
        hasher.update(&width.to_le_bytes());
        hasher.update(&height.to_le_bytes());
        hasher.update(rgba.as_raw());
        let sha256_hash = hex::encode(hasher.finalize());

        let original_path = self.originals_dir.join(format!("{}.{}", sha256_hash, ext));
        let thumbnail_path = self
            .thumbnails_dir
            .join(format!("{}_thumb.png", sha256_hash));

        if !original_path.exists() {
            fs::write(&original_path, raw_bytes)?;
        }

        if !thumbnail_path.exists() {
            let thumb = img.thumbnail(240, 180);
            let mut thumb_buf = Cursor::new(Vec::new());
            thumb.write_to(&mut thumb_buf, ImageFormat::Png)?;
            fs::write(&thumbnail_path, thumb_buf.into_inner())?;
        }

        Ok(SavedImageFiles {
            sha256_hash,
            original_path,
            thumbnail_path,
            mime_type: canonical_mime.to_string(),
            width,
            height,
            byte_size: raw_bytes.len() as u64,
        })
    }

    pub fn delete_files(&self, original_path: &str, thumbnail_path: &str) {
        let _ = fs::remove_file(original_path);
        let _ = fs::remove_file(thumbnail_path);
    }

    pub fn read_original(&self, original_path: &str) -> Result<Vec<u8>, ImageStoreError> {
        Ok(fs::read(original_path)?)
    }
}
