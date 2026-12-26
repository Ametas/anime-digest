//! Друзья: связи, приглашения, блокировки, настройки. Хендлеры тонкие, правила и проверки доступа — в `services::friends`.

use axum::{Json, extract::State, http::StatusCode};

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    services::friends::{
        blocks::{self, BlockItem},
        feed::{self, FriendsFeed, FriendsNow},
        invites::{
            self, AcceptResult, CodeBody, CreateInvite, InviteCreated, InviteItem, InvitePreview,
        },
        links::{self, FriendItem, FriendList, PutPrefs},
        names::{self, NamesSaved, PutNames, UnnamedFriends},
        settings::{self, FriendSettings, PutFriendSettings},
        shares::{self, IncomingShare, SendResult, ShareAcceptResult as ShareAccepted},
        view::{self, FriendDiary, FriendHistory, TitleFriends},
    },
    state::AppState,
};

/// Мои друзья (идентификатор друга — `link_id`; Telegram-данных нет) и остаток лимита.
#[utoipa::path(get, path = "/v1/me/friends", operation_id = "list_friends", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = FriendList), (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn list(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<FriendList>, ApiError> {
    Ok(Json(links::list(&state.db, ctx.user_id).await?))
}

/// Один друг. Чужой, удалённый, заблокированный и несуществующий `link_id` неразличимы: `404`.
#[utoipa::path(get, path = "/v1/me/friends/{link_id}", operation_id = "get_friend", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    params(("link_id" = i64, Path, description = "идентификатор связи")),
    responses((status = 200, body = FriendItem), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn get(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(link): ApiPath<i64>,
) -> Result<Json<FriendItem>, ApiError> {
    Ok(Json(links::get(&state.db, ctx.user_id, link).await?))
}

/// Убрать из друзей: доступ пропадает сразу, ожидающие отправки и уведомления между вами гасятся. Повторный вызов — `404`.
#[utoipa::path(delete, path = "/v1/me/friends/{link_id}", operation_id = "remove_friend", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    params(("link_id" = i64, Path, description = "идентификатор связи")),
    responses((status = 204, description = "Убран"), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn remove(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(link): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    links::remove(&state.db, ctx.user_id, link).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Что показывать этому другу (`none/list/ratings/history`) и принимать ли от него рекомендации. По умолчанию всё закрыто; отзыв действует сразу.
#[utoipa::path(put, path = "/v1/me/friends/{link_id}/prefs", operation_id = "put_friend_prefs", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    params(("link_id" = i64, Path, description = "идентификатор связи")), request_body = PutPrefs,
    responses((status = 200, body = FriendItem), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn put_prefs(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(link): ApiPath<i64>,
    ApiJson(body): ApiJson<PutPrefs>,
) -> Result<Json<FriendItem>, ApiError> {
    Ok(Json(
        links::put_prefs(&state.db, ctx.user_id, link, body).await?,
    ))
}

/// Заблокировать друга: связь и доступ исчезают сразу, заблокированного не уведомляют. Повторный вызов — `404`.
#[utoipa::path(post, path = "/v1/me/friends/{link_id}/block", operation_id = "block_friend", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    params(("link_id" = i64, Path, description = "идентификатор связи")),
    responses((status = 204, description = "Заблокирован"), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn block(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(link): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    blocks::block(&state.db, ctx.user_id, link).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Мои блокировки.
#[utoipa::path(get, path = "/v1/me/friends/blocks", operation_id = "list_friend_blocks", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = Vec<BlockItem>)))]
pub async fn list_blocks(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<Vec<BlockItem>>, ApiError> {
    Ok(Json(blocks::list(&state.db, ctx.user_id).await?))
}

/// Снять блокировку (идемпотентно). Дружба не восстанавливается: нужно новое приглашение.
#[utoipa::path(delete, path = "/v1/me/friends/blocks/{id}", operation_id = "unblock_friend", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "идентификатор блокировки")), responses((status = 204, description = "Снята")))]
pub async fn unblock(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    blocks::unblock(&state.db, ctx.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Создать приглашение (код показывается один раз). Лимит приглашений в сутки — по тарифу (`429`).
#[utoipa::path(post, path = "/v1/me/friends/invites", operation_id = "create_friend_invite", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    request_body = CreateInvite,
    responses((status = 201, body = InviteCreated), (status = 429, body = Problem, content_type = "application/problem+json")))]
pub async fn create_invite(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<CreateInvite>,
) -> Result<(StatusCode, Json<InviteCreated>), ApiError> {
    Ok((
        StatusCode::CREATED,
        Json(invites::create(&state.db, ctx.user_id, body).await?),
    ))
}

/// Мои приглашения (без кодов).
#[utoipa::path(get, path = "/v1/me/friends/invites", operation_id = "list_friend_invites", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = Vec<InviteItem>)))]
pub async fn list_invites(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<Vec<InviteItem>>, ApiError> {
    Ok(Json(invites::list(&state.db, ctx.user_id).await?))
}

/// Отозвать приглашение (идемпотентно).
#[utoipa::path(delete, path = "/v1/me/friends/invites/{id}", operation_id = "revoke_friend_invite", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "идентификатор приглашения")), responses((status = 204, description = "Отозвано")))]
pub async fn revoke_invite(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    invites::revoke(&state.db, ctx.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Предпросмотр приглашения: кто приглашает. Любая причина, по которой код не подходит, — один и тот же `404`. Попытки ограничены (`429`).
#[utoipa::path(post, path = "/v1/me/friends/invites/preview", operation_id = "preview_friend_invite", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    request_body = CodeBody,
    responses((status = 200, body = InvitePreview), (status = 404, body = Problem, content_type = "application/problem+json"), (status = 429, body = Problem, content_type = "application/problem+json")))]
pub async fn preview_invite(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<CodeBody>,
) -> Result<Json<InvitePreview>, ApiError> {
    Ok(Json(invites::preview(&state, ctx.user_id, body).await?))
}

/// Принять приглашение (осознанное действие). Идемпотентно для тех, кто уже друзья; лимит друзей — `429`.
#[utoipa::path(post, path = "/v1/me/friends/invites/accept", operation_id = "accept_friend_invite", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    request_body = CodeBody,
    responses((status = 200, body = AcceptResult), (status = 404, body = Problem, content_type = "application/problem+json"), (status = 429, body = Problem, content_type = "application/problem+json")))]
pub async fn accept_invite(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<CodeBody>,
) -> Result<Json<AcceptResult>, ApiError> {
    Ok(Json(invites::accept(&state, ctx.user_id, body).await?))
}

/// Как меня видят друзья и общий выключатель приёма рекомендаций.
#[utoipa::path(get, path = "/v1/me/friends/settings", operation_id = "get_friend_settings", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = FriendSettings)))]
pub async fn get_settings(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<FriendSettings>, ApiError> {
    Ok(Json(settings::get(&state.db, ctx.user_id).await?))
}

#[utoipa::path(put, path = "/v1/me/friends/settings", operation_id = "put_friend_settings", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    request_body = PutFriendSettings,
    responses((status = 200, body = FriendSettings), (status = 400, body = Problem, content_type = "application/problem+json")))]
pub async fn put_settings(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<PutFriendSettings>,
) -> Result<Json<FriendSettings>, ApiError> {
    Ok(Json(settings::put(&state.db, ctx.user_id, body).await?))
}

#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SendShare {
    /// Тайтл каталога. Хентай и скрытые тайтлы не отправляются (`409 share_unavailable`, без причины).
    pub title_id: i64,
}

/// Отправить тайтл другу (рекомендация; текста нет). Повтор той же рекомендации идемпотентен. Суточный лимит и лимит ожидающих на друга — `429`.
/// Отправитель не узнаёт, принял ли получатель, отклонил, проигнорировал или выключил приём.
#[utoipa::path(post, path = "/v1/me/friends/{link_id}/shares", operation_id = "send_friend_share", tag = "friends",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("link_id" = i64, Path, description = "идентификатор связи")), request_body = SendShare,
    responses((status = 201, body = SendResult), (status = 404, body = Problem, content_type = "application/problem+json"),
              (status = 409, description = "Тайтл недоступен для отправки (share_unavailable)", body = Problem, content_type = "application/problem+json"),
              (status = 429, body = Problem, content_type = "application/problem+json")))]
pub async fn send_share(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(link): ApiPath<i64>,
    ApiJson(body): ApiJson<SendShare>,
) -> Result<(StatusCode, Json<SendResult>), ApiError> {
    Ok((
        StatusCode::CREATED,
        Json(shares::send(&state.db, ctx.user_id, link, body.title_id).await?),
    ))
}

/// Присланные мне рекомендации, которые ждут ответа.
#[utoipa::path(get, path = "/v1/me/friends/shares", operation_id = "list_incoming_shares", tag = "friends",
    security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = Vec<IncomingShare>)))]
pub async fn incoming_shares(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<Vec<IncomingShare>>, ApiError> {
    Ok(Json(shares::incoming(&state.db, ctx.user_id).await?))
}

/// Принять рекомендацию: тайтл добавляется в дневник («в планах») по обычным правилам (лимит тарифа, дубли, видимость).
#[utoipa::path(post, path = "/v1/me/friends/shares/{id}/accept", operation_id = "accept_friend_share", tag = "friends",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "идентификатор рекомендации")),
    responses((status = 200, body = ShareAccepted), (status = 404, body = Problem, content_type = "application/problem+json"),
              (status = 409, body = Problem, content_type = "application/problem+json"), (status = 429, body = Problem, content_type = "application/problem+json")))]
pub async fn accept_share(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ShareAccepted>, ApiError> {
    Ok(Json(shares::accept(&state.db, ctx.user_id, id).await?))
}

/// Отклонить рекомендацию (идемпотентно); отправителя не уведомляют.
#[utoipa::path(post, path = "/v1/me/friends/shares/{id}/decline", operation_id = "decline_friend_share", tag = "friends",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("id" = i64, Path, description = "идентификатор рекомендации")),
    responses((status = 204, description = "Отклонена"), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn decline_share(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(id): ApiPath<i64>,
) -> Result<StatusCode, ApiError> {
    shares::decline(&state.db, ctx.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FriendDiaryParams {
    /// Фильтр по статусу записей.
    pub status: Option<crate::services::diary::Status>,
    /// Курсор из `next_cursor` предыдущей страницы.
    pub cursor: Option<String>,
    /// Размер страницы, 1..30 (по умолчанию 10).
    pub limit: Option<i64>,
    /// Раздел: `anime` (по умолчанию) или `manga`.
    #[serde(default)]
    #[param(inline)]
    pub media: crate::services::providers::MediaType,
}

#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FriendHistoryParams {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
    /// Раздел: `anime` (по умолчанию) или `manga`.
    #[serde(default)]
    #[param(inline)]
    pub media: crate::services::providers::MediaType,
}

/// Дневник друга по выданному им уровню (`list` и выше). При уровне `none` ответ пустой без счётчиков; оценки — с уровня `ratings`; заметок нет никогда.
/// Чужая, удалённая и заблокированная связь — единый `404`. Ответы нельзя кешировать на клиенте: отзыв действует сразу.
#[utoipa::path(get, path = "/v1/me/friends/{link_id}/diary", operation_id = "get_friend_diary", tag = "friends",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("link_id" = i64, Path, description = "идентификатор связи"), FriendDiaryParams),
    responses((status = 200, body = FriendDiary), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn friend_diary(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(link): ApiPath<i64>,
    ApiQuery(p): ApiQuery<FriendDiaryParams>,
) -> Result<Json<FriendDiary>, ApiError> {
    Ok(Json(
        view::diary(
            &state.db,
            ctx.user_id,
            link,
            p.media,
            p.status,
            p.cursor.as_deref(),
            p.limit,
        )
        .await?,
    ))
}

/// Лента событий друга (уровень `history`): добавил, сменил статус, отметил серию, оценил. Ниже уровня — пустой ответ с текущим `access`.
#[utoipa::path(get, path = "/v1/me/friends/{link_id}/history", operation_id = "get_friend_history", tag = "friends",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("link_id" = i64, Path, description = "идентификатор связи"), FriendHistoryParams),
    responses((status = 200, body = FriendHistory), (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn friend_history(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(link): ApiPath<i64>,
    ApiQuery(p): ApiQuery<FriendHistoryParams>,
) -> Result<Json<FriendHistory>, ApiError> {
    Ok(Json(
        view::history(
            &state.db,
            ctx.user_id,
            link,
            p.media,
            p.cursor.as_deref(),
            p.limit,
        )
        .await?,
    ))
}

/// Что друзья смотрят сейчас и когда были активны. Только открывшие вам дневник; время — у тех, кто открыл ленту. Не кешировать: отзыв действует сразу.
#[utoipa::path(get, path = "/v1/me/friends/now", operation_id = "get_friends_now", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = FriendsNow), (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn friends_now(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<FriendsNow>, ApiError> {
    Ok(Json(feed::now(&state.db, ctx.user_id).await?))
}

#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FriendsFeedParams {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

/// «Что нового»: события всех друзей, открывших вам ленту (уровень `history`), аниме и манга вместе, новые первыми.
#[utoipa::path(get, path = "/v1/me/friends/feed", operation_id = "get_friends_feed", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    params(FriendsFeedParams),
    responses((status = 200, body = FriendsFeed), (status = 400, body = Problem, content_type = "application/problem+json")))]
pub async fn friends_feed(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiQuery(p): ApiQuery<FriendsFeedParams>,
) -> Result<Json<FriendsFeed>, ApiError> {
    Ok(Json(
        feed::feed(&state.db, ctx.user_id, p.cursor.as_deref(), p.limit).await?,
    ))
}

/// Друзья без имени (нет ни alias, ни имени из Telegram): их Telegram-идентификаторы, чтобы бот спросил имена у Telegram и прислал в `POST /me/friends/names`.
/// Идентификаторы нужны только боту; на экраны они не попадают.
#[utoipa::path(get, path = "/v1/me/friends/unnamed", operation_id = "list_unnamed_friends", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    responses((status = 200, body = UnnamedFriends)))]
pub async fn unnamed(
    State(state): State<AppState>,
    ctx: AuthContext,
) -> Result<Json<UnnamedFriends>, ApiError> {
    Ok(Json(names::unnamed(&state.db, ctx.user_id).await?))
}

/// Записать имена друзей, полученные у Telegram. Принимаются только друзья вызывающего и только пустые имена: известное имя не перезаписывается.
#[utoipa::path(post, path = "/v1/me/friends/names", operation_id = "put_friend_names", tag = "friends", security(("service_token" = [], "on_behalf_of" = [])),
    request_body = PutNames,
    responses((status = 200, body = NamesSaved)))]
pub async fn put_names(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiJson(body): ApiJson<PutNames>,
) -> Result<Json<NamesSaved>, ApiError> {
    Ok(Json(names::fill(&state.db, ctx.user_id, body).await?))
}

/// Друзья, у которых тайтл есть в дневнике: статус, серия и (с уровня `ratings`) оценка. Друзья, закрывшие дневник, не показываются совсем.
/// Один запрос на шторку тайтла вместо запроса на каждого друга. Ответ нельзя кешировать на клиенте: отзыв действует сразу.
#[utoipa::path(get, path = "/v1/me/friends/by-title/{title_id}", operation_id = "get_title_friends", tag = "friends",
    security(("service_token" = [], "on_behalf_of" = [])),
    params(("title_id" = i64, Path, description = "id тайтла")),
    responses((status = 200, body = TitleFriends)))]
pub async fn title_friends(
    State(state): State<AppState>,
    ctx: AuthContext,
    ApiPath(title_id): ApiPath<i64>,
) -> Result<Json<TitleFriends>, ApiError> {
    Ok(Json(
        view::title_friends(&state.db, ctx.user_id, title_id).await?,
    ))
}
