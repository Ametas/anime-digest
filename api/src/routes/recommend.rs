//! Персональные рекомендации для сайта. Хендлеры тонкие, правила — в `services::recommend`. Пока функция выключена (`recommendations`
//! в админке), все ручки отвечают `404`, как у остальных функций за флагом.

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use utoipa::IntoParams;

use super::titles::MediaParams;
use crate::{
    auth::{AdminUser, AuthContext},
    error::{ApiError, Problem},
    http::extract::ApiQuery,
    services::{
        catalog::{franchise::main_story_only, language},
        providers::MediaType,
        recommend::{
            browse::{self, Filters, Recommendations},
            co_watch_sync::{self, CoWatchStatus},
            continuations::{self, Continuations},
            dismissals::{self, DismissedList},
            evaluation::{self, Evaluation},
            facets::{self, Facets},
            on_hold::{self, OnHoldTitles},
            rules::Options,
            tag_filters::TagFilters,
            taste_export::{self, TasteExport},
            taste_summary::{self, TasteSummary},
        },
        tags::vocab,
    },
    state::AppState,
};

pub(super) fn ensure_enabled(state: &AppState) -> Result<(), ApiError> {
    if state.providers.config().recommendations.get() {
        Ok(())
    } else {
        Err(ApiError::NotFound("not found".into()))
    }
}

/// То же для раздела: манга включается ещё и своей функцией.
fn ensure_media(state: &AppState, media: MediaType) -> Result<(), ApiError> {
    ensure_enabled(state)?;
    if media.is_anime() || state.providers.config().manga.get() {
        Ok(())
    } else {
        Err(ApiError::NotFound("not found".into()))
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ContinuationsParams {
    /// Раздел: аниме (по умолчанию) или манга.
    #[serde(default)]
    #[param(inline)]
    pub media: MediaType,
    /// Сколько продолжений вернуть, 1–50 (по умолчанию 20).
    pub limit: Option<i64>,
}

/// Продолжения: тайтлы, которые продолжают то, что вы смотрите или досмотрели (и которых нет в дневнике), с пометкой, продолжением чего они
/// являются. Побочные истории и приквелы сюда не входят; предыдущая часть брошена или не понравилась — продолжения нет.
#[utoipa::path(
    get,
    path = "/v1/me/recommendations/continuations",
    operation_id = "get_continuations",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(ContinuationsParams),
    responses(
        (status = 200, body = Continuations),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn continuations(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<ContinuationsParams>,
) -> Result<Json<Continuations>, ApiError> {
    ensure_media(&state, p.media)?;
    Ok(Json(
        continuations::list(
            &state.db,
            state.providers.config(),
            ctx.user_id,
            p.media,
            p.limit.unwrap_or(continuations::DEFAULT_LIMIT),
        )
        .await?,
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OnHoldParams {
    /// Сколько записей вернуть, 1–50 (по умолчанию 20).
    pub limit: Option<i64>,
}

/// «Вернуться к отложенному»: тайтлы дневника в статусе «отложено», сначала те, чья франшиза зашла лучше, потом по давности. Франшиза, которая явно не зашла, не предлагается.
#[utoipa::path(
    get,
    path = "/v1/me/recommendations/on-hold",
    operation_id = "get_on_hold",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(OnHoldParams),
    responses(
        (status = 200, body = OnHoldTitles),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn on_hold(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<OnHoldParams>,
) -> Result<Json<OnHoldTitles>, ApiError> {
    ensure_enabled(&state)?;
    Ok(Json(
        on_hold::list(
            &state.db,
            state.providers.config(),
            ctx.user_id,
            p.limit.unwrap_or(on_hold::DEFAULT_LIMIT),
        )
        .await?,
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BrowseParams {
    /// Раздел: аниме (по умолчанию) или манга. У манги нет тегов и настроений: такие фильтры ничего не найдут.
    #[serde(default)]
    #[param(inline)]
    pub media: MediaType,
    /// Год выхода от (включительно).
    pub year_from: Option<i32>,
    /// Год выхода до (включительно).
    pub year_to: Option<i32>,
    /// Виды тайтлов через запятую (`tv,movie`); не задано — любые.
    pub kinds: Option<String>,
    /// Идентификаторы жанров через запятую; нужны все указанные. Не задано — любые.
    pub genres: Option<String>,
    /// Теги каталога через запятую (`isekai,harem`); нужны все указанные. Не задано — любые.
    pub tags: Option<String>,
    /// Теги через запятую, которых не должно быть у тайтла (`ecchi_free`…).
    pub tags_not: Option<String>,
    /// Диапазоны уровней тегов-уровней через запятую: `fanservice:2-3,darkness:0-1` (одно число — ровно этот уровень).
    pub levels: Option<String>,
    /// Настроение через запятую (`light,romance`): `light` — полегче, `dark` — помрачнее, `romance`, `action`, `deep` — подумать. До четырёх, `light` и `dark`
    /// вместе нельзя. Сдвигает порядок по тегам-уровням, пул не сужает.
    pub moods: Option<String>,
    /// Показывать побочные истории; по умолчанию — как в настройке дневника «только основная история».
    pub include_side: Option<bool>,
    /// Показывать более ранние части основной истории с бейджем «приквел» (по умолчанию да).
    pub include_prequels: Option<bool>,
    /// Показывать тайтлы из «планов» с пометкой (по умолчанию да).
    pub include_planned: Option<bool>,
    /// Размер страницы, 1–50 (по умолчанию 20).
    pub limit: Option<i64>,
    /// Смещение, 0–500.
    pub offset: Option<i64>,
}

fn csv<T: std::str::FromStr>(raw: Option<&str>) -> Result<Vec<T>, ApiError> {
    raw.unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse()
                .map_err(|_| ApiError::invalid("invalid list value"))
        })
        .collect()
}

/// Подбор по каталогу без нейросети: тайтлы под ваш вкус (по вашим оценкам и жанрам) в рамках фильтров, с учётом дневника и франшиз.
/// В ответе размер пула: сколько подходящего есть в этих рамках.
#[utoipa::path(
    get,
    path = "/v1/me/recommendations",
    operation_id = "get_recommendations",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(BrowseParams),
    responses(
        (status = 200, body = Recommendations),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn browse(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<BrowseParams>,
) -> Result<Json<Recommendations>, ApiError> {
    ensure_media(&state, p.media)?;
    let filters = Filters {
        media: p.media,
        year_from: p.year_from,
        year_to: p.year_to,
        kinds: csv(p.kinds.as_deref())?,
        genres: csv(p.genres.as_deref())?,
        tags: TagFilters {
            with: csv(p.tags.as_deref())?,
            without: csv(p.tags_not.as_deref())?,
            levels: TagFilters::parse_levels(p.levels.as_deref())?,
        },
        moods: csv(p.moods.as_deref())?,
    };
    let defaults = Options::default();
    let opts = Options {
        include_side: match p.include_side {
            Some(v) => v,
            None => !main_story_only(&state, ctx.user_id).await,
        },
        include_prequels: p.include_prequels.unwrap_or(defaults.include_prequels),
        include_planned: p.include_planned.unwrap_or(defaults.include_planned),
    };
    Ok(Json(
        state
            .recommend_cache
            .page(
                &state.db,
                state.providers.config(),
                ctx.user_id,
                &filters,
                &opts,
                p.limit.unwrap_or(browse::DEFAULT_LIMIT),
                p.offset.unwrap_or(0),
            )
            .await?,
    ))
}

/// Значения для фильтров страницы рекомендаций: виды, диапазон лет, жанры, теги каталога и охват разметки.
#[utoipa::path(
    get,
    path = "/v1/me/recommendations/facets",
    operation_id = "get_recommendation_facets",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(MediaParams),
    responses(
        (status = 200, body = Facets),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn facets(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<MediaParams>,
) -> Result<Json<Facets>, ApiError> {
    ensure_media(&state, p.media)?;
    let mut f = facets::load(&state.db, p.media).await?;
    let lang = language::of_user(&state.db, ctx.user_id).await?;
    language::genres(
        &state.db,
        &lang,
        f.genres.iter_mut().map(|g| &mut g.name).collect(),
    )
    .await?;
    Ok(Json(f))
}

/// Что подбор знает о вашем вкусе: любимые и нелюбимые жанры и теги по вашему дневнику. Показывается на странице, чтобы подбор можно было проверить.
#[utoipa::path(
    get,
    path = "/v1/me/recommendations/taste",
    operation_id = "get_recommendation_taste",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = TasteSummary),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn taste(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<TasteSummary>, ApiError> {
    ensure_enabled(&state)?;
    let mut taste = taste_summary::load(&state.db, ctx.user_id).await?;
    let lang = language::of_user(&state.db, ctx.user_id).await?;
    let names = taste.typical_genres.iter_mut().map(|g| &mut g.name);
    language::genres(&state.db, &lang, names.collect()).await?;
    Ok(Json(taste))
}

/// Выгрузка данных вкуса (JSON): ваши тайтлы с оценкой, сигналом, жанрами и тегами и редкость признаков в каталоге. Нужна, чтобы сверить и настроить подбор на ваших данных.
#[utoipa::path(
    get,
    path = "/v1/me/recommendations/taste/export",
    operation_id = "get_recommendation_taste_export",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses(
        (status = 200, body = TasteExport),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn taste_export(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<TasteExport>, ApiError> {
    ensure_enabled(&state)?;
    Ok(Json(taste_export::load(&state.db, ctx.user_id).await?))
}

/// Скрытые из подбора тайтлы («Не интересно»), последние первыми. Здесь же их можно вернуть.
#[utoipa::path(
    get,
    path = "/v1/me/recommendations/dismissed",
    operation_id = "list_recommendation_dismissed",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(MediaParams),
    responses(
        (status = 200, body = DismissedList),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn dismissed_list(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<MediaParams>,
) -> Result<Json<DismissedList>, ApiError> {
    ensure_media(&state, p.media)?;
    Ok(Json(
        dismissals::list(&state.db, state.providers.config(), ctx.user_id, p.media).await?,
    ))
}

/// «Не интересно»: скрыть тайтл и его франшизу из подбора (бессрочно, до отмены). Повтор не ошибка; в дневник и статистику это не пишется.
#[utoipa::path(
    put,
    path = "/v1/me/recommendations/dismissed/{title_id}",
    operation_id = "dismiss_recommendation",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "Тайтл каталога")),
    responses(
        (status = 204, description = "Скрыто"),
        (status = 404, description = "Нет такого тайтла или функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn dismiss(
    State(state): State<AppState>,
    ctx: AuthContext,
    Path(title_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    ensure_enabled(&state)?;
    dismissals::dismiss(&state.db, ctx.user_id, title_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Отменить «Не интересно»: вернуть тайтл и его франшизу в подбор. Повтор не ошибка.
#[utoipa::path(
    delete,
    path = "/v1/me/recommendations/dismissed/{title_id}",
    operation_id = "restore_recommendation",
    tag = "recommendations",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "Тайтл каталога")),
    responses(
        (status = 204, description = "Возвращено"),
        (status = 404, description = "Функция выключена", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn restore(
    State(state): State<AppState>,
    ctx: AuthContext,
    Path(title_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    ensure_enabled(&state)?;
    dismissals::restore(&state.db, ctx.user_id, title_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct EvaluationQuery {
    /// Словарь тегов: `v2` (действующий, по умолчанию) или `v3` (кандидат).
    pub vocab: Option<String>,
    /// Ограничить каталог тайтлами, размеченными боевым прогоном этой версии (сравнение словарей на одной выборке пилота).
    pub only_tagged_in: Option<String>,
}

/// Офлайн-оценка подбора на дневнике вошедшего администратора: каждая франшиза истории по очереди убирается, модель пересчитывается по остальным, и смотрим, на каком
/// месте среди каталога оказалась убранная; рядом простые правила (случайно, популярность, оценка каталога). Считается несколько секунд.
#[utoipa::path(
    get,
    path = "/v1/admin/recommendations/evaluation",
    operation_id = "get_recommendation_evaluation",
    tag = "admin",
    security(("service_token" = [])),
    params(EvaluationQuery),
    responses(
        (status = 200, body = Evaluation),
        (status = 403, description = "Нужна админская сессия сайта", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn evaluation(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
    ApiQuery(q): ApiQuery<EvaluationQuery>,
) -> Result<Json<Evaluation>, ApiError> {
    let user_id = super::arena::owner(&state, admin).await?;
    let known =
        |v: &str| vocab::known(v).ok_or_else(|| ApiError::invalid("vocab must be v2 or v3"));
    let vocab = q
        .vocab
        .as_deref()
        .map(known)
        .transpose()?
        .unwrap_or(vocab::VOCAB_VERSION);
    let only = q.only_tagged_in.as_deref().map(known).transpose()?;
    Ok(Json(
        evaluation::run(&state.db, user_id, vocab, only).await?,
    ))
}

/// «С этим смотрят» (пилот): сколько тайтлов дневника вошедшего администратора уже получили списки похожих Shikimori.
#[utoipa::path(
    get,
    path = "/v1/admin/recommendations/co-watch",
    operation_id = "get_co_watch_status",
    tag = "admin",
    security(("service_token" = [])),
    responses(
        (status = 200, body = CoWatchStatus),
        (status = 403, description = "Нужна админская сессия сайта", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn co_watch_status(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<Json<CoWatchStatus>, ApiError> {
    let user_id = super::arena::owner(&state, admin).await?;
    Ok(Json(co_watch_sync::status(&state.db, user_id).await?))
}

/// Запускает загрузку списков «с этим смотрят» из Shikimori для тайтлов дневника и франшиз дневника (сотни запросов, в фоне; свежие списки не перезапрашиваются).
#[utoipa::path(
    post,
    path = "/v1/admin/recommendations/co-watch",
    operation_id = "start_co_watch",
    tag = "admin",
    security(("service_token" = [])),
    responses(
        (status = 202, body = CoWatchStatus),
        (status = 403, description = "Нужна админская сессия сайта", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Загрузка уже идёт или Shikimori выключен", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn co_watch_start(
    State(state): State<AppState>,
    admin: Option<Extension<AdminUser>>,
) -> Result<(StatusCode, Json<CoWatchStatus>), ApiError> {
    let user_id = super::arena::owner(&state, admin).await?;
    let status = co_watch_sync::start(&state.db, &state.providers, user_id).await?;
    Ok((StatusCode::ACCEPTED, Json(status)))
}
