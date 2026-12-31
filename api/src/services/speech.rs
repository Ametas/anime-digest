//! Синхронный по отношению к клиенту запрос распознавания. Без очереди в БД, истории и вызовов LLM.
use std::time::Duration;

use axum::body::Bytes;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{error::ApiError, state::AppState};

const LANGUAGES: [&str; 3] = ["ru", "en", "uk"];
const SAMPLE_RATE: u32 = 16_000;
const MAX_SECONDS: u32 = 30;
const PER_MINUTE: u32 = 10;
pub const MAX_BYTES: usize = (SAMPLE_RATE * MAX_SECONDS * 2) as usize;
pub const PCM_TYPE: &str = "application/octet-stream";

#[derive(Serialize, ToSchema)]
pub struct SpeechStatus {
    pub languages: Vec<String>,
    pub sample_rate_hz: u32,
    pub max_seconds: u32,
    pub requests_per_minute: u32,
}

#[derive(Deserialize, Serialize, ToSchema)]
pub struct Transcript {
    /// Черновик. Пустая строка, если распознать речь не удалось.
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct SpeechClient {
    http: Client,
    base: String,
}

fn unavailable() -> ApiError {
    ApiError::SourceUnavailable("speech recognition unavailable".into())
}

impl SpeechClient {
    pub fn new(base: Option<String>) -> anyhow::Result<Self> {
        // Без редиректов и системного HTTP-прокси: звук не должен покидать внутреннюю сеть.
        let http = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(15))
            .build()?;
        let base = base
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "http://asr:8080".into());
        let url = reqwest::Url::parse(&base)?;
        anyhow::ensure!(
            url.scheme() == "http"
                && matches!(url.host_str(), Some("asr" | "127.0.0.1" | "[::1]"))
                && url.username().is_empty()
                && url.password().is_none()
                && url.path() == "/"
                && url.query().is_none()
                && url.fragment().is_none(),
            "ASR_BASE_URL must point to the internal ASR service or loopback"
        );
        Ok(Self {
            http,
            base: base.trim_end_matches('/').into(),
        })
    }

    async fn request(&self, audio: Option<(&str, Bytes)>) -> Result<Vec<u8>, ApiError> {
        let request = match audio {
            None => self
                .http
                .get(format!("{}/ready", self.base))
                .timeout(Duration::from_secs(2)),
            Some((lang, bytes)) => self
                .http
                .post(format!("{}/transcribe", self.base))
                .query(&[("lang", lang)])
                .header("content-type", PCM_TYPE)
                .body(bytes),
        };
        let mut response = request.send().await.map_err(|_| unavailable())?;
        match response.status() {
            StatusCode::OK => (),
            StatusCode::TOO_MANY_REQUESTS => {
                return Err(ApiError::RateLimited {
                    retry_after_secs: 2,
                });
            }
            _ => return Err(unavailable()),
        }
        let mut data = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| unavailable())? {
            if data.len() + chunk.len() > 64 * 1024 {
                return Err(unavailable());
            }
            data.extend_from_slice(&chunk);
        }
        Ok(data)
    }
}

fn enabled(state: &AppState) -> Result<&SpeechClient, ApiError> {
    if !state.providers.config().speech_server.get() {
        return Err(ApiError::NotFound("not found".into()));
    }
    Ok(&state.config.speech)
}

pub async fn status(state: &AppState) -> Result<SpeechStatus, ApiError> {
    if enabled(state)?.request(None).await? != b"ok" {
        return Err(unavailable());
    }
    Ok(SpeechStatus {
        languages: LANGUAGES.map(String::from).to_vec(),
        sample_rate_hz: SAMPLE_RATE,
        max_seconds: MAX_SECONDS,
        requests_per_minute: PER_MINUTE,
    })
}

pub async fn transcribe(
    state: &AppState,
    user_id: i64,
    lang: &str,
    content_type: &str,
    pcm: Bytes,
) -> Result<Transcript, ApiError> {
    let client = enabled(state)?;
    if content_type != PCM_TYPE
        || !LANGUAGES.contains(&lang)
        || pcm.is_empty()
        || pcm.len() > MAX_BYTES
        || !pcm.len().is_multiple_of(2)
    {
        return Err(ApiError::invalid(
            "expected PCM16LE mono 16000 Hz and a supported language",
        ));
    }
    state
        .limiter
        .check("speech", &user_id.to_string(), PER_MINUTE)
        .await?;
    let data = client.request(Some((lang, pcm))).await?;
    serde_json::from_slice(&data).map_err(|_| unavailable())
}
