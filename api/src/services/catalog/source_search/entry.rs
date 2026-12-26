//! Где искать. Решает API, чтобы сайт и бот не расходились: сначала свой каталог (сразу, без лимитов и сбоев чужих сайтов), и только если в нём
//! пусто — источник по умолчанию: выбранный человеком в настройках или общий.
use super::*;
use std::collections::HashMap;

/// Условный код источника для поиска по своему каталогу.
pub const CATALOG: &str = "catalog";

/// Поиск в названном источнике, а если источник не назван — там, где найдётся. Где нашли, говорит `source` ответа: с ним просят и другие страницы.
pub async fn search(
    state: &AppState,
    user_id: i64,
    req: Request<'_>,
) -> Result<SourceSearchPage, ApiError> {
    if req.media == MediaType::Manga && !state.providers.config().manga.get() {
        return Err(ApiError::NotFound("manga is not available".into()));
    }
    if let Some(source) = req.source.filter(|s| *s != CATALOG) {
        return live(state, user_id, source, &req).await;
    }
    let page = in_catalog(state, user_id, &req).await?;
    if req.source.is_none()
        && page.page == 1
        && page.status == SearchStatus::Empty
        && let Some(source) = fallback(state, user_id, req.media).await?
    {
        return live(state, user_id, &source, &req).await;
    }
    Ok(page)
}

async fn in_catalog(
    state: &AppState,
    user_id: i64,
    req: &Request<'_>,
) -> Result<SourceSearchPage, ApiError> {
    let (page, limit) = req.window()?;
    let offset = (page - 1) * limit;
    let found = catalog::search(
        state,
        user_id,
        req.media,
        req.query,
        Some(limit),
        Some(offset),
    )
    .await?;
    let franchises: HashMap<i64, i64> = found
        .items
        .iter()
        .filter_map(|i| Some((i.id, i.franchise_id?)))
        .collect();
    let items: Vec<SourceHit> = found.items.into_iter().map(|i| hit(i, req.media)).collect();
    let mut groups = group_by_franchise(&items, false);
    for g in &mut groups {
        g.franchise_id = g.title_id.and_then(|id| franchises.get(&id).copied());
    }
    Ok(SourceSearchPage {
        source: CATALOG.into(),
        status: if items.is_empty() {
            SearchStatus::Empty
        } else {
            SearchStatus::Ok
        },
        retryable: false,
        retry_after_secs: None,
        page,
        has_more: found.has_more && page < MAX_PAGE,
        cached: false,
        attribution: None,
        franchises: groups,
        items,
    })
}

/// Тайтл каталога в виде результата источника. Озвучку здесь не проверяем: подписку предлагает карточка тайтла.
fn hit(i: SearchItem, media: MediaType) -> SourceHit {
    SourceHit {
        manga: (media == MediaType::Manga).then_some(MangaBrief {
            chapters_total: i.chapters_total,
            volumes_total: i.volumes_total,
        }),
        source: CATALOG.into(),
        external_id: i.id.to_string(),
        names: vec![HitName {
            name: i.name_orig,
            lang: None,
            kind: "orig".into(),
        }],
        display_name: i.name,
        kind: i.kind,
        year: i.year,
        episodes_total: i.episodes_total,
        age_rating: None,
        image_url: i.poster_url,
        title_id: Some(i.id),
        in_diary: i.in_diary,
        can_add: true,
        can_add_reason: None,
        dub_subscription_available: false,
        group_key: i.franchise_id.map(|f| format!("{CATALOG}:{f}")),
        side_story: false,
    }
}
