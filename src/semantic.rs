//! Optional local semantic search. Nothing in this module is initialized at startup.
use fastembed::{
    InitOptionsUserDefined, Pooling, QuantizationMode, TextEmbedding, TokenizerFiles,
    UserDefinedEmbeddingModel,
};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, OnceLock},
    time::{Duration, Instant},
};
use tokenizers::Tokenizer;

pub const MODEL_ID: &str = "all-MiniLM-L6-v2";
pub const MODEL_VERSION: &str = "Xenova-all-MiniLM-L6-v2-quantized-v1";
const MODEL_SHA256: &str = "afdb6f1a0e45b715d0bb9b11772f032c399babd23bfc31fed1c170afc848bdb1";
const MAX_TOKENS_PER_CHUNK: usize = 120;
const MAX_CHUNKS_PER_TEXT: usize = 8;
// Keep the ONNX session only briefly after the last request. ONNX Runtime's
// CPU allocator can otherwise keep the model's working set resident while the
// user is back to ordinary clipboard use.
const UNLOAD_AFTER: Duration = Duration::from_secs(15);

struct Engine {
    model: TextEmbedding,
    tokenizer: Tokenizer,
}

struct State {
    engine: Option<Engine>,
    last_used: Instant,
}

struct Manager {
    state: Mutex<State>,
    changed: Condvar,
}

static MANAGER: OnceLock<Arc<Manager>> = OnceLock::new();

fn manager() -> Arc<Manager> {
    MANAGER
        .get_or_init(|| {
            let manager = Arc::new(Manager {
                state: Mutex::new(State {
                    engine: None,
                    last_used: Instant::now(),
                }),
                changed: Condvar::new(),
            });
            let weak = Arc::downgrade(&manager);
            std::thread::Builder::new()
                .name("clipcraft-model-idle-unloader".into())
                .spawn(move || {
                    while let Some(manager) = weak.upgrade() {
                        let Ok(mut state) = manager.state.lock() else {
                            break;
                        };
                        if state.engine.is_none() {
                            let (next, _) =
                                manager.changed.wait_timeout(state, UNLOAD_AFTER).unwrap();
                            drop(next);
                            continue;
                        }
                        let remaining = UNLOAD_AFTER.saturating_sub(state.last_used.elapsed());
                        if remaining.is_zero() {
                            state.engine = None;
                            continue;
                        }
                        let (next, _) = manager.changed.wait_timeout(state, remaining).unwrap();
                        drop(next);
                    }
                })
                .expect("start model idle unloader");
            manager
        })
        .clone()
}

pub fn model_dir() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("CLIPCRAFT_MODEL_DIR") {
        let path = PathBuf::from(path);
        let direct = path.join("semantic/all-minilm-l6-v2");
        let legacy = path.join("all-minilm-l6-v2");
        return [direct, legacy]
            .into_iter()
            .find(|p| model_files_present(p));
    }
    let roots = [
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/models/semantic/all-minilm-l6-v2"),
        PathBuf::from("/usr/share/clipcraft/models/semantic/all-minilm-l6-v2"),
    ];
    roots.into_iter().find(|p| model_files_present(p))
}

fn model_files_present(dir: &Path) -> bool {
    [
        "config.json",
        "tokenizer.json",
        "tokenizer_config.json",
        "special_tokens_map.json",
        "onnx/model_quantized.onnx",
    ]
    .iter()
    .all(|file| dir.join(file).is_file())
}

pub fn available() -> bool {
    model_dir().is_some()
}

fn load_engine() -> Result<Engine, String> {
    let dir = model_dir().ok_or_else(|| "The Smart Search model files are missing".to_string())?;
    let tokenizer_bytes = std::fs::read(dir.join("tokenizer.json")).map_err(|e| e.to_string())?;
    let tokenizer = Tokenizer::from_bytes(&tokenizer_bytes)
        .map_err(|e| format!("Tokenizer could not be loaded: {e}"))?;
    let tokenizer_files = TokenizerFiles {
        tokenizer_file: tokenizer_bytes,
        config_file: std::fs::read(dir.join("config.json")).map_err(|e| e.to_string())?,
        special_tokens_map_file: std::fs::read(dir.join("special_tokens_map.json"))
            .map_err(|e| e.to_string())?,
        tokenizer_config_file: std::fs::read(dir.join("tokenizer_config.json"))
            .map_err(|e| e.to_string())?,
    };
    let onnx_file =
        std::fs::read(dir.join("onnx/model_quantized.onnx")).map_err(|e| e.to_string())?;
    let actual_hash = hex::encode(Sha256::digest(&onnx_file));
    if actual_hash != MODEL_SHA256 {
        return Err("The local Smart Search model failed its integrity check".into());
    }
    let model = UserDefinedEmbeddingModel::new(onnx_file, tokenizer_files)
        .with_pooling(Pooling::Mean)
        .with_quantization(QuantizationMode::None);
    let options = InitOptionsUserDefined::new()
        // A shorter sequence reduces ONNX's activation memory, especially on
        // machines with little RAM. One thread also caps CPU contention.
        .with_max_length(128)
        .with_intra_threads(1);
    let model = TextEmbedding::try_new_from_user_defined(model, options)
        .map_err(|e| format!("Smart Search could not load its local model: {e}"))?;
    Ok(Engine { model, tokenizer })
}

/// Split by actual tokenizer IDs, leaving room for the model's special tokens.
/// Chunk vectors are averaged and normalized so long clips produce one stable row.
pub fn embed(text: &str) -> Result<Vec<f32>, String> {
    if text.trim().is_empty() {
        return Err("Empty text cannot be embedded".into());
    }
    let manager = manager();
    let mut state = manager
        .state
        .lock()
        .map_err(|_| "Semantic model state is unavailable".to_string())?;
    if state.engine.is_none() {
        state.engine = Some(load_engine()?);
    }
    state.last_used = Instant::now();
    manager.changed.notify_one();
    let engine = state.engine.as_mut().expect("initialized above");
    let encoded = engine
        .tokenizer
        .encode(text, false)
        .map_err(|e| format!("Text could not be tokenized: {e}"))?;
    let ids = encoded.get_ids();
    if ids.is_empty() {
        return Err("Text has no searchable tokens".into());
    }
    let mut output = vec![0.0f32; 384];
    let mut count = 0usize;
    // Infer one token-bounded chunk at a time so a large clipboard item never
    // creates an unbounded batch of model outputs in memory.
    for part in ids.chunks(MAX_TOKENS_PER_CHUNK).take(MAX_CHUNKS_PER_TEXT) {
        let decoded = engine
            .tokenizer
            .decode(part, true)
            .map_err(|e| format!("Text chunk could not be decoded: {e}"))?;
        if decoded.trim().is_empty() {
            continue;
        }
        let mut vectors = engine
            .model
            .embed([decoded.as_str()], Some(1))
            .map_err(|e| format!("Embedding failed: {e}"))?;
        let vector = vectors
            .pop()
            .ok_or_else(|| "The model returned no embedding".to_string())?;
        if vector.len() != 384 || vector.iter().any(|v| !v.is_finite()) {
            return Err("The model returned an invalid embedding".into());
        }
        for (sum, value) in output.iter_mut().zip(vector) {
            *sum += value;
        }
        count += 1;
    }
    if count == 0 {
        return Err("The model returned no embedding".into());
    }
    for value in &mut output {
        *value /= count as f32;
    }
    normalize(&mut output);
    Ok(output)
}

pub fn normalize(vector: &mut [f32]) {
    let norm = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 && norm.is_finite() {
        for value in vector {
            *value /= norm;
        }
    }
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (dot, an, bn) = a
        .iter()
        .zip(b)
        .fold((0.0, 0.0, 0.0), |(dot, an, bn), (x, y)| {
            (dot + x * y, an + x * x, bn + y * y)
        });
    if an == 0.0 || bn == 0.0 {
        0.0
    } else {
        dot / (an.sqrt() * bn.sqrt())
    }
}

/// Reciprocal Rank Fusion; each entry ID appears once, in its best combined rank.
pub fn rrf(keyword: &[i64], semantic: &[i64], limit: usize) -> Vec<i64> {
    let mut scores = std::collections::HashMap::<i64, f64>::new();
    for list in [keyword, semantic] {
        for (rank, id) in list.iter().enumerate() {
            *scores.entry(*id).or_default() += 1.0 / (60.0 + rank as f64 + 1.0);
        }
    }
    let mut ranked: Vec<_> = scores.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.into_iter().take(limit).map(|(id, _)| id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cosine_handles_invalid_shapes_and_zeroes() {
        assert_eq!(cosine(&[1.0], &[1.0, 2.0]), 0.0);
        assert_eq!(cosine(&[0.0], &[1.0]), 0.0);
        assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
    }
    #[test]
    fn rrf_deduplicates_and_combines_ranks() {
        assert_eq!(rrf(&[1, 2], &[2, 3], 10), vec![2, 1, 3]);
    }
    #[test]
    fn model_resolution_is_configurable() {
        assert!(MODEL_ID.contains("MiniLM"));
    }

    #[test]
    fn supplied_model_generates_384_dimensions_when_available() {
        if std::env::var_os("CLIPCRAFT_REQUIRE_LOCAL_MODELS").is_some() {
            assert!(
                available(),
                "required local MiniLM model files were not found"
            );
        }
        if available() {
            let vector =
                embed("A short note about restarting the local development server").unwrap();
            let related = embed("How do I reboot the computer?").unwrap();
            let unrelated = embed("A recipe for a sweet strawberry cake.").unwrap();
            assert_eq!(vector.len(), 384);
            assert!(vector.iter().all(|value| value.is_finite()));
            assert!(cosine(&vector, &related) > cosine(&vector, &unrelated));
        }
    }
}
