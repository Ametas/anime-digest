//! Карточка результата живого поиска и добавление его в дневник (`GET /v1/catalog/source-titles/{source}/{id}`,
//! `POST /v1/me/diary/entries/from-source`).
//!
//! Карточка ничего не пишет в БД. Добавление — единственный момент, когда данные источника попадают в постоянное хранилище, и только то,
//! что пользователь выбрал: порядок такой — допуск и 18+ → сопоставление с каталогом по идентификаторам → проверка лимита тарифа (чтобы не
//! принимать тайтл, который всё равно не поместится) → приём через `ingest_title` (единственный вход в каталог) → запись дневника
//! со всеми прежними правилами. Тот же тайтл из другого источника находит уже существующий каталожный тайтл по перекрёстным идентификаторам
//! и дубля не создаёт.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{
    admission::allowed,
    brief::MangaBrief,
    ingest, merge,
    source_search::{self, HitName, cache_record, load_record},
    visibility,
};
use crate::{
    error::ApiError,
    services::{
        diary::{
            Status,
            entries::{CreateEntry, CreateResult, create_with},
            entries_feature,
        },
        entitlements,
        providers::{MediaType, SourceTitle, config::Attribution},
    },
    state::AppState,
};

// ---------- карточка ----------

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceCard {
    pub source: String,
    /// Официальное название источника (данные, а не оформление).
    pub source_name: String,
    pub external_id: String,
    /// Название для показа: язык профиля → ромадзи → оригинал → любое.
    pub display_name: String,
    pub names: Vec<HitName>,
    pub kind: Option<String>,
    /// `anons`, `ongoing`, `released`, у манги ещё `paused` и `discontinued` (если источник сообщил).
    pub release_status: Option<String>,
    pub year: Option<i32>,
    pub episodes_total: Option<i32>,
    pub episodes_aired: Option<i32>,
    pub duration_min: Option<i32>,
    pub score: Option<f64>,
    pub description: Option<String>,
    /// Жанры на языке пользователя, если источник их даёт.
    pub genres: Vec<String>,
    pub age_rating: Option<String>,
    /// Адрес изображения источника, только если политика разрешает показ.
    pub image_url: Option<String>,
    /// Страница тайтла у источника (нейтральная ссылка, не на просмотр).
    pub url: Option<String>,
    pub title_id: Option<i64>,
    pub in_diary: Option<Status>,
    pub can_add: bool,
    /// `store_on_add_disabled` или `no_creatable_id`.
    pub can_add_reason: Option<String>,
    pub dub_subscription_available: bool,
    pub attribution: Option<Attribution>,
    pub group_key: Option<String>,
    /// Главы и тома; поля нет — это аниме.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manga: Option<MangaBrief>,
}

pub async fn card(
    state: &AppState,
    user_id: i64,
    source: &str,
    media: MediaType,
    external_id: &str,
) -> Result<SourceCard, ApiError> {
    let cfg = state.providers.config();
    if media == MediaType::Manga && !cfg.manga.get() {
        return Err(ApiError::NotFound("title not found".into()));
    }
    let settings = allowed(cfg, source)?;
    let record = load_record(state, user_id, settings, media, external_id).await?;
    let lang = language(state, user_id).await;
    let mut hits = source_search::decorate(
        state,
        cfg,
        settings,
        user_id,
        &lang,
        media,
        vec![record.clone()],
    )
    .await?;
    // 18+ (в том числе без флага источника) и скрытые тайтлы каталога карточки не имеют
    let hit = hits
        .pop()
        .ok_or_else(|| ApiError::NotFound("title not found".into()))?;
    let genres = record
        .genres
        .iter()
        .filter_map(|g| {
            if lang.starts_with("ru") {
                g.name_ru.clone().or_else(|| g.name_en.clone())
            } else {
                g.name_en.clone().or_else(|| g.name_ru.clone())
            }
        })
        .collect();
    Ok(SourceCard {
        source_name: source_search::official_name(&hit.source).to_string(),
        source: hit.source,
        external_id: hit.external_id,
        display_name: hit.display_name,
        names: hit.names,
        kind: hit.kind,
        release_status: record.release_status.map(|r| r.as_str().to_string()),
        year: hit.year,
        episodes_total: hit.episodes_total,
        episodes_aired: record.episodes_aired,
        duration_min: record.duration_min,
        score: record.score,
        description: record.description,
        genres,
        age_rating: hit.age_rating,
        image_url: hit.image_url,
        url: record.url,
        title_id: hit.title_id,
        in_diary: hit.in_diary,
        can_add: hit.can_add,
        can_add_reason: hit.can_add_reason,
        dub_subscription_available: hit.dub_subscription_available,
        attribution: settings.attribution.clone(),
        group_key: None,
        manga: hit.manga,
    })
}

async fn language(state: &AppState, user_id: i64) -> String {
    sqlx::query_scalar::<_, String>("select language from hub.users where id = $1")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

// ---------- добавление ----------

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AddFromSource {
    /// Код источника из `GET /v1/catalog/sources`.
    pub source: String,
    /// Идентификатор тайтла у источника (из результата поиска).
    pub external_id: String,
    /// Что добавляем; по умолчанию аниме. У источника номера аниме и манги пересекаются, поэтому вид надо назвать.
    #[serde(default)]
    pub media: MediaType,
    /// По умолчанию `planned`.
    pub status: Option<Status>,
    /// Просмотрено серий; у манги — прочитано глав.
    pub progress: Option<i32>,
    /// Прочитано томов (только манга).
    pub progress_volumes: Option<i32>,
    pub rating: Option<i16>,
    pub note: Option<String>,
}

/// Уже известный каталогу тайтл для записи источника (по своему или перекрёстному идентификатору).
struct Known {
    title_id: i64,
    is_adult: bool,
    is_hidden: bool,
}

async fn find_known(state: &AppState, t: &SourceTitle) -> Result<Option<Known>, ApiError> {
    let mut pairs = vec![(t.provider.clone(), t.external_id.clone())];
    pairs.extend(
        t.cross_ids
            .iter()
            .map(|c| (c.provider.clone(), c.id.clone())),
    );
    let (providers, ids): (Vec<String>, Vec<String>) = pairs.iter().cloned().unzip();
    // свой идентификатор раньше перекрёстных
    let rows: Vec<(String, String, i64, bool, bool)> = sqlx::query_as(
        "select e.provider, e.external_id, e.title_id, t.is_adult, t.is_hidden
         from catalog.title_external_ids e join catalog.titles t on t.id = e.title_id
         where e.media_type = $3 and (e.provider, e.external_id) in (select * from unnest($1::text[], $2::text[]))",
    )
    .bind(&providers)
    .bind(&ids)
    .bind(t.media.as_str())
    .fetch_all(&state.db)
    .await?;
    Ok(pairs.iter().find_map(|(p, id)| {
        rows.iter()
            .find(|r| &r.0 == p && &r.1 == id)
            .map(|r| Known {
                title_id: r.2,
                is_adult: r.3,
                is_hidden: r.4,
            })
    }))
}

/// Лимит тарифа проверяется до приёма тайтла: тайтл, который не поместится в дневник, в каталог не попадает.
async fn check_room(
    state: &AppState,
    user_id: i64,
    media: MediaType,
    title_id: Option<i64>,
) -> Result<(), ApiError> {
    if let Some(id) = title_id {
        let exists: bool = sqlx::query_scalar(
            "select exists (select 1 from diary.entries where user_id = $1 and title_id = $2)",
        )
        .bind(user_id)
        .bind(id)
        .fetch_one(&state.db)
        .await?;
        if exists {
            return Ok(()); // повторное добавление идемпотентно и места не занимает
        }
    }
    let key = entries_feature(media);
    match entitlements::feature(&state.db, user_id, key).await? {
        Some(f) if !f.enabled => Err(ApiError::FeatureDisabled {
            feature: key.into(),
        }),
        Some(f) if f.remaining == Some(0) => Err(ApiError::LimitExceeded {
            feature: key.into(),
            limit: f.limit,
            used: f.used.unwrap_or(0),
        }),
        _ => Ok(()),
    }
}

/// Приём записи источника в каталог (тот же путь, что у воркера). Возвращает id тайтла.
pub(super) async fn ingest_one(state: &AppState, rec: &SourceTitle) -> Result<i64, ApiError> {
    let cfg = state.providers.config();
    let enabled = |p: &str| state.providers.is_enabled(p);
    let outcome = ingest::ingest_title(&state.db, cfg, &enabled, rec)
        .await
        .map_err(ApiError::internal)?;
    let title_id = outcome.title_id().ok_or_else(|| {
        ApiError::Conflict("the title cannot be matched to the catalog automatically".into())
    })?;
    // Происхождение: тайтл или его идентификатор появились, потому что пользователь добавил результат поиска.
    if matches!(
        outcome,
        ingest::Outcome::Created(_) | ingest::Outcome::Linked(_)
    ) {
        sqlx::query(
            "update catalog.title_external_ids set origin = 'diary_add'
             where title_id = $1 and provider = $2 and media_type = $4 and external_id = $3 and origin = 'provider'",
        )
        .bind(title_id)
        .bind(&rec.provider)
        .bind(&rec.external_id)
        .bind(rec.media.as_str())
        .execute(&state.db)
        .await?;
    }
    Ok(title_id)
}

pub async fn add(
    state: &AppState,
    user_id: i64,
    req: AddFromSource,
) -> Result<CreateResult, ApiError> {
    let cfg = state.providers.config();
    let settings = allowed(cfg, &req.source)?;
    if req.media == MediaType::Manga && !cfg.manga.get() {
        return Err(ApiError::NotFound("title not found".into()));
    }
    let record = load_record(state, user_id, settings, req.media, &req.external_id).await?;
    // 18+ и запись без флага источника не добавляются ни при каком сочетании источников
    if merge::hidden_in_live_search(&record, cfg) {
        return Err(ApiError::NotFound("title not found".into()));
    }
    let known = find_known(state, &record).await?;
    if known
        .as_ref()
        .is_some_and(|k| visibility::is_excluded(k.is_adult, k.is_hidden))
    {
        return Err(ApiError::NotFound("title not found".into()));
    }
    check_room(
        state,
        user_id,
        req.media,
        known.as_ref().map(|k| k.title_id),
    )
    .await?;

    let title_id = match known {
        Some(k) => {
            // тайтл уже есть: идентификатор этого источника привязывается к нему (если условия источника разрешают хранить)
            if settings.store_on_add {
                ingest_one(state, &record).await.ok();
            }
            k.title_id
        }
        None => {
            if !settings.store_on_add {
                return Err(ApiError::Conflict(
                    "this source does not allow storing titles: store_on_add_disabled".into(),
                ));
            }
            // запись без собственного статуса выхода (Annict, часть AniLiberty) бедна: сначала тайтл создаёт другой источник по перекрёстному id
            // (статус, русские названия), и только без такого id тайтл создаётся из самой записи, если по ней можно вывести статус
            let own = settings.can_create_titles && record.release_status.is_some();
            if !own
                && !create_through_creatable(state, user_id, &record).await?
                && !(settings.can_create_titles && record.creation_status().is_some())
            {
                return Err(ApiError::Conflict(
                    "the title cannot be created from this source: no_creatable_id".into(),
                ));
            }
            ingest_one(state, &record).await?
        }
    };

    // франшиза у источников, не называющих её в поиске (AniLiberty, Annict): привязка к франшизе каталога по составу; не влияет на результат
    // (у манги франшиз пока нет)
    if req.media.is_anime() {
        super::franchise::link_known_members(state, settings.code, &req.external_id, title_id)
            .await;
    }

    let res = create_with(
        &state.db,
        user_id,
        CreateEntry {
            title_id,
            status: req.status,
            progress: req.progress,
            progress_volumes: req.progress_volumes,
            rating: req.rating,
            note: req.note,
        },
        Some(settings.code),
    )
    .await?;
    if res.created && req.media.is_anime() {
        super::title_source::pin_added_source(&state.db, cfg, user_id, title_id, settings.code)
            .await;
    }
    Ok(res)
}

/// Тайтл создаётся записью другого источника, который может создавать, по перекрёстному идентификатору; затем запись исходного источника
/// привяжется к нему. `Ok(false)` — подходящего идентификатора нет (решает вызывающий).
async fn create_through_creatable(
    state: &AppState,
    user_id: i64,
    record: &SourceTitle,
) -> Result<bool, ApiError> {
    let cfg = state.providers.config();
    for (provider, id) in source_search::creation_candidates(record) {
        let Some(s) = cfg
            .settings(&provider)
            .filter(|s| s.enabled.get() && s.can_create_titles && s.store_on_add)
        else {
            continue;
        };
        match load_record(state, user_id, s, MediaType::Anime, &id).await {
            Ok(other) if !merge::hidden_in_live_search(&other, cfg) => {
                cache_record(state, s, &other).await;
                ingest_one(state, &other).await?;
                return Ok(true);
            }
            Ok(_) => return Err(ApiError::NotFound("title not found".into())),
            Err(ApiError::NotFound(_)) => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(false)
}
