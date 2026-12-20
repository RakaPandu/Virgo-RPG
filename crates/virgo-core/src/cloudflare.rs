use crate::error::VirgoError;
use base64::Engine as _;
use reqwest::header::CONTENT_TYPE;
use reqwest::Client;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

pub const CLOUDFLARE_BASE_URL: &str = "https://api.cloudflare.com/client/v4";
pub const DEFAULT_CLOUDFLARE_IMAGE_MODEL: &str = "@cf/black-forest-labs/flux-2-klein-9b";
const MAX_PROMPT_CHARS: usize = 1800;

/// SAPA-aligned Cloudflare Workers AI model fallback chain.
pub const CLOUDFLARE_FALLBACK_MODELS: [&str; 3] = [
    "@cf/black-forest-labs/flux-2-klein-9b",
    "@cf/leonardo/lucid-origin",
    "@cf/black-forest-labs/flux-1-schnell",
];

pub enum CloudflarePayload {
    Json(Value),
    Multipart { boundary: String, body: Vec<u8> },
}

pub fn sanitize_image_prompt(prompt: &str) -> String {
    const STRIP_PHRASES: [&str; 6] = [
        "strictly sfw",
        "(18+ years old)",
        "18+ years old",
        "non-explicit",
        "non explicit",
        "sfw",
    ];
    let mut text = prompt.trim().to_string();
    for phrase in STRIP_PHRASES {
        loop {
            let Some(pos) = text.to_ascii_lowercase().find(phrase) else {
                break;
            };
            text.replace_range(pos..pos + phrase.len(), ",");
        }
    }
    let cleaned = text
        .split(',')
        .map(|part| part.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    cleaned.chars().take(MAX_PROMPT_CHARS).collect()
}

pub fn build_payload(model: &str, prompt: &str) -> CloudflarePayload {
    let lower = model.to_ascii_lowercase();
    if lower.contains("flux-2") {
        let boundary = format!("----VirgoBoundary{}", Uuid::new_v4().simple());
        let mut fields = vec![
            ("prompt", prompt.to_string()),
            ("width", "768".to_string()),
            ("height", "512".to_string()),
        ];
        if lower.contains("flux-2-dev") {
            fields.push(("steps", "20".to_string()));
        }
        let mut body = Vec::new();
        for (name, val) in fields {
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n"
                )
                .as_bytes(),
            );
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        CloudflarePayload::Multipart { boundary, body }
    } else if lower.contains("leonardo") {
        CloudflarePayload::Json(json!({
            "prompt": prompt,
            "guidance": 7,
            "width": 768,
            "height": 512,
            "num_steps": 25
        }))
    } else if lower.contains("flux") {
        CloudflarePayload::Json(json!({ "prompt": prompt, "steps": 8 }))
    } else {
        CloudflarePayload::Json(json!({ "prompt": prompt }))
    }
}

pub fn prompt_cache_path(cache_root: &Path, module_id: &str, prompt: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(prompt.as_bytes());
    let digest = hasher.finalize();
    let hex_str: String = digest.iter().take(12).map(|b| format!("{b:02x}")).collect();
    cache_root.join(module_id).join(format!("{hex_str}.png"))
}

pub struct CloudflareImageClient {
    http: Client,
}

impl Default for CloudflareImageClient {
    fn default() -> Self {
        Self::new()
    }
}

impl CloudflareImageClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    pub async fn generate_and_cache(
        &self,
        account_id: &str,
        api_token: &str,
        primary_model: &str,
        prompt: &str,
        cache_root: &Path,
        module_id: &str,
    ) -> Result<PathBuf, VirgoError> {
        let clean_prompt = sanitize_image_prompt(prompt);
        let cache_file = prompt_cache_path(cache_root, module_id, &clean_prompt);
        if cache_file.exists() {
            return Ok(cache_file);
        }

        if account_id.trim().is_empty() || api_token.trim().is_empty() {
            return Err(VirgoError::ImageGen(
                "Cloudflare Account ID and API Token are required".to_string(),
            ));
        }

        let mut candidates = vec![if primary_model.trim().is_empty() {
            DEFAULT_CLOUDFLARE_IMAGE_MODEL.to_string()
        } else {
            primary_model.trim().to_string()
        }];
        for fb in CLOUDFLARE_FALLBACK_MODELS {
            if !candidates.iter().any(|c| c == fb) {
                candidates.push(fb.to_string());
            }
        }

        let mut last_err = String::new();
        for model in candidates {
            let url = format!(
                "{CLOUDFLARE_BASE_URL}/accounts/{}/ai/run/{model}",
                account_id.trim()
            );
            let mut req = self
                .http
                .post(&url)
                .bearer_auth(api_token.trim());
            req = match build_payload(&model, &clean_prompt) {
                CloudflarePayload::Json(v) => req.json(&v),
                CloudflarePayload::Multipart { boundary, body } => req
                    .header(CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                    .body(body),
            };

            match req.send().await {
                Ok(resp) if resp.status().is_success() => {
                    let bytes = extract_image_bytes(resp).await?;
                    if let Some(parent) = cache_file.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(&cache_file, bytes)?;
                    return Ok(cache_file);
                }
                Ok(resp) => {
                    let status = resp.status();
                    let body = resp.text().await.unwrap_or_default();
                    last_err = format!("{model} HTTP {status}: {}", body.chars().take(120).collect::<String>());
                }
                Err(e) => {
                    last_err = format!("{model} error: {e}");
                }
            }
        }

        Err(VirgoError::ImageGen(format!(
            "All Cloudflare image models failed. Last error: {last_err}"
        )))
    }
}

async fn extract_image_bytes(resp: reqwest::Response) -> Result<Vec<u8>, VirgoError> {
    let content_type = resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    if content_type.starts_with("image/") || content_type.contains("octet-stream") {
        return Ok(resp.bytes().await?.to_vec());
    }

    let text = resp.text().await?;
    let val: Value = serde_json::from_str(&text)
        .map_err(|_| VirgoError::ImageGen("Unexpected non-image response from Cloudflare".to_string()))?;
    let b64 = val
        .pointer("/result/image")
        .and_then(Value::as_str)
        .ok_or_else(|| VirgoError::ImageGen("Missing result.image in Cloudflare JSON".to_string()))?;
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| VirgoError::ImageGen(format!("Invalid base64 image: {e}")))
}

pub fn dir_size_bytes(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += dir_size_bytes(&p);
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}
