//! Источник данных конкретного тайтла у конкретного пользователя.
//!
//! Общий выбор (`diary.settings.preferred_source`) остаётся на экране настроек; выбор в карточке относится только к её тайтлу
//! (`diary.title_source_prefs`) и перекрывает общий. Нет строки — общий выбор, нет и его — общий приоритет каталога.
//! После выбора API сообщает, можно ли применить его ко всей франшизе тайтла (есть другие видимые тайтлы с записью этого источника),
//! а применение — отдельный явный вызов: массовая смена без вопроса человеку не делается.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    admission::allowed,
    merge::hidden_in_live_search,
    source_add::ingest_one,
    source_search::{japanese_query, take_quota, verify_adult},
    visibility,
};
use crate::{
    error::ApiError,
    services::providers::{Call, Page, ProvidersConfig, config::ProviderSettings},
    state::AppState,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct PutTitleSource {
    /// Код допущенного источника; `null` или пусто — сбросить выбор для этого тайтла (снова действует общий).
    pub source: Option<String>,
}

/// Предложение применить выбор ко всей франшизе тайтла.
#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseOffer {
    /// Франшиза каталога.
    pub id: i64,
    /// Сколько ДРУГИХ видимых тайтлов франшизы можно переключить на этот источник (выбор у них ещё не такой). Данных источника у части из них
    /// может не быть: при применении API попробует подтянуть их, а у кого не вышло — оставит общие.
    pub titles: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TitleSourceResult {
    pub title_id: i64,
    /// Выбранный для тайтла источник; `null` — выбор сброшен.
    pub source: Option<String>,
    /// У тайтла есть данные выбранного источника: они были или подтянуты сейчас (поиск тайтла у источника по названию и перекрёстным id).
    /// `false` — выбор сохранён, но данных пока нет (источник не знает тайтл или недоступен): показаны общие.
    pub has_data: bool,
    /// Есть ли смысл предложить применить выбор ко всей франшизе; `null` — нет (нет франшизы, нечего переключать, выбор сброшен).
    pub franchise: Option<FranchiseOffer>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseSourceResult {
    /// Сколько тайтлов франшизы теперь используют этот источник (включая те, где он уже был выбран).
    pub updated: i64,
    /// Сколько тайтлов остались без данных этого источника (он их не знает или недоступен): у них показаны общие данные.
    pub missing: i64,
}

fn check_source(cfg: &ProvidersConfig, source: Option<&str>) -> Result<Option<String>, ApiError> {
    match source.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(code) => Ok(Some(allowed(cfg, code)?.code.to_string())),
    }
}

/// Запись добавлена из результата поиска источника `provider`: человек искал именно там, значит, и данные тайтла ему показываем оттуда
/// (личный выбор для этого тайтла). Если источник и так тот, что показывался бы без выбора (общий выбор в настройках, а без него —
/// первый в приоритете каталога), строку не пишем: настройки каталога потом остаются в силе. Ошибка не мешает добавлению: выбор можно сделать в карточке.
pub async fn pin_added_source(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    title_id: i64,
    provider: &str,
) {
    let searchable = |code: &str| cfg.searchable().iter().any(|s| s.code == code);
    let global: Option<String> =
        sqlx::query_scalar("select preferred_source from diary.settings where user_id = $1")
            .bind(user_id)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .flatten();
    let baseline = global.filter(|g| searchable(g)).or_else(|| {
        cfg.priorities
            .default_order()
            .iter()
            .find(|p| searchable(p))
            .cloned()
    });
    if baseline.as_deref() == Some(provider) || !searchable(provider) {
        return;
    }
    let saved = sqlx::query(
        "insert into diary.title_source_prefs (user_id, title_id, source) values ($1, $2, $3)
         on conflict (user_id, title_id) do nothing",
    )
    .bind(user_id)
    .bind(title_id)
    .bind(provider)
    .execute(db)
    .await;
    if let Err(e) = saved {
        tracing::warn!(error = %e, "cannot pin the source of an added title");
    }
}

/// Выбрать (или сбросить) источник для одного тайтла.
pub async fn set(
    state: &AppState,
    user_id: i64,
    title_id: i64,
    req: PutTitleSource,
) -> Result<TitleSourceResult, ApiError> {
    let db = &state.db;
    let cfg = state.providers.config();
    let source = check_source(cfg, req.source.as_deref())?;
    let mut conn = db.acquire().await?;
    visibility::require_visible(&mut conn, title_id).await?;
    match &source {
        Some(code) => {
            sqlx::query(
                "insert into diary.title_source_prefs (user_id, title_id, source) values ($1, $2, $3)
                 on conflict (user_id, title_id) do update set source = excluded.source, updated_at = now()",
            )
            .bind(user_id)
            .bind(title_id)
            .bind(code)
            .execute(&mut *conn)
            .await?;
        }
        None => {
            sqlx::query(
                "delete from diary.title_source_prefs where user_id = $1 and title_id = $2",
            )
            .bind(user_id)
            .bind(title_id)
            .execute(&mut *conn)
            .await?;
        }
    }
    // выбор сохранён; теперь у тайтла должны быть данные этого источника: если записи нет, ищем её у источника
    let has_data = match &source {
        Some(code) => ensure_record(state, user_id, title_id, allowed(cfg, code)?).await,
        None => false,
    };
    let franchise = match &source {
        Some(code) => offer(db, user_id, title_id, code).await?,
        None => None,
    };
    Ok(TitleSourceResult {
        title_id,
        source,
        has_data,
        franchise,
    })
}

/// Подтянуть запись тайтла у источника, если её ещё нет: поиск по названиям тайтла и сопоставление по перекрёстным идентификаторам
/// (запись источника должна ссылаться на один из известных каталогу id этого тайтла). Найденная запись принимается обычным приёмом и
/// сливается в этот же тайтл; хентай не принимается. `true` — запись у тайтла есть. Сбой или отсутствие записи — `false`, не ошибка.
async fn ensure_record(
    state: &AppState,
    user_id: i64,
    title_id: i64,
    settings: &ProviderSettings,
) -> bool {
    let has: bool = sqlx::query_scalar(
        "select exists (select 1 from catalog.source_records where title_id = $1 and provider = $2 and media_type = 'anime')",
    )
    .bind(title_id)
    .bind(settings.code)
    .fetch_one(&state.db)
    .await
    .unwrap_or(false);
    if has {
        return true;
    }
    // условия источника могут запрещать хранить его данные: тогда подтянуть нечего
    let Some(provider) = state
        .providers
        .get(settings.code)
        .filter(|p| p.capabilities().search)
        .filter(|_| settings.store_on_add)
    else {
        return false;
    };
    let cfg = state.providers.config();
    let known: Vec<(String, String)> = sqlx::query_as(
        "select provider, external_id from catalog.title_external_ids where title_id = $1 and media_type = 'anime'",
    )
    .bind(title_id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();
    let names: Option<(String, Option<String>)> =
        sqlx::query_as("select name_orig, name_ru from catalog.titles where id = $1")
            .bind(title_id)
            .fetch_optional(&state.db)
            .await
            .unwrap_or(None);
    let Some((orig, ru)) = names else {
        return false;
    };
    let mut queries: Vec<String> = Vec::new();
    for q in [Some(orig), ru].into_iter().flatten() {
        let q = q.trim().to_string();
        if q.chars().count() >= 2 && !queries.contains(&q) {
            queries.push(q);
        }
    }
    for q in queries {
        if take_quota(state, user_id, cfg.search_quota_per_min)
            .await
            .is_err()
        {
            return false;
        }
        let query = if provider.capabilities().search_japanese_only {
            japanese_query(state, user_id, settings.code, &q).await
        } else {
            q
        };
        let Ok(Page { mut items, .. }) = provider
            .search_page(Call::api(), &query, 1, 10)
            .await
            .inspect_err(|err| {
                tracing::warn!(source = settings.code, error = %err, "attach source record: search failed");
            })
        else {
            return false;
        };
        verify_adult(state, &mut items).await;
        for rec in items {
            let same = known
                .iter()
                .any(|(p, id)| rec.cross_id(p) == Some(id.as_str()));
            if !same || rec.provider != settings.code || hidden_in_live_search(&rec, cfg) {
                continue;
            }
            if matches!(ingest_one(state, &rec).await, Ok(id) if id == title_id) {
                return true;
            }
        }
    }
    false
}

/// Франшиза, в которой не меньше двух видимых тайтлов, и сколько других её тайтлов можно переключить на `source`.
async fn offer(
    db: &PgPool,
    user_id: i64,
    title_id: i64,
    source: &str,
) -> Result<Option<FranchiseOffer>, ApiError> {
    let row: Option<(i64, i64)> = sqlx::query_as(concat!(
        "select ft.franchise_id,
                count(*) filter (where t.id <> $1
                                 and not exists (select 1 from diary.title_source_prefs p where p.user_id = $2 and p.title_id = t.id and p.source = $3)) as switchable,
                count(*) as total
         from catalog.franchise_titles me
         join catalog.franchise_titles ft on ft.franchise_id = me.franchise_id
         join catalog.titles t on t.id = ft.title_id and ",
        visible!("t"),
        "
         where me.title_id = $1
         group by ft.franchise_id
         having count(*) >= 2"
    ))
    .bind(title_id)
    .bind(user_id)
    .bind(source)
    .fetch_optional(db)
    .await
    .map(|r: Option<(i64, i64, i64)>| r.map(|(id, switchable, _)| (id, switchable)))?;
    Ok(row
        .filter(|(_, n)| *n > 0)
        .map(|(id, titles)| FranchiseOffer { id, titles }))
}

/// Сколько тайтлов франшизы без записи источника API пытается подтянуть за один вызов (каждая попытка — поиск у источника под квотой пользователя).
const MAX_ATTACH_PER_CALL: usize = 12;

/// Применить источник ко всем видимым тайтлам франшизы. Тайтлы без записи этого источника API пробует подтянуть (поиск по названию и перекрёстным
/// id, до [`MAX_ATTACH_PER_CALL`] за вызов); у кого записи нет, источник не выбирается — там остаются общие данные, число таких — `missing`.
/// `None` — сбросить выбор у всех тайтлов франшизы.
pub async fn set_franchise(
    state: &AppState,
    user_id: i64,
    franchise_id: i64,
    req: PutTitleSource,
) -> Result<FranchiseSourceResult, ApiError> {
    let db = &state.db;
    let cfg = state.providers.config();
    let source = check_source(cfg, req.source.as_deref())?;
    let members: Vec<i64> = sqlx::query_scalar(concat!(
        "select t.id from catalog.franchise_titles ft join catalog.titles t on t.id = ft.title_id and ",
        visible!("t"),
        " where ft.franchise_id = $1 order by t.aired_on nulls last, t.id"
    ))
    .bind(franchise_id)
    .fetch_all(db)
    .await?;
    if members.is_empty() {
        return Err(ApiError::NotFound("franchise not found".into()));
    }
    let Some(code) = source else {
        let updated = sqlx::query(
            "delete from diary.title_source_prefs where user_id = $1 and title_id = any($2)",
        )
        .bind(user_id)
        .bind(&members)
        .execute(db)
        .await?
        .rows_affected() as i64;
        return Ok(FranchiseSourceResult {
            updated,
            missing: 0,
        });
    };
    let settings = allowed(cfg, &code)?;
    let mut attempts = 0;
    let (mut updated, mut missing) = (0i64, 0i64);
    for id in members {
        let mut has: bool = sqlx::query_scalar(
            "select exists (select 1 from catalog.source_records where title_id = $1 and provider = $2 and media_type = 'anime')",
        )
        .bind(id)
        .bind(&code)
        .fetch_one(db)
        .await?;
        if !has && attempts < MAX_ATTACH_PER_CALL {
            attempts += 1;
            has = ensure_record(state, user_id, id, settings).await;
        }
        if has {
            sqlx::query(
                "insert into diary.title_source_prefs (user_id, title_id, source) values ($1, $2, $3)
                 on conflict (user_id, title_id) do update set source = excluded.source, updated_at = now()",
            )
            .bind(user_id)
            .bind(id)
            .bind(&code)
            .execute(db)
            .await?;
            updated += 1;
        } else {
            missing += 1;
        }
    }
    Ok(FranchiseSourceResult { updated, missing })
}
