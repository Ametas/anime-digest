use super::*;

/// Источники и личный приоритет источника для записей в ответе (подпись источников, подмена названия, постера).
pub(super) async fn decorate(
    state: &AppState,
    user_id: i64,
    entries: Vec<&mut Entry>,
) -> Result<(), ApiError> {
    catalog::personal::decorate_briefs(
        &state.db,
        state.providers.config(),
        user_id,
        entries.into_iter().map(|e| &mut e.title).collect(),
    )
    .await
}

/// Счётчики записей по статусам, всего и остаток лимита тарифа (для меню бота).
#[utoipa::path(
    get,
    path = "/v1/me/diary/summary",
    operation_id = "diary_summary",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(MediaParams),
    responses((status = 200, body = Summary), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn summary(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<MediaParams>,
) -> Result<Json<Summary>, ApiError> {
    Ok(Json(
        entries::summary(&state.db, ctx.user_id, p.media).await?,
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListParams {
    /// Фильтр по статусу.
    pub status: Option<Status>,
    /// `recent` (по умолчанию) или `name`.
    pub sort: Option<Sort>,
    /// Фильтр по жанру каталога (`id` из `GET /v1/me/diary/facets`); отсутствует — все жанры.
    pub genre_id: Option<i64>,
    /// Фильтр по своей оценке записи, 1..10; отсутствует — любые.
    pub rating: Option<i16>,
    /// Только отслеживаемые тайтлы (есть подписка на выход серий или озвучки); отсутствует или `false` — все.
    pub tracked: Option<bool>,
    /// Курсор из `next_cursor` предыдущей страницы.
    pub cursor: Option<String>,
    /// Размер страницы, 1..50 (по умолчанию 8).
    pub limit: Option<i64>,
    /// Раздел: `anime` (по умолчанию) или `manga`.
    #[serde(default)]
    #[param(inline)]
    pub media: MediaType,
}

/// Список записей с курсорной пагинацией. 18+ и скрытые тайтлы не показываются.
#[utoipa::path(
    get,
    path = "/v1/me/diary/entries",
    operation_id = "list_diary_entries",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(ListParams),
    responses(
        (status = 200, body = EntryPage),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<ListParams>,
) -> Result<Json<EntryPage>, ApiError> {
    let mut page = entries::list(
        &state.db,
        ctx.user_id,
        ListFilter {
            media: p.media,
            status: p.status,
            genre: p.genre_id,
            rating: p.rating,
            tracked: p.tracked.unwrap_or(false),
        },
        p.sort.unwrap_or(Sort::Recent),
        p.cursor.as_deref(),
        p.limit,
    )
    .await?;
    decorate(&state, ctx.user_id, page.items.iter_mut().collect()).await?;
    Ok(Json(page))
}

/// Добавить тайтл в дневник. Если запись уже есть, возвращается она (`created = false`). Лимит записей тарифа проверяется
/// здесь: при превышении `429 limit_exceeded` (бот предлагает Pro). 18+ и скрытые тайтлы добавить нельзя (`404`).
#[utoipa::path(
    post,
    path = "/v1/me/diary/entries",
    operation_id = "create_diary_entry",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = CreateEntry,
    responses(
        (status = 201, description = "Запись создана", body = CreateResult),
        (status = 200, description = "Запись уже была", body = CreateResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Тайтла нет, он скрыт или 18+", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Лимит записей тарифа (limit_exceeded)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<CreateEntry>,
) -> Result<(StatusCode, Json<CreateResult>), ApiError> {
    let mut result = entries::create(&state.db, ctx.user_id, body).await?;
    decorate(&state, ctx.user_id, vec![&mut result.entry]).await?;
    let code = if result.created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((code, Json(result)))
}

/// Добавить в дневник результат живого поиска: тайтл сопоставляется с каталогом по идентификаторам (дубля не создаётся, даже если он уже
/// добавлен из другого источника), иначе создаётся из данных источника. Тайтл 18+ не добавляется ни при каком сочетании источников.
/// Лимит тарифа проверяется до приёма тайтла. Происхождение пишется в журнал и в событие `diary.entry_added` (поле `provider`).
#[utoipa::path(
    post,
    path = "/v1/me/diary/entries/from-source",
    operation_id = "create_diary_entry_from_source",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    request_body = AddFromSource,
    responses(
        (status = 201, description = "Запись создана", body = CreateResult),
        (status = 200, description = "Запись уже была", body = CreateResult),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Источник не допущен, тайтла нет у источника, он скрыт или 18+", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Добавить нельзя: источник не разрешает хранить тайтл или не создаёт тайтлы без перекрёстного идентификатора", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Лимит записей тарифа (limit_exceeded) или квота запросов к источникам (rate_limited)", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Источник недоступен, запрос можно повторить позже", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_from_source(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<AddFromSource>,
) -> Result<(StatusCode, Json<CreateResult>), ApiError> {
    let mut result = source_add::add(&state, ctx.user_id, body).await?;
    decorate(&state, ctx.user_id, vec![&mut result.entry]).await?;
    let code = if result.created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((code, Json(result)))
}

/// Запись по тайтлу.
#[utoipa::path(
    get,
    path = "/v1/me/diary/entries/{title_id}",
    operation_id = "get_diary_entry",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses((status = 200, body = Entry), (status = 404, body = Problem, content_type = "application/problem+json"))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<Json<Entry>, ApiError> {
    let mut entry = entries::get(&state.db, ctx.user_id, title_id).await?;
    decorate(&state, ctx.user_id, vec![&mut entry]).await?;
    Ok(Json(entry))
}

/// Соседи записи по франшизе для кнопок «Пред» / «След»: только записи пользователя, в порядке выхода. Тайтл без франшизы — `total = 0`.
#[utoipa::path(
    get,
    path = "/v1/me/diary/entries/{title_id}/neighbors",
    operation_id = "get_entry_neighbors",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses((status = 200, body = EntryNeighbors), (status = 401, body = Problem, content_type = "application/problem+json"))
)]
pub async fn entry_neighbors(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<Json<EntryNeighbors>, ApiError> {
    Ok(Json(
        entries::neighbors(&state.db, ctx.user_id, title_id).await?,
    ))
}

/// Изменить запись абсолютными значениями (`progress` — целевая серия, а не «+1»). Повтор той же операции безопасен.
/// В ответе `completed_now = true`, если запись только что завершена.
#[utoipa::path(
    patch,
    path = "/v1/me/diary/entries/{title_id}",
    operation_id = "patch_diary_entry",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    request_body = PatchEntry,
    responses(
        (status = 200, body = Entry),
        (status = 400, description = "Нарушено правило записи (потолок прогресса, оценка, заметка)", body = Problem, content_type = "application/problem+json"),
        (status = 404, body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Запись изменилась после `expected_updated_at`", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn patch(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
    ApiJson(body): ApiJson<PatchEntry>,
) -> Result<Json<Entry>, ApiError> {
    let mut entry = entries::patch(&state.db, ctx.user_id, title_id, body).await?;
    decorate(&state, ctx.user_id, vec![&mut entry]).await?;
    Ok(Json(entry))
}

/// Отметить прочитанными главы манги, знакомые по аниме (`known_chapters`): они войдут в статистику. Повтор безопасен.
#[utoipa::path(
    post,
    path = "/v1/me/diary/entries/{title_id}/known-read",
    operation_id = "mark_known_read",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id манги")),
    responses((status = 200, body = Entry), (status = 404, body = Problem, content_type = "application/problem+json"))
)]
pub async fn known_read(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<Json<Entry>, ApiError> {
    let mut entry = entries::mark_known_read(&state.db, ctx.user_id, title_id).await?;
    decorate(&state, ctx.user_id, vec![&mut entry]).await?;
    Ok(Json(entry))
}

/// Ответить на приглашение маскота почитать мангу (`TitleCard.invite`). `continue` и `start` добавляют её в «Читаю», `later` убирает приглашение.
#[utoipa::path(
    post,
    path = "/v1/me/diary/manga-invites/{title_id}",
    operation_id = "answer_manga_invite",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id досмотренного аниме")),
    request_body = AnswerInvite,
    responses(
        (status = 200, body = InviteAnswered),
        (status = 404, description = "У аниме нет известного продолжения в манге", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "limit_exceeded: лимит записей манги", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn answer_manga_invite(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
    ApiJson(body): ApiJson<AnswerInvite>,
) -> Result<Json<InviteAnswered>, ApiError> {
    let cfg = state.providers.config();
    let mut out = manga_invite::answer(&state.db, cfg, ctx.user_id, title_id, body.answer).await?;
    decorate(&state, ctx.user_id, out.entry.iter_mut().collect()).await?;
    Ok(Json(out))
}

/// Убрать тайтл из дневника (место на тарифе освобождается).
#[utoipa::path(
    delete,
    path = "/v1/me/diary/entries/{title_id}",
    operation_id = "delete_diary_entry",
    tag = "diary",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses((status = 204, description = "Удалено"), (status = 404, body = Problem, content_type = "application/problem+json"))
)]
pub async fn delete(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    entries::delete(&state.db, ctx.user_id, title_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
