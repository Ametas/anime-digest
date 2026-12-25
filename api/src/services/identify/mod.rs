//! «Что за аниме»: поиск тайтла по кадру через поисковый сервис (trace.moe). Проект и условия — `docs/identify-design.md`, `docs/sources-policy.md`. Функция за переключателем
//! `identify` (по умолчанию выключена). Кадр не хранится: уходит сервису и забывается, у нас остаётся только ответ сервиса по хешу кадра на сутки.

pub mod client;
pub mod config;
pub mod rank;

use redis::AsyncCommands;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use utoipa::ToSchema;

use self::{
    client::RawHit,
    rank::{Confidence, Ranked},
};
use crate::{
    error::ApiError,
    services::catalog::{
        brief::{TitleBrief, TitleBriefRow},
        personal,
        source_search::hidden_by_id,
    },
    state::AppState,
};

/// Наибольший размер кадра, байт.
pub const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;

/// Тип изображения по первым байтам (расширению и заголовку запроса не верим); `None` — не изображение.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IdentifyItem {
    /// `sure` — уверенно, `maybe` — возможно.
    pub confidence: String,
    /// Совпадение сцены с кадром, 0…1.
    pub similarity: f64,
    /// Серия (текстом: бывают «OVA» и дробные номера).
    pub episode: Option<String>,
    /// Секунда сцены в серии.
    pub at_seconds: Option<i64>,
    /// Название у поискового сервиса (запасное, если тайтла нет в каталоге).
    pub name: String,
    /// Тайтл каталога; `null` — в каталоге его нет (или он ещё не проверен): найти можно поиском по названию.
    pub title: Option<TitleBrief>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IdentifyResponse {
    /// `found`, `ambiguous` (два тайтла почти равны), `not_found`.
    pub status: String,
    pub items: Vec<IdentifyItem>,
    /// Кадр был обрезан на устройстве (убраны подписи и интерфейс плеера).
    pub cropped: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IdentifyStatus {
    /// Поисков по кадру в сутки на пользователя.
    pub per_day: i64,
    /// Сколько осталось сегодня.
    pub left: i64,
    /// Наибольший размер кадра, байт.
    pub max_bytes: i64,
}

fn day_key(state: &AppState, user_id: i64) -> String {
    format!("{}identify:day:{user_id}", state.config.rate.prefix)
}

/// Квота пользователя на сутки: считаются только запросы к сервису (ответ из кеша бесплатный). `Err(секунды)` — исчерпана.
async fn take_quota(state: &AppState, user_id: i64) -> Result<(), u64> {
    const SCRIPT: &str = "local n = redis.call('INCR', KEYS[1])
        if n == 1 then redis.call('EXPIRE', KEYS[1], tonumber(ARGV[1])) end
        return {n, redis.call('TTL', KEYS[1])}";
    let limit = i64::from(state.config.identify.user_per_day);
    if limit == 0 {
        return Ok(());
    }
    let mut conn = state.redis.clone();
    let res: Result<(i64, i64), _> = redis::Script::new(SCRIPT)
        .key(day_key(state, user_id))
        .arg(86_400)
        .invoke_async(&mut conn)
        .await;
    match res {
        Ok((n, ttl)) if n > limit => Err(ttl.max(1) as u64),
        _ => Ok(()),
    }
}

pub async fn status(state: &AppState, user_id: i64) -> IdentifyStatus {
    let per_day = i64::from(state.config.identify.user_per_day);
    let mut conn = state.redis.clone();
    let used: i64 = conn
        .get::<_, Option<i64>>(day_key(state, user_id))
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    IdentifyStatus {
        per_day,
        left: if per_day == 0 {
            i64::MAX
        } else {
            (per_day - used).max(0)
        },
        max_bytes: MAX_IMAGE_BYTES as i64,
    }
}

#[derive(FromRow)]
struct CatalogRow {
    mal_id: i64,
    ok: bool,
    #[sqlx(flatten)]
    title: TitleBriefRow,
}

/// Тайтлы каталога по id MAL: видимые (`visible!`) и признак «в БД есть, но показывать нельзя» (взрослый, скрытый, ещё не проверенный).
async fn catalog(
    state: &AppState,
    ids: &[i64],
) -> Result<std::collections::HashMap<i64, Option<TitleBrief>>, ApiError> {
    let rows: Vec<CatalogRow> = sqlx::query_as(concat!(
        "select t.mal_id, ",
        visible!("t"),
        " as ok, ",
        title_brief_cols!("t"),
        " from catalog.titles t where t.mal_id = any($1) order by t.id"
    ))
    .bind(ids)
    .fetch_all(&state.db)
    .await?;
    let mut out = std::collections::HashMap::new();
    for r in rows {
        let slot = out.entry(r.mal_id).or_insert(None);
        if r.ok && slot.is_none() {
            *slot = Some(TitleBrief::from(r.title));
        }
    }
    Ok(out)
}

async fn hits_of(
    state: &AppState,
    user_id: i64,
    image: Vec<u8>,
    content_type: &'static str,
) -> Result<Vec<RawHit>, ApiError> {
    let cfg = &state.config.identify;
    let key = format!(
        "{}identify:hits:{}",
        state.config.rate.prefix,
        hex(&Sha256::digest(&image))
    );
    let mut conn = state.redis.clone();
    if let Ok(Some(raw)) = conn.get::<_, Option<String>>(&key).await
        && let Ok(hits) = serde_json::from_str::<Vec<RawHit>>(&raw)
    {
        return Ok(hits);
    }
    take_quota(state, user_id)
        .await
        .map_err(|retry_after_secs| ApiError::RateLimited { retry_after_secs })?;
    let hits = client::search(
        cfg,
        &state.redis,
        &state.config.rate.prefix,
        image,
        content_type,
    )
    .await?;
    if let Ok(raw) = serde_json::to_string(&hits) {
        let _: redis::RedisResult<()> = conn.set_ex(&key, raw, cfg.cache_secs).await;
    }
    Ok(hits)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn item(r: Ranked, title: Option<TitleBrief>) -> IdentifyItem {
    IdentifyItem {
        confidence: match r.confidence {
            Confidence::Sure => "sure",
            Confidence::Maybe => "maybe",
        }
        .to_string(),
        similarity: (r.group.similarity * 1000.0).round() / 1000.0,
        episode: r.group.episode,
        at_seconds: r.group.at_seconds,
        name: r.group.name,
        title,
    }
}

/// Ищет тайтл по кадру. Кадр проверен по содержимому; взрослые и скрытые тайтлы не показываются (`not_found`, название не раскрывается).
pub async fn identify(
    state: &AppState,
    user_id: i64,
    image: Vec<u8>,
    cropped: bool,
) -> Result<IdentifyResponse, ApiError> {
    if image.is_empty() || image.len() > MAX_IMAGE_BYTES {
        return Err(ApiError::invalid("the image must be up to 10 MB"));
    }
    let content_type = sniff(&image)
        .ok_or_else(|| ApiError::invalid("only JPEG, PNG, WebP and GIF images are accepted"))?;
    let hits = hits_of(state, user_id, image, content_type).await?;
    let verdict = rank::rank(&hits);
    let ids: Vec<i64> = verdict
        .items
        .iter()
        .filter_map(|r| r.group.mal_id)
        .collect();
    let known = if ids.is_empty() {
        Default::default()
    } else {
        catalog(state, &ids).await?
    };
    // каталог тайтла не знает: сервис кадров отмечает только хентай, поэтому спрашиваем общее правило
    let unknown = ids.iter().filter(|id| !known.contains_key(id));
    let (hidden, _) = hidden_by_id(state, unknown.map(i64::to_string).collect()).await;
    // тайтл есть в БД, но показывать нельзя (взрослый, скрытый, не проверен): не показываем и не называем
    let mut items: Vec<IdentifyItem> = verdict
        .items
        .into_iter()
        .filter_map(|r| match r.group.mal_id.and_then(|m| known.get(&m)) {
            Some(None) => None,
            Some(Some(t)) => {
                let t = t.clone();
                Some(item(r, Some(t)))
            }
            None if r
                .group
                .mal_id
                .is_some_and(|m| hidden.get(&m.to_string()) == Some(&true)) =>
            {
                None
            }
            None => Some(item(r, None)),
        })
        .collect();
    let briefs: Vec<&mut TitleBrief> = items.iter_mut().filter_map(|i| i.title.as_mut()).collect();
    personal::decorate_briefs(&state.db, state.providers.config(), user_id, briefs).await?;
    let status = if items.is_empty() {
        "not_found"
    } else if verdict.ambiguous {
        "ambiguous"
    } else {
        "found"
    };
    Ok(IdentifyResponse {
        status: status.to_string(),
        items,
        cropped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_type_is_read_from_the_content() {
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0, 0]), Some("image/jpeg"));
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n"), Some("image/png"));
        assert_eq!(sniff(b"GIF89a"), Some("image/gif"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"<html>"), None);
        assert_eq!(sniff(b""), None);
    }
}
