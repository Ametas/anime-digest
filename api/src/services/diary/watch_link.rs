//! Ссылка «где смотрел» у записи дневника и проверка сайтов модераторами.
//!
//! Ссылка сохраняется сразу, проверка её не блокирует. Вердикт хранится по сайту (хосту), а не по ссылке: решили один раз — действует для всех
//! ссылок на этот хост. Отклонённый сайт — чёрный список: все ссылки на него молча удаляются, новые не принимаются (`409`, `site_rejected`).
//! Новый хост порождает событие `moderation.site_review` (стрим `events.moderation`), его читает бот модерации и присылает
//! админам чата с топиками две кнопки. Правила разбора адреса живут здесь, в одном месте ([`parse`]). Ссылка видна только владельцу: друзьям
//! не показывается (как и заметки).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;
use url::{Host, Url};
use utoipa::ToSchema;

use crate::{
    error::ApiError,
    services::{
        dubs,
        events::{self, topic},
    },
};

/// Предел длины адреса (совпадает с `CHECK` в БД).
const MAX_URL_LEN: usize = 500;

/// Разобранный адрес: что сохраняем и по какому хосту решает модерация.
#[derive(Debug, PartialEq, Eq)]
pub struct Parsed {
    pub url: String,
    pub host: String,
}

/// Привести введённое пользователем к адресу, который можно сохранить. Без схемы подставляем `https://`. Допустимы только `http`/`https`,
/// доменное имя с точкой (не IP, не `localhost`), без логина и пароля, без нестандартного порта; фрагмент (`#…`) отбрасывается.
/// Хост для модерации — в нижнем регистре, без префикса `www.`.
pub fn parse(raw: &str) -> Result<Parsed, ApiError> {
    let bad = |why: &str| ApiError::invalid(format!("invalid link: {why}"));
    let raw = raw.trim();
    if raw.is_empty() || raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad("empty or contains spaces"));
    }
    let with_scheme = if raw.contains("://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    let mut url = Url::parse(&with_scheme).map_err(|_| bad("not a valid address"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(bad("only http and https are allowed"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(bad("login and password in the address are not allowed"));
    }
    if url.port().is_some() {
        return Err(bad("custom ports are not allowed"));
    }
    let host = match url.host() {
        Some(Host::Domain(d)) => d.trim_end_matches('.').to_lowercase(),
        _ => return Err(bad("a domain name is required")),
    };
    if !host.contains('.') || host.ends_with(".local") || host.ends_with(".internal") {
        return Err(bad("a public domain name is required"));
    }
    url.set_fragment(None);
    let url = url.to_string();
    if url.len() > MAX_URL_LEN {
        return Err(bad("too long"));
    }
    Ok(Parsed {
        url,
        host: host.strip_prefix("www.").unwrap_or(&host).to_string(),
    })
}

/// Ссылка записи дневника и вердикт по её сайту.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct WatchLink {
    pub url: String,
    pub host: String,
    /// `pending` — сайт ещё не проверен, `approved` — одобрен. Ссылки отклонённых сайтов не хранятся (см. [`decide`]).
    pub status: String,
    pub updated_at: DateTime<Utc>,
}

/// Ссылка записи вместе с тайтлом: так карточки списка получают все ссылки одним запросом, а не по запросу на карточку.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct TitleWatchLink {
    pub title_id: i64,
    pub url: String,
    pub host: String,
    pub status: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct WatchLinks {
    /// Только iframe провайдера для доступных владельцу записей. Ссылки пользователя сюда не попадают.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub players: Vec<DiaryPlayer>,
    pub items: Vec<TitleWatchLink>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PutWatchLink {
    /// Адрес сайта или страницы; схему можно опустить.
    pub url: String,
}

/// Ссылка записи; `None` — ссылки нет.
pub async fn get(db: &PgPool, user_id: i64, title_id: i64) -> Result<Option<WatchLink>, ApiError> {
    Ok(sqlx::query_as(
        "select l.url, s.host, s.status, l.updated_at
         from diary.watch_links l join diary.watch_sites s on s.id = l.site_id
         where l.user_id = $1 and l.title_id = $2",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_optional(db)
    .await?)
}

/// Все ссылки пользователя (по одной на запись). Ссылок немного: по одной на тайтл, который человек сам снабдил адресом.
pub async fn list(db: &PgPool, user_id: i64) -> Result<WatchLinks, ApiError> {
    let items = sqlx::query_as(
        "select l.title_id, l.url, s.host, s.status
         from diary.watch_links l join diary.watch_sites s on s.id = l.site_id
         where l.user_id = $1
         order by l.title_id",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let players = match std::env::var("VIBIX_FRAME_ORIGIN") {
        // плеер показывает русскую озвучку; своя ссылка «Где смотрю» остаётся при любом выборе
        Ok(origin) if !origin.is_empty() && dubs::wanted(db, user_id).await? => {
            players(db, user_id, &origin).await?
        }
        _ => Vec::new(),
    };
    Ok(WatchLinks { items, players })
}

/// Ответ на ссылку на сайт, отклонённый модерацией. Бот переводит его в понятное пользователю сообщение.
pub const SITE_REJECTED: &str = "site_rejected";

/// Сохранить (заменить) ссылку. `404` — тайтла нет в дневнике; `409` (`site_rejected`) — сайт отклонён модерацией, прежняя ссылка остаётся.
/// Новый сайт ставится на проверку: событие в той же транзакции.
pub async fn put(
    db: &PgPool,
    user_id: i64,
    title_id: i64,
    body: PutWatchLink,
) -> Result<WatchLink, ApiError> {
    let parsed = parse(&body.url)?;
    let mut tx = db.begin().await?;
    let in_diary: bool = sqlx::query_scalar(
        "select exists (select 1 from diary.entries where user_id = $1 and title_id = $2)",
    )
    .bind(user_id)
    .bind(title_id)
    .fetch_one(&mut *tx)
    .await?;
    if !in_diary {
        return Err(ApiError::NotFound("entry not found".into()));
    }
    let rejected: bool = sqlx::query_scalar(
        "select exists (select 1 from diary.watch_sites where host = $1 and status = 'rejected')",
    )
    .bind(&parsed.host)
    .fetch_one(&mut *tx)
    .await?;
    if rejected {
        return Err(ApiError::Conflict(SITE_REJECTED.into()));
    }
    let created: Option<i64> = sqlx::query_scalar(
        "insert into diary.watch_sites (host, sample_url) values ($1, $2)
         on conflict (host) do nothing returning id",
    )
    .bind(&parsed.host)
    .bind(&parsed.url)
    .fetch_optional(&mut *tx)
    .await?;
    let site_id = match created {
        Some(id) => {
            events::emit(
                &mut tx,
                topic::MODERATION_SITE_REVIEW,
                None,
                json!({"site_id": id, "host": parsed.host, "sample_url": parsed.url}),
            )
            .await?;
            id
        }
        None => {
            sqlx::query_scalar("select id from diary.watch_sites where host = $1")
                .bind(&parsed.host)
                .fetch_one(&mut *tx)
                .await?
        }
    };
    sqlx::query(
        "insert into diary.watch_links (user_id, title_id, site_id, url) values ($1, $2, $3, $4)
         on conflict (user_id, title_id) do update set site_id = excluded.site_id, url = excluded.url, updated_at = now()",
    )
    .bind(user_id)
    .bind(title_id)
    .bind(site_id)
    .bind(&parsed.url)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    get(db, user_id, title_id)
        .await?
        .ok_or_else(|| ApiError::internal(anyhow::anyhow!("watch link vanished after save")))
}

/// Убрать ссылку (идемпотентно).
pub async fn delete(db: &PgPool, user_id: i64, title_id: i64) -> Result<(), ApiError> {
    sqlx::query("delete from diary.watch_links where user_id = $1 and title_id = $2")
        .bind(user_id)
        .bind(title_id)
        .execute(db)
        .await?;
    Ok(())
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Approve,
    Reject,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PutVerdict {
    pub verdict: Verdict,
    /// Telegram id админа, нажавшего кнопку (для журнала аудита). Права админа бот модерации проверяет сам.
    pub moderator_telegram_id: i64,
}

/// Итог проверки сайта.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct SiteReview {
    pub id: i64,
    pub host: String,
    /// `pending`, `approved` или `rejected`.
    pub status: String,
    pub sample_url: String,
    /// `true` — вердикт принят сейчас; `false` — по сайту уже решено (первый вердикт не перезаписывается), в `status` действующее решение.
    pub changed: bool,
}

/// Вынести вердикт по сайту. Первый вердикт окончательный: гонка двух админов безопасна, второй увидит `changed = false` и действующее решение.
/// Отклонение молча удаляет у всех пользователей ссылки на этот сайт (записи дневника остаются). `404` — такого сайта нет.
pub async fn decide(db: &PgPool, site_id: i64, body: PutVerdict) -> Result<SiteReview, ApiError> {
    let status = match body.verdict {
        Verdict::Approve => "approved",
        Verdict::Reject => "rejected",
    };
    let mut tx = db.begin().await?;
    let changed: Option<(i64, String, String)> = sqlx::query_as(
        "update diary.watch_sites set status = $2, decided_by = $3, decided_at = now()
         where id = $1 and status = 'pending' returning id, host, sample_url",
    )
    .bind(site_id)
    .bind(status)
    .bind(body.moderator_telegram_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((id, host, _)) = &changed {
        if body.verdict == Verdict::Reject {
            sqlx::query("delete from diary.watch_links where site_id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        events::audit(
            &mut tx,
            "bot",
            &format!("moderation:{}", body.moderator_telegram_id),
            "watch_site.verdict",
            "diary.watch_sites",
            &id.to_string(),
            Some(json!({"status": "pending"})),
            Some(json!({"status": status, "host": host})),
        )
        .await?;
    }
    let review: Option<SiteReview> = sqlx::query_as(
        "select id, host, status, sample_url, $2 as changed from diary.watch_sites where id = $1",
    )
    .bind(site_id)
    .bind(changed.is_some())
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    review.ok_or_else(|| ApiError::NotFound("site review not found".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(raw: &str) -> Parsed {
        parse(raw).unwrap_or_else(|e| panic!("{raw}: {e}"))
    }

    #[test]
    fn scheme_is_added_and_host_is_normalized() {
        let p = ok("  WWW.Example.COM/watch?id=1#t=5 ");
        assert_eq!(p.url, "https://www.example.com/watch?id=1");
        assert_eq!(p.host, "example.com");
        assert_eq!(ok("http://anime.site/a").url, "http://anime.site/a");
    }

    #[test]
    fn unsafe_addresses_are_rejected() {
        for raw in [
            "",
            "javascript:alert(1)",
            "ftp://example.com/x",
            "https://user:pass@example.com",
            "https://example.com:8080/x",
            "http://127.0.0.1/x",
            "http://[::1]/x",
            "http://localhost/x",
            "http://intranet/x",
            "https://printer.local/x",
            "https://exa mple.com",
            &format!("https://example.com/{}", "a".repeat(600)),
        ] {
            assert!(parse(raw).is_err(), "{raw} должен быть отклонён");
        }
    }
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct DiaryPlayer {
    pub title_id: i64,
    pub season: i32,
    pub iframe_url: String,
}

fn allowed_frame(raw: &str, origin: &str) -> bool {
    Url::parse(raw).is_ok_and(|url| {
        url.scheme() == "https"
            && url.origin().ascii_serialization() == origin
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && url
                .domain()
                .is_some_and(|host| host.contains('.') && !host.contains('*'))
            && url.path() != "/"
            && !raw.contains(char::is_whitespace)
    })
}

async fn players(db: &PgPool, user_id: i64, origin: &str) -> Result<Vec<DiaryPlayer>, ApiError> {
    let mut rows = sqlx::query_as::<_, DiaryPlayer>(concat!(
        "select m.title_id,m.season,v.iframe_url from diary.entries e
         join catalog.titles t on t.id=e.title_id
         join catalog.vibix_matches m on m.title_id=e.title_id
         join catalog.vibix_videos v on v.video_id=m.video_id
         where e.user_id=$1 and v.iframe_url is not null and ",
        visible!("t")
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    rows.retain(|p| allowed_frame(&p.iframe_url, origin));
    Ok(rows)
}

#[test]
fn frame_requires_exact_https_origin() {
    let origin = "https://player.example";
    assert!(allowed_frame("https://player.example/embed/1", origin));
    for url in [
        "https://player.example.evil.org/embed",
        "https://user@player.example/embed",
        "http://player.example/embed",
        "javascript:alert(1)",
        "https://player.example:8443/embed",
    ] {
        assert!(!allowed_frame(url, origin));
    }
}
