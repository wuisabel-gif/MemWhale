//! Pluggable text embedding — so similarity can be *semantic*, not just lexical.
//!
//! Local-first: the default real implementation talks to **Ollama** on
//! `localhost` (e.g. `nomic-embed-text`), which is part of the user's machine —
//! no external API. When no embedder is configured (or it fails), the scorer
//! falls back to lexical term overlap, so retrieval always works offline.

/// Anything that can turn text into a vector.
pub trait Embedder: Send + Sync {
    fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>>;
    fn name(&self) -> &str;
}

/// Cosine similarity in `[0,1]` (negatives clamped to 0 — we only care about
/// "how related," not "how opposite").
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || b.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    // Accumulate in f64 so even the largest finite f32 can be squared.
    let (mut dot, mut na, mut nb) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..a.len() {
        let (x, y) = (f64::from(a[i]), f64::from(b[i]));
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if !dot.is_finite() || na == 0.0 || nb == 0.0 {
        0.0
    } else {
        (dot / (na.sqrt() * nb.sqrt())).clamp(0.0, 1.0) as f32
    }
}

/// Encode an embedding as little-endian f32 bytes (for caching as a SQLite BLOB).
pub fn vec_to_bytes(v: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * 4);
    for f in v {
        out.extend_from_slice(&f.to_le_bytes());
    }
    out
}

/// Decode little-endian f32 bytes back into an embedding. Returns an empty vec
/// for misaligned data or non-finite components so the cache can refill it.
pub fn bytes_to_vec(b: &[u8]) -> Vec<f32> {
    if !b.len().is_multiple_of(4) {
        return Vec::new();
    }
    let vector: Vec<f32> = b
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if vector.iter().all(|x| x.is_finite()) {
        vector
    } else {
        Vec::new()
    }
}

/// Local-first embedder backed by Ollama's `/api/embeddings`.
/// Run e.g. `ollama pull nomic-embed-text` first.
///
/// Behind the off-by-default `embeddings` feature (it's the only thing here that
/// makes a network call, via `ureq`). The pure helpers above — [`cosine`],
/// [`vec_to_bytes`], [`bytes_to_vec`], and the [`Embedder`] trait — are always
/// available, so a caller can supply precomputed embeddings without the feature.
#[cfg(feature = "embeddings")]
pub struct OllamaEmbedder {
    endpoint: String,
    model: String,
}

#[cfg(feature = "embeddings")]
impl OllamaEmbedder {
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            endpoint: "http://localhost:11434".into(),
            model: model.into(),
        }
    }

    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = endpoint.into();
        self
    }
}

#[cfg(feature = "embeddings")]
impl Default for OllamaEmbedder {
    fn default() -> Self {
        Self::new("nomic-embed-text")
    }
}

#[cfg(feature = "embeddings")]
impl Embedder for OllamaEmbedder {
    fn name(&self) -> &str {
        "ollama"
    }

    fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>> {
        let url = format!("{}/api/embeddings", self.endpoint);
        let mut resp = ureq::post(&url)
            .config()
            .timeout_global(Some(std::time::Duration::from_secs(10)))
            .build()
            .send_json(serde_json::json!({ "model": self.model, "prompt": text }))
            .map_err(|e| anyhow::anyhow!("ollama request failed: {e}"))?;
        let body: serde_json::Value = resp
            .body_mut()
            .read_json()
            .map_err(|e| anyhow::anyhow!("ollama response not JSON: {e}"))?;
        parse_embedding(body)
    }
}

#[cfg(feature = "embeddings")]
fn parse_embedding(body: serde_json::Value) -> anyhow::Result<Vec<f32>> {
    // Dropping one invalid element would shift every following dimension.
    #[derive(serde::Deserialize)]
    struct Reply {
        embedding: Vec<f32>,
    }
    let Reply { embedding } = serde_json::from_value(body)
        .map_err(|_| anyhow::anyhow!("invalid Ollama embedding response"))?;
    anyhow::ensure!(
        embedding.iter().all(|x| x.is_finite()) && embedding.iter().any(|&x| x != 0.0),
        "Ollama returned an unusable embedding"
    );
    Ok(embedding)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_basics() {
        assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-6);
        assert_eq!(cosine(&[], &[1.0]), 0.0);
        assert_eq!(cosine(&[1.0, 2.0], &[1.0]), 0.0); // dim mismatch
    }

    #[cfg(feature = "embeddings")]
    #[test]
    fn ollama_vectors_are_accepted_or_rejected_as_a_whole() {
        use serde_json::json;
        for bad in [
            json!(null),
            json!([]),
            json!([0, 0]),
            json!([1, null, 2]),
            json!([1, "2", 3]),
            json!([1e100]),
        ] {
            assert!(parse_embedding(json!({"embedding": bad})).is_err());
        }
        assert_eq!(
            parse_embedding(json!({"embedding":[0, -0.25, 1]})).unwrap(),
            [0., -0.25, 1.]
        );
    }

    #[test]
    fn broken_vectors_cannot_poison_the_cache_or_ranking() {
        for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            let vector = [bad, 1.0];
            assert!(bytes_to_vec(&vec_to_bytes(&vector)).is_empty());
            assert_eq!(cosine(&vector, &[1., 0.]), 0.0);
        }
        assert_eq!(cosine(&[f32::MAX], &[f32::MAX]), 1.0);
    }

    #[test]
    fn vec_bytes_roundtrip() {
        let v = vec![0.0f32, 1.5, -2.25, 3.125e9, f32::MIN];
        assert_eq!(bytes_to_vec(&vec_to_bytes(&v)), v);
        assert_eq!(vec_to_bytes(&v).len(), v.len() * 4);
        // corrupt length -> empty, no panic
        assert!(bytes_to_vec(&[1, 2, 3]).is_empty());
        assert!(bytes_to_vec(&[]).is_empty());
    }
}
